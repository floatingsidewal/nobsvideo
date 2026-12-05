//! Line icons drawn with the egui painter on a 24-unit grid.

use eframe::egui::{pos2, vec2, Color32, CornerRadius, Painter, Pos2, Rect, Shape, Stroke, StrokeKind};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Icon {
    Play,
    Pause,
    Prev,
    Next,
    Volume,
    Mute,
    Loop,
    Full,
    Open,
    Folder,
    Trash,
    Info,
    Camera,
    Close,
}

pub fn paint(p: &Painter, r: Rect, icon: Icon, c: Color32) {
    let s = r.width().min(r.height()) / 24.0;
    let o = r.center() - vec2(12.0 * s, 12.0 * s);
    let pt = |x: f32, y: f32| pos2(o.x + x * s, o.y + y * s);
    let st = Stroke::new((1.7 * s).max(1.0), c);
    let line = |pts: &[(f32, f32)]| {
        p.add(Shape::line(pts.iter().map(|&(x, y)| pt(x, y)).collect(), st));
    };
    let fill = |pts: &[(f32, f32)]| {
        p.add(Shape::convex_polygon(pts.iter().map(|&(x, y)| pt(x, y)).collect(), c, Stroke::NONE));
    };
    let arc = |cx: f32, cy: f32, rad: f32, a0: f32, a1: f32| -> Vec<Pos2> {
        (0..=24)
            .map(|i| {
                let a = a0 + (a1 - a0) * i as f32 / 24.0;
                pt(cx + rad * a.cos(), cy + rad * a.sin())
            })
            .collect()
    };
    let rect = |x0: f32, y0: f32, x1: f32, y1: f32, rr: f32| {
        p.rect_stroke(Rect::from_min_max(pt(x0, y0), pt(x1, y1)), CornerRadius::same((rr * s) as u8), st, StrokeKind::Middle);
    };
    use std::f32::consts::PI;
    match icon {
        Icon::Play => fill(&[(7.0, 4.5), (20.0, 12.0), (7.0, 19.5)]),
        Icon::Pause => {
            p.rect_filled(Rect::from_min_max(pt(6.0, 5.0), pt(10.0, 19.0)), CornerRadius::same((1.2 * s) as u8), c);
            p.rect_filled(Rect::from_min_max(pt(14.0, 5.0), pt(18.0, 19.0)), CornerRadius::same((1.2 * s) as u8), c);
        }
        Icon::Prev => {
            fill(&[(18.0, 6.0), (18.0, 18.0), (8.5, 12.0)]);
            line(&[(6.0, 6.0), (6.0, 18.0)]);
        }
        Icon::Next => {
            fill(&[(6.0, 6.0), (15.5, 12.0), (6.0, 18.0)]);
            line(&[(18.0, 6.0), (18.0, 18.0)]);
        }
        Icon::Volume | Icon::Mute => {
            fill(&[(3.5, 9.0), (7.5, 9.0), (7.5, 15.0), (3.5, 15.0)]);
            fill(&[(7.5, 9.0), (12.5, 4.5), (12.5, 19.5), (7.5, 15.0)]);
            if icon == Icon::Volume {
                p.add(Shape::line(arc(12.5, 12.0, 4.0, -PI / 4.0, PI / 4.0), st));
                p.add(Shape::line(arc(12.5, 12.0, 7.5, -PI / 3.5, PI / 3.5), st));
            } else {
                line(&[(15.5, 9.0), (21.0, 15.0)]);
                line(&[(21.0, 9.0), (15.5, 15.0)]);
            }
        }
        Icon::Loop => {
            line(&[(5.0, 13.0), (5.0, 9.0), (7.0, 7.0), (19.0, 7.0)]);
            line(&[(16.0, 4.0), (19.0, 7.0), (16.0, 10.0)]);
            line(&[(19.0, 11.0), (19.0, 15.0), (17.0, 17.0), (5.0, 17.0)]);
            line(&[(8.0, 14.0), (5.0, 17.0), (8.0, 20.0)]);
        }
        Icon::Full => {
            line(&[(4.0, 9.0), (4.0, 4.0), (9.0, 4.0)]);
            line(&[(15.0, 4.0), (20.0, 4.0), (20.0, 9.0)]);
            line(&[(20.0, 15.0), (20.0, 20.0), (15.0, 20.0)]);
            line(&[(9.0, 20.0), (4.0, 20.0), (4.0, 15.0)]);
        }
        Icon::Open | Icon::Folder => {
            line(&[(3.0, 18.5), (3.0, 6.0), (9.0, 6.0), (11.0, 8.0), (20.0, 8.0), (20.0, 18.5), (3.0, 18.5)]);
            if icon == Icon::Open {
                line(&[(11.5, 16.0), (11.5, 11.0)]);
                line(&[(9.0, 13.0), (11.5, 10.5), (14.0, 13.0)]);
            }
        }
        Icon::Trash => {
            line(&[(4.0, 6.5), (20.0, 6.5)]);
            line(&[(9.0, 6.5), (9.5, 4.0), (14.5, 4.0), (15.0, 6.5)]);
            line(&[(6.0, 6.5), (7.0, 20.0), (17.0, 20.0), (18.0, 6.5)]);
            line(&[(10.0, 10.0), (10.3, 16.5)]);
            line(&[(14.0, 10.0), (13.7, 16.5)]);
        }
        Icon::Info => {
            p.circle_stroke(pt(12.0, 12.0), 8.5 * s, st);
            line(&[(12.0, 11.0), (12.0, 16.5)]);
            p.circle_filled(pt(12.0, 7.8), 1.1 * s, c);
        }
        Icon::Camera => {
            rect(3.0, 7.0, 21.0, 19.0, 2.5);
            line(&[(8.0, 7.0), (9.5, 4.5), (14.5, 4.5), (16.0, 7.0)]);
            p.circle_stroke(pt(12.0, 13.0), 3.5 * s, st);
        }
        Icon::Close => {
            line(&[(6.0, 6.0), (18.0, 18.0)]);
            line(&[(18.0, 6.0), (6.0, 18.0)]);
        }
    }
}
