//! One-click export: a second, headless mpv instance in encoding mode writes a
//! copy next to the original. Runs on its own thread; the UI polls progress.

use crate::formats::{self, Export};
use crate::mpv::{Event, Mpv};
use anyhow::{bail, Result};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

pub struct Job {
    pub fmt: Export,
    /// 0..=1000
    pub progress: Arc<AtomicU32>,
    pub cancel: Arc<AtomicBool>,
    pub result: Arc<Mutex<Option<Result<PathBuf, String>>>>,
}

impl Job {
    pub fn fraction(&self) -> f32 {
        self.progress.load(Ordering::Relaxed) as f32 / 1000.0
    }
    pub fn take_result(&self) -> Option<Result<PathBuf, String>> {
        self.result.lock().unwrap().take()
    }
}

/// Starts exporting `src` to `fmt`. `wake` is called when the job finishes.
pub fn start(src: &Path, fmt: Export, wake: impl Fn() + Send + 'static) -> Job {
    let out = formats::unique_out(src, fmt.ext());
    let job = Job {
        fmt,
        progress: Arc::default(),
        cancel: Arc::default(),
        result: Arc::default(),
    };
    let (src, progress, cancel, result) = (src.to_path_buf(), job.progress.clone(), job.cancel.clone(), job.result.clone());
    std::thread::spawn(move || {
        let r = encode(&src.display().to_string(), &out, fmt, &[], &progress, &cancel).map(|_| out.clone()).map_err(|e| e.to_string());
        if r.is_err() {
            let _ = std::fs::remove_file(&out);
        }
        *result.lock().unwrap() = Some(r);
        wake();
    });
    job
}

/// Encodes `src` (a path, or any mpv source such as `av://lavfi:...`) to `out`.
pub fn encode(src: &str, out: &Path, fmt: Export, extra: &[(&str, &str)], progress: &AtomicU32, cancel: &AtomicBool) -> Result<()> {
    let out_s = out.display().to_string();
    let mut opts: Vec<(&str, &str)> = vec![
        ("o", &out_s),
        ("terminal", "no"),
        ("idle", "no"),
        ("keep-open", "no"),
        ("ocopy-metadata", "yes"),
        ("load-scripts", "no"),
        ("config", "no"),
    ];
    opts.extend(fmt.mpv_opts());
    opts.extend_from_slice(extra);
    let mpv = Mpv::new(&opts)?;
    mpv.command(&["loadfile", src])?;
    loop {
        if cancel.load(Ordering::Relaxed) {
            drop(mpv);
            bail!("Cancelled");
        }
        match mpv.next_event(0.25) {
            Some(Event::EndFile { error: Some(e), .. }) => bail!("{e}"),
            Some(Event::EndFile { .. }) | Some(Event::Shutdown) => break,
            _ => {}
        }
        if let Some(p) = mpv.get_f64("percent-pos") {
            progress.store((p * 10.0).clamp(0.0, 999.0) as u32, Ordering::Relaxed);
        }
    }
    drop(mpv); // finishes and closes the file
    progress.store(1000, Ordering::Relaxed);
    match std::fs::metadata(out) {
        Ok(m) if m.len() > 0 => Ok(()),
        _ => bail!("mpv wrote nothing; this build may lack the {} encoder", fmt.label()),
    }
}

