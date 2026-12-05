//! The No BS Video mark (assets/brand, made by make-brand.py), embedded in the
//! exe. The matching .ico (nobs-video-mark.ico) is what build.rs puts in nbv.exe's resources, so Explorer,
//! the taskbar, Default Apps and the preview handler all show the same mark.

use image::RgbaImage;

const MARK_64: &[u8] = include_bytes!("../assets/brand/nobs-video-mark-64.png");
const MARK_256: &[u8] = include_bytes!("../assets/brand/nobs-video-mark-256.png");

fn decode(png: &[u8]) -> RgbaImage {
    image::load_from_memory_with_format(png, image::ImageFormat::Png)
        .map(|i| i.to_rgba8())
        .unwrap_or_else(|_| RgbaImage::new(1, 1))
}

/// The window and taskbar icon, and the logo in the top bar.
pub fn small() -> RgbaImage {
    decode(MARK_64)
}

/// The mark on the "no video open" screen.
pub fn large() -> RgbaImage {
    decode(MARK_256)
}

#[cfg(test)]
mod tests {
    #[test]
    fn brand_images_decode() {
        assert_eq!(super::small().dimensions(), (64, 64));
        assert_eq!(super::large().dimensions(), (256, 256));
    }
}
