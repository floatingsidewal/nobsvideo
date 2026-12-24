//! What the window asks of mpv: open, play and pause, start over, seek. Keeps
//! a copy of mpv's state, which mpv sends as it changes.
//!
//! The thread that draws must never wait for mpv. mpv waits for the first
//! picture after every seek to be drawn, so if the drawing thread is waiting
//! for mpv at that moment, both stand still until mpv gives up 0.2 s later and
//! throws the picture away. So everything here is sent without waiting.

use crate::formats;
use crate::mpv::{Event, Mpv, Value};
use std::path::Path;
use std::sync::Arc;

/// Closer than this to an end counts as being there, in seconds.
const EDGE: f64 = 0.05;

/// Options every player window starts with.
pub const OPTIONS: &[(&str, &str)] = &[
    ("vo", "libmpv"),
    ("hwdec", "auto-safe"),
    ("keep-open", "yes"),
    ("idle", "yes"),
    ("terminal", "no"),
    ("config", "no"),
    ("load-scripts", "no"),
    ("ytdl", "no"),
    ("audio-client-name", "NoBSVideo"),
    ("video-timing-offset", "0"),
    ("screenshot-format", "png"),
    ("volume-max", "150"),
];

const WATCHED: &[(&str, Value)] = &[
    ("time-pos", Value::Num(0.0)),
    ("duration", Value::Num(0.0)),
    ("pause", Value::Flag(false)),
    ("eof-reached", Value::Flag(false)),
    ("volume", Value::Num(0.0)),
    ("mute", Value::Flag(false)),
    ("speed", Value::Num(0.0)),
    ("loop-file", Value::Text(String::new())),
    ("video-format", Value::Text(String::new())),
];

/// mpv's state, as last heard.
pub struct Playback {
    pub pos: f64,
    pub dur: f64,
    pub paused: bool,
    /// Stopped after the last picture and the last sound.
    pub ended: bool,
    pub volume: f64,
    pub muted: bool,
    pub speed: f64,
    pub looping: bool,
    pub has_video: bool,
    /// Between asking for a file and its first picture or sound.
    pub loading: bool,
}

impl Playback {
    /// Before mpv has said anything.
    pub const fn new() -> Self {
        Playback {
            pos: 0.0,
            dur: 0.0,
            paused: false,
            ended: false,
            volume: 100.0,
            muted: false,
            speed: 1.0,
            looping: false,
            has_video: false,
            loading: false,
        }
    }

    fn set(&mut self, name: &str, v: Value) {
        let num = |or: f64| if let Value::Num(n) = v { n } else { or };
        let flag = matches!(v, Value::Flag(true));
        match name {
            "time-pos" => self.pos = num(0.0),
            "duration" => self.dur = num(0.0),
            "pause" => self.paused = flag,
            "eof-reached" => self.ended = flag,
            "volume" => self.volume = num(100.0),
            "mute" => self.muted = flag,
            "speed" => self.speed = num(1.0),
            "loop-file" => self.looping = matches!(&v, Value::Text(s) if s != "no"),
            "video-format" => self.has_video = matches!(v, Value::Text(_)),
            _ => {}
        }
    }

    /// Play starts over from here. mpv's own word for it comes first: the
    /// clock stops at the start of the last picture, which can be well before
    /// the end, and a file can say it is longer than it is.
    fn at_end(&self) -> bool {
        self.paused && (self.ended || (self.dur > 0.0 && self.pos >= self.dur - EDGE))
    }
}

pub struct Player {
    pub mpv: Arc<Mpv>,
    pub state: Playback,
}

impl Player {
    pub fn new(mpv: Mpv) -> Player {
        for (name, kind) in WATCHED {
            mpv.observe(name, kind);
        }
        Player { mpv: Arc::new(mpv), state: Playback::new() }
    }

    /// Takes in what mpv has sent since the last call. Returns the events that
    /// are not state.
    pub fn poll(&mut self) -> Vec<Event> {
        let mut out = Vec::new();
        while let Some(ev) = self.mpv.next_event(0.0) {
            match ev {
                Event::Changed { name, value } => self.state.set(&name, value),
                Event::Restarted => {
                    self.state.loading = false;
                    out.push(ev);
                }
                Event::EndFile { error: Some(_), .. } => {
                    self.state.loading = false;
                    out.push(ev);
                }
                _ => out.push(ev),
            }
        }
        out
    }

    pub fn load(&mut self, path: &Path) {
        self.state.loading = true;
        self.mpv.load(path);
        self.mpv.set("pause", "no");
    }

    /// Back to the first picture. By place in the file, not by time: asked for
    /// time 0, a transport stream (.ts, .m2ts) lands just after its first
    /// picture, and then there is sound but nothing to see until the next
    /// place the video can start from, if it has one.
    pub fn restart(&self) {
        self.mpv.command_async(&["seek", "0", "absolute-percent"]);
    }

    pub fn toggle_pause(&mut self) {
        if self.state.at_end() {
            self.restart();
        }
        self.mpv.set("pause", if self.state.paused { "no" } else { "yes" });
    }

    /// `how` is `exact` or `keyframes`.
    pub fn seek_to(&self, secs: f64, how: &str) {
        if secs < EDGE {
            self.restart();
        } else {
            self.mpv.command_async(&["seek", &format!("{secs}"), &format!("absolute+{how}")]);
        }
    }

    pub fn seek_by(&self, secs: f64) {
        if secs < 0.0 && self.state.pos + secs < EDGE {
            self.restart();
        } else {
            self.mpv.command_async(&["seek", &format!("{secs}"), "relative+exact"]);
        }
    }
}

