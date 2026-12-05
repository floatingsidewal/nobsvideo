//! The app icon, drawn in code: the No BS violet-to-teal rounded square with a
//! white play triangle and a strip of film holes along the bottom.

use image::{Rgba, RgbaImage};

/// Coverage (0..1) of pixel `p` by the convex polygon `poly` (clockwise or not).
fn convex_cov(p: (f32, f32), poly: &[(f32, f32)]) -> f32 {
    let n = poly.len();
    let area: f32 = (0..n).map(|i| {
        let (a, b) = (poly[i], poly[(i + 1) % n]);
        a.0 * b.1 - b.0 * a.1
    }).sum();
    let sign = if area >= 0.0 { 1.0 } else { -1.0 };
    let mut d = f32::MAX;
    for i in 0..n {
        let (a, b) = (poly[i], poly[(i + 1) % n]);
        let (ex, ey) = (b.0 - a.0, b.1 - a.1);
        let len = (ex * ex + ey * ey).sqrt().max(1e-6);
        // signed distance to the edge line, positive inside
        let dist = sign * (ex * (p.1 - a.1) - ey * (p.0 - a.0)) / len;
        d = d.min(dist);
    }
    (d + 0.5).clamp(0.0, 1.0)
}

fn rounded_rect_cov(px: f32, py: f32, cx: f32, cy: f32, hw: f32, hh: f32, r: f32) -> f32 {
    let qx = (px - cx).abs() - (hw - r);
    let qy = (py - cy).abs() - (hh - r);
    let d = (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt() + qx.max(qy).min(0.0) - r;
    (0.5 - d).clamp(0.0, 1.0)
}

pub fn render(n: u32) -> RgbaImage {
    let s = n as f32;
    let inset = s * 0.03;
    let half = s / 2.0 - inset;
    let tri = [(s * 0.38, s * 0.24), (s * 0.74, s * 0.46), (s * 0.38, s * 0.68)];
    RgbaImage::from_fn(n, n, |x, y| {
        let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
        let a = rounded_rect_cov(px, py, s / 2.0, s / 2.0, half, half, s * 0.23);
        if a <= 0.0 {
            return Rgba([0, 0, 0, 0]);
        }
        let t = ((px + py) / (2.0 * s)).clamp(0.0, 1.0);
        let lerp = |a: f32, b: f32| a + (b - a) * t;
        let mut c = [lerp(139.0, 64.0), lerp(110.0, 200.0), lerp(255.0, 190.0)];
        let over = |c: &mut [f32; 3], col: [f32; 3], k: f32| {
            for i in 0..3 {
                c[i] = c[i] * (1.0 - k) + col[i] * k;
            }
        };
        over(&mut c, [255.0, 255.0, 255.0], convex_cov((px, py), &tri));
        // film holes
        for i in 0..5 {
            let cx = s * (0.26 + 0.12 * i as f32);
            let k = rounded_rect_cov(px, py, cx, s * 0.81, s * 0.035, s * 0.028, s * 0.012);
            over(&mut c, [255.0, 255.0, 255.0], k * 0.85);
        }
        Rgba([c[0] as u8, c[1] as u8, c[2] as u8, (a * 255.0) as u8])
    })
}

/// A multi-size .ico (16..256 px), PNG-compressed.
pub fn ico() -> Vec<u8> {
    let mut out = std::io::Cursor::new(Vec::new());
    let frames: Vec<_> = [16u32, 24, 32, 48, 64, 128, 256]
        .iter()
        .map(|&n| {
            let img = render(n);
            image::codecs::ico::IcoFrame::as_png(img.as_raw(), n, n, image::ExtendedColorType::Rgba8).unwrap()
        })
        .collect();
    image::codecs::ico::IcoEncoder::new(&mut out).encode_images(&frames).unwrap();
    out.into_inner()
}
