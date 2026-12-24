//! What nbv opens, and what one click exports to.

use std::path::{Path, PathBuf};

/// Extensions nbv registers for and steps through in a folder.
pub const VIDEO_EXTS: &[&str] = &[
    "mp4", "m4v", "mkv", "webm", "mov", "avi", "wmv", "asf", "flv", "f4v", "mpg", "mpeg", "mpe", "m1v", "m2v", "ts",
    "mts", "m2ts", "m2t", "vob", "ogv", "ogm", "3gp", "3g2", "3gpp", "3gp2", "divx", "xvid", "rm", "rmvb", "mxf",
    "dv", "y4m", "ivf", "mp4v", "wm", "qt", "hevc", "h264", "h265", "av1", "nut",
];

/// H.264 in yuv420p, which is what plays everywhere, needs an even width and
/// height. The crop drops the last column or row of an odd one, without scaling,
/// and lets even sizes through unchanged.
const MP4_VF: &str = "format=yuv420p,lavfi=[crop=trunc(iw/2)*2:trunc(ih/2)*2:0:0]";

/// Extensions PowerToys Peek plays itself (Peek.FilePreviewer VideoPreviewer).
/// For everything else Peek asks a shell preview handler, which nbv provides.
pub const PEEK_NATIVE: &[&str] = &[
    "mp4", "3g2", "3gp", "3gp2", "3gpp", "asf", "avi", "m2t", "m2ts", "m4v", "mkv", "mov", "mp4v", "mts", "wm", "wmv",
    "webm",
];

/// Formats with no index of where their pictures start: transport and program
/// streams, and bare video.
const NO_INDEX: &[&str] =
    &["ts", "mts", "m2ts", "m2t", "mpg", "mpeg", "mpe", "vob", "m1v", "m2v", "hevc", "h264", "h265"];

pub fn has_no_index(p: &Path) -> bool {
    p.extension().and_then(|e| e.to_str()).is_some_and(|e| NO_INDEX.contains(&e.to_ascii_lowercase().as_str()))
}

pub fn is_video(p: &Path) -> bool {
    p.extension()
        .and_then(|e| e.to_str())
        .map(|e| VIDEO_EXTS.contains(&e.to_ascii_lowercase().as_str()))
        .unwrap_or(false)
}

/// Extensions that get nbv's preview handler (Peek and the Explorer preview pane).
pub fn preview_exts() -> impl Iterator<Item = &'static str> {
    VIDEO_EXTS.iter().copied().filter(|e| !PEEK_NATIVE.contains(e))
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Export {
    Mp4,
    WebM,
    Gif,
    Mp3,
}

impl Export {
    pub const ALL: [Export; 4] = [Export::Mp4, Export::WebM, Export::Gif, Export::Mp3];

    pub fn ext(self) -> &'static str {
        match self {
            Export::Mp4 => "mp4",
            Export::WebM => "webm",
            Export::Gif => "gif",
            Export::Mp3 => "mp3",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Export::Mp4 => "MP4",
            Export::WebM => "WEBM",
            Export::Gif => "GIF",
            Export::Mp3 => "MP3",
        }
    }

    pub fn hint(self) -> &'static str {
        match self {
            Export::Mp4 => "H.264 + AAC: plays everywhere",
            Export::WebM => "VP9 + Opus: small, for the web",
            Export::Gif => "Silent loop, 480 px wide, 12 fps",
            Export::Mp3 => "Just the audio",
        }
    }

    pub fn parse(s: &str) -> Option<Export> {
        Export::ALL.into_iter().find(|f| f.ext().eq_ignore_ascii_case(s.trim_start_matches('.')))
    }

    /// mpv encoding options for this format.
    pub fn mpv_opts(self) -> Vec<(&'static str, &'static str)> {
        match self {
            Export::Mp4 => vec![
                ("ovc", "libx264"),
                ("ovcopts", "crf=20,preset=veryfast"),
                ("vf", MP4_VF),
                ("oac", "aac"),
                ("oacopts", "b=160k"),
                ("ofopts", "movflags=+faststart"),
            ],
            Export::WebM => vec![
                ("ovc", "libvpx-vp9"),
                ("ovcopts", "crf=32,b=0,deadline=good,cpu-used=4,row-mt=1"),
                ("oac", "libopus"),
                ("oacopts", "b=128k"),
            ],
            Export::Gif => vec![
                ("ovc", "gif"),
                ("aid", "no"),
                ("sid", "no"),
                (
                    "vf",
                    "lavfi=[fps=12,scale=480:-2:flags=lanczos,split[a][b];[a]palettegen=stats_mode=diff[p];[b][p]paletteuse=dither=bayer:bayer_scale=4]",
                ),
            ],
            Export::Mp3 => vec![("vid", "no"), ("sid", "no"), ("oac", "libmp3lame"), ("oacopts", "b=192k")],
        }
    }
}

/// `dir/name.ext`, or `dir/name (1).ext` etc. if that is taken. Never overwrites.
pub fn unique_out(src: &Path, ext: &str) -> PathBuf {
    let dir = src.parent().map(Path::to_path_buf).unwrap_or_default();
    let stem = src.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| "video".into());
    let first = dir.join(format!("{stem}.{ext}"));
    if !first.exists() {
        return first;
    }
    (1..)
        .map(|i| dir.join(format!("{stem} ({i}).{ext}")))
        .find(|p| !p.exists())
        .unwrap()
}

pub fn file_name(p: &Path) -> String {
    p.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default()
}

/// The videos in `p`'s folder, sorted by name, and `p`'s index in that list.
pub fn siblings(p: &Path) -> (Vec<PathBuf>, usize) {
    let Some(dir) = p.parent() else { return (vec![p.to_path_buf()], 0) };
    let mut v: Vec<PathBuf> = std::fs::read_dir(dir)
        .map(|rd| rd.flatten().map(|e| e.path()).filter(|q| q.is_file() && is_video(q)).collect())
        .unwrap_or_default();
    v.sort_by_key(|q| file_name(q).to_lowercase());
    let i = v.iter().position(|q| q == p).unwrap_or_else(|| {
        v.push(p.to_path_buf());
        v.len() - 1
    });
    (v, i)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn video_detection() {
        assert!(is_video(Path::new("a/b.MKV")));
        assert!(is_video(Path::new("clip.webm")));
        assert!(!is_video(Path::new("song.mp3")));
        assert!(!is_video(Path::new("noext")));
    }

    #[test]
    fn preview_list_skips_peek_formats() {
        let v: Vec<_> = preview_exts().collect();
        assert!(v.contains(&"flv"));
        assert!(v.contains(&"ts"));
        assert!(!v.contains(&"mp4"));
        assert!(!v.contains(&"mkv"));
    }

    #[test]
    fn never_overwrites() {
        let d = std::env::temp_dir().join(format!("nbv-test-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let src = d.join("clip.mov");
        assert_eq!(unique_out(&src, "mp4"), d.join("clip.mp4"));
        std::fs::write(d.join("clip.mp4"), b"x").unwrap();
        assert_eq!(unique_out(&src, "mp4"), d.join("clip (1).mp4"));
        std::fs::write(d.join("clip (1).mp4"), b"x").unwrap();
        assert_eq!(unique_out(&src, "mp4"), d.join("clip (2).mp4"));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn parse_formats() {
        assert_eq!(Export::parse("MP4"), Some(Export::Mp4));
        assert_eq!(Export::parse(".gif"), Some(Export::Gif));
        assert_eq!(Export::parse("avi"), None);
    }
}