impl Mpv {
    /// Opens `path`. Formats with no index get mpv's cache, which remembers
    /// where their pictures start; without it, repeating or seeking to near the
    /// start of a transport stream has the same fault as `Player::restart`.
    pub fn load(&self, path: &Path) {
        let p = path.display().to_string();
        if formats::has_no_index(path) {
            self.command_async(&["loadfile", &p, "replace", "-1", "cache=yes,demuxer-seekable-cache=yes"]);
        } else {
            self.command_async(&["loadfile", &p]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::export;
    use crate::mpv::SwRenderer;
    use std::collections::HashSet;
    use std::hash::{DefaultHasher, Hash, Hasher};
    use std::path::PathBuf;
    use std::time::{Duration, Instant};

    #[test]
    fn end_is_where_mpv_says() {
        let at = |paused, ended, pos, dur| Playback { paused, ended, pos, dur, ..Playback::new() }.at_end();
        assert!(at(true, true, 3.8, 3.9), "10 pictures a second: the last one starts 0.1 s before the end");
        assert!(at(true, true, 2.9, 4.0), "a file that says it is longer than it is");
        assert!(at(true, true, 3.0, 0.0), "a file with no length");
        assert!(at(true, false, 3.98, 4.0), "paused by hand at the very end");
        assert!(!at(true, false, 2.0, 4.0));
        assert!(!at(false, false, 3.98, 4.0), "still playing");
    }

    /// The window's own loop, less the window: take in mpv's state, then draw
    /// if there is a new picture. Every picture drawn is remembered by hash.
    struct Screen {
        player: Player,
        renderer: Option<SwRenderer>,
        buf: Vec<u8>,
    }

    impl Screen {
        fn open(clip: &Path) -> Screen {
            let mut opts = OPTIONS.to_vec();
            opts.push(("ao", "null"));
            let mpv = Mpv::new(&opts).unwrap();
            let renderer = Some(SwRenderer::new(&mpv).unwrap());
            let mut s = Screen { player: Player::new(mpv), renderer, buf: vec![0; 160 * 90 * 4] };
            s.player.load(clip);
            s
        }

        /// Runs until `done`, at most `secs`. Returns the pictures in order.
        fn run(&mut self, secs: f64, done: impl Fn(&Playback) -> bool) -> Vec<u64> {
            let mut seen = Vec::new();
            let until = Instant::now() + Duration::from_secs_f64(secs);
            while Instant::now() < until {
                self.player.poll();
                let r = self.renderer.as_ref().unwrap();
                if r.update() {
                    r.render(&mut self.buf, 160, 90);
                    let mut h = DefaultHasher::new();
                    self.buf.hash(&mut h);
                    seen.push(h.finish());
                }
                if done(&self.player.state) {
                    break;
                }
                std::thread::sleep(Duration::from_millis(4));
            }
            seen
        }
    }

    impl Drop for Screen {
        fn drop(&mut self) {
            self.renderer = None; // before the player
        }
    }

    /// Plays `clip` to its end, then presses Play again three times. Each time
    /// it must show the clip again, from its first picture on.
    fn replays(clip: &Path, pictures: usize) {
        let name = formats::file_name(clip);
        let mut s = Screen::open(clip);
        let first = s.run(20.0, |p| p.ended && p.paused);
        assert!(s.player.state.ended, "{name}: did not play to its end");
        let opening = first[0];
        for n in 1..=3 {
            s.run(0.2, |_| false);
            s.player.toggle_pause();
            let mut seen = s.run(1.0, |p| !p.ended && !p.paused); // under way
            seen.extend(s.run(20.0, |p| p.ended && p.paused));
            let distinct = seen.iter().collect::<HashSet<_>>().len();
            println!("{name}: replay {n}: {distinct} of {pictures} pictures, the first one {}", seen.contains(&opening));
            assert!(distinct * 10 >= pictures * 7, "{name}: replay {n} showed {distinct} of {pictures} pictures");
            assert!(seen.contains(&opening), "{name}: replay {n} never showed the first picture");
        }
    }

    fn temp(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!("nbv-{}-{name}", std::process::id()))
    }

    /// Needs libmpv, like the export tests. A transport stream whose video can
    /// only start from its first picture: rewinding it by time gave sound and
    /// no picture.
    #[test]
    #[ignore]
    fn replays_a_transport_stream() {
        replays(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/one-keyframe.ts"), 50);
    }

    #[test]
    #[ignore]
    fn replays_an_mp4() {
        let clip = temp("replay.mp4");
        export::sample(&clip, Some("testsrc=duration=2:size=160x90:rate=25"), 2).unwrap();
        replays(&clip, 50);
        let _ = std::fs::remove_file(&clip);
    }

    /// 5 pictures a second: the clock stops 0.2 s before the end.
    #[test]
    #[ignore]
    fn replays_a_low_frame_rate() {
        let clip = temp("slow.mp4");
        export::sample(&clip, Some("testsrc=duration=3:size=160x90:rate=5"), 1).unwrap();
        replays(&clip, 15);
        let _ = std::fs::remove_file(&clip);
    }

    /// Repeat goes round inside mpv, which rewinds by time.
    #[test]
    #[ignore]
    fn repeats_a_transport_stream() {
        let mut s = Screen::open(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/one-keyframe.ts"));
        s.player.mpv.set("loop-file", "inf");
        s.run(20.0, |p| p.pos > 1.5);
        s.run(5.0, |p| p.pos < 0.5);
        let seen = s.run(1.2, |_| false).into_iter().collect::<HashSet<_>>().len();
        println!("second time round: {seen} pictures in 1.2 s");
        assert!(seen >= 20, "second time round showed {seen} pictures in 1.2 s");
    }
}