/// `nbv --convert <fmt> <files or folders...>`: blocking, prints one line per file.
pub fn cli(fmt: &str, inputs: &[String]) -> i32 {
    let Some(fmt) = Export::parse(fmt) else {
        eprintln!("unknown format '{fmt}'; use mp4, webm, gif or mp3");
        return 2;
    };
    let mut files = Vec::new();
    for i in inputs {
        let p = PathBuf::from(i);
        if p.is_dir() {
            if let Ok(rd) = std::fs::read_dir(&p) {
                let mut v: Vec<PathBuf> = rd.flatten().map(|e| e.path()).filter(|q| formats::is_video(q)).collect();
                v.sort();
                files.extend(v);
            }
        } else {
            files.push(p);
        }
    }
    if files.is_empty() {
        eprintln!("no videos given");
        return 2;
    }
    let mut failed = 0;
    for f in files {
        let job = start(&f, fmt, || {});
        let r = loop {
            if let Some(r) = job.take_result() {
                break r;
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        };
        match r {
            Ok(out) => println!("{} -> {}", f.display(), out.display()),
            Err(e) => {
                failed += 1;
                eprintln!("{}: {e}", f.display());
            }
        }
    }
    (failed > 0) as i32
}

/// `nbv --sample <out.mp4>`: writes a short test video (color bars with a
/// moving clock and a tone). Used by tests and to check the encoders.
pub fn sample(out: &Path, lavfi: Option<&str>, secs: u32) -> Result<()> {
    let src = match lavfi {
        Some(l) => format!("av://lavfi:{l}"),
        None => format!("av://lavfi:testsrc2=duration={secs}:size=1280x720:rate=30"),
    };
    let audio = format!("av://lavfi:sine=frequency=440:duration={secs}");
    let fmt = Export::parse(&out.extension().and_then(|e| e.to_str()).unwrap_or("mp4").to_string()).unwrap_or(Export::Mp4);
    encode(&src, out, fmt, &[("audio-files", &audio)], &AtomicU32::new(0), &AtomicBool::new(false))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Needs libmpv: run with `vendor/mpv` on PATH (build.ps1 -Test does this).
    #[test]
    #[ignore]
    fn every_export_format_encodes() {
        let d = std::env::temp_dir().join(format!("nbv-enc-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let src = d.join("sample.mp4");
        sample(&src, None, 3).expect("sample");
        for f in Export::ALL {
            let job = start(&src, f, || {});
            let r = loop {
                if let Some(r) = job.take_result() {
                    break r;
                }
                std::thread::sleep(std::time::Duration::from_millis(50));
            };
            let out = r.unwrap_or_else(|e| panic!("{f:?}: {e}"));
            let len = std::fs::metadata(&out).unwrap().len();
            println!("{f:?}: {} ({len} bytes)", out.display());
            assert!(len > 1000, "{f:?} too small");
        }
        let _ = std::fs::remove_dir_all(&d);
    }

    /// Writes short clips in a spread of codecs and containers, then checks
    /// the player opens each one and finds its video track.
    #[test]
    #[ignore]
    fn plays_modern_formats() {
        let d = std::env::temp_dir().join(format!("nbv-fmt-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let src = "av://lavfi:testsrc2=duration=2:size=640x360:rate=25";
        let cases: &[(&str, &str, &str)] = &[
            ("hevc.mkv", "libx265", "hevc"),
            ("av1.mp4", "libsvtav1", "av1"),
            ("vp9.webm", "libvpx-vp9", "vp9"),
            ("h264.mov", "libx264", "h264"),
            ("prores.mov", "prores_ks", "prores"),
            ("mpeg2.ts", "mpeg2video", "mpeg2video"),
            ("mpeg4.avi", "mpeg4", "mpeg4"),
            ("theora.ogv", "libtheora", "theora"),
            ("flv1.flv", "flv", "flv1"),
        ];
        let mut played = 0;
        for (name, enc, want) in cases {
            let out = d.join(name);
            let out_s = out.display().to_string();
            let m = Mpv::new(&[("o", out_s.as_str()), ("ovc", enc), ("terminal", "no"), ("idle", "no"), ("config", "no")]).unwrap();
            m.command(&["loadfile", src]).unwrap();
            while !matches!(m.next_event(1.0), Some(Event::EndFile { .. }) | Some(Event::Shutdown)) {}
            drop(m);
            if std::fs::metadata(&out).map(|m| m.len() == 0).unwrap_or(true) {
                println!("{name}: no {enc} encoder in this libmpv, skipped");
                continue;
            }
            let p = Mpv::new(&[("vo", "null"), ("ao", "null"), ("terminal", "no"), ("config", "no"), ("pause", "yes")]).unwrap();
            p.command(&["loadfile", &out_s]).unwrap();
            let ev = loop {
                match p.next_event(5.0) {
                    Some(Event::FileLoaded) => break Ok(()),
                    Some(Event::EndFile { error, .. }) => break Err(error.unwrap_or_default()),
                    None => break Err("timeout".into()),
                    _ => {}
                }
            };
            assert_eq!(ev, Ok(()), "{name} did not open");
            let mut fmt = None;
            for _ in 0..50 {
                fmt = p.get_str("video-codec-name").or_else(|| p.get_str("video-format"));
                if fmt.is_some() { break; }
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
            let fmt = fmt.unwrap_or_default();
            println!("{name}: {fmt}, {:.1} s", p.get_f64("duration").unwrap_or(0.0));
            assert!(fmt.contains(want), "{name}: expected {want}, got {fmt}");
            played += 1;
        }
        assert!(played >= 6, "only {played} formats could be made and played");
        let _ = std::fs::remove_dir_all(&d);
    }
}
