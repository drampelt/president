// Rebuild the original card and table textures with cargo run --example art.
use ab_glyph::{Font, FontRef, ScaleFont, point};
use tiny_skia::*;
const GOLD: u32 = 0xd7ab61;
const INK: u32 = 0x17283b;
const RED: u32 = 0xc93847;
const PAPER: u32 = 0xfff9e9;
fn paint(c: u32) -> Paint<'static> {
    let mut p = Paint::default();
    p.set_color_rgba8((c >> 16) as u8, (c >> 8) as u8, c as u8, 255);
    p
}
fn circle(p: &mut Pixmap, x: f32, y: f32, r: f32, c: u32) {
    let mut b = PathBuilder::new();
    b.push_circle(x, y, r);
    p.fill_path(
        &b.finish().unwrap(),
        &paint(c),
        FillRule::Winding,
        Transform::identity(),
        None,
    );
}
fn poly(p: &mut Pixmap, points: &[(f32, f32)], c: u32) {
    let mut b = PathBuilder::new();
    b.move_to(points[0].0, points[0].1);
    for &(x, y) in points.iter().skip(1) {
        b.line_to(x, y)
    }
    b.close();
    p.fill_path(
        &b.finish().unwrap(),
        &paint(c),
        FillRule::Winding,
        Transform::identity(),
        None,
    );
}
fn line(p: &mut Pixmap, a: (f32, f32), b: (f32, f32), w: f32, c: u32) {
    let mut path = PathBuilder::new();
    path.move_to(a.0, a.1);
    path.line_to(b.0, b.1);
    p.stroke_path(
        &path.finish().unwrap(),
        &paint(c),
        &Stroke {
            width: w,
            ..Default::default()
        },
        Transform::identity(),
        None,
    );
}
fn text(p: &mut Pixmap, s: &str, x: f32, y: f32, size: f32, c: u32) {
    let font = FontRef::try_from_slice(include_bytes!("../assets/display.ttf")).unwrap();
    let f = font.as_scaled(size);
    let mut at = x - s.chars().map(|l| f.h_advance(f.glyph_id(l))).sum::<f32>() / 2.;
    for ch in s.chars() {
        let mut glyph = f.scaled_glyph(ch);
        glyph.position = point(at, y);
        at += f.h_advance(glyph.id);
        let out = f.outline_glyph(glyph).unwrap();
        let bounds = out.px_bounds();
        out.draw(|a, b, v| {
            let x = a as i32 + bounds.min.x as i32;
            let y = b as i32 + bounds.min.y as i32;
            if !(0..256).contains(&x) || !(0..360).contains(&y) {
                return;
            }
            let i = (x + y * 256) as usize * 4;
            for j in 0..3 {
                let dest = &mut p.data_mut()[i + j];
                *dest = (*dest as f32 * (1. - v) + ((c >> (16 - j * 8)) as u8) as f32 * v) as u8;
            }
        });
    }
}
fn suit(p: &mut Pixmap, s: usize, x: f32, y: f32, r: f32) {
    let c = if s.is_multiple_of(2) { RED } else { INK };
    if s == 0 {
        poly(
            p,
            &[(x, y - r), (x + r * 0.76, y), (x, y + r), (x - r * 0.76, y)],
            c,
        );
        return;
    }
    if s == 1 || s == 3 {
        poly(
            p,
            &[
                (x, y - r * 0.3),
                (x + r * 0.15, y + r * 0.67),
                (x + r * 0.41, y + r),
                (x - r * 0.41, y + r),
                (x - r * 0.15, y + r * 0.67),
            ],
            c,
        )
    }
    if s == 1 {
        for (a, b) in [(0., -0.5), (-0.48, 0.18), (0.48, 0.18)] {
            circle(p, x + a * r, y + b * r, r * 0.48, c)
        }
    } else {
        let d = if s == 2 { 1. } else { -1. };
        let h = if s == 2 { y } else { y - r * 0.17 };
        for a in [-0.42, 0.42] {
            circle(p, x + a * r, h - d * 0.3 * r, r * 0.5, c)
        }
        poly(
            p,
            &[
                (x - r * 0.82, h - 0.09 * d * r),
                (x + r * 0.82, h - 0.09 * d * r),
                (x, h + d * 0.93 * r),
            ],
            c,
        );
    }
}
fn crown(p: &mut Pixmap, x: f32, y: f32, r: f32, c: u32) {
    let pts = [
        (-1., -0.48),
        (-0.46, -0.02),
        (0., -0.8),
        (0.46, -0.02),
        (1., -0.48),
        (0.72, 0.44),
        (-0.72, 0.44),
    ];
    poly(p, &pts.map(|(a, b)| (x + a * r, y + b * r)), c);
    for &(a, b) in &[pts[0], pts[2], pts[4]] {
        circle(p, x + a * r, y + b * r, 0.10 * r, c)
    }
    line(
        p,
        (x - r * 0.72, y + r * 0.64),
        (x + r * 0.72, y + r * 0.64),
        r * 0.13,
        c,
    );
}
fn card(id: usize) -> Pixmap {
    let mut p = Pixmap::new(256, 360).unwrap();
    p.fill(Color::from_rgba8(178, 163, 137, 255));
    for (m, color) in [(4, 0xe6dcc7), (6, PAPER)] {
        p.fill_rect(
            Rect::from_xywh(
                m as f32,
                m as f32,
                (256 - m * 2) as f32,
                (360 - m * 2) as f32,
            )
            .unwrap(),
            &paint(color),
            Transform::identity(),
            None,
        );
    }
    let s = id % 4;
    let rank = id / 4;
    let c = if s.is_multiple_of(2) { RED } else { INK };
    if id == 53 {
        for (m, color) in [(7, INK), (13, GOLD), (15, INK), (20, GOLD), (21, 0x254463)] {
            p.fill_rect(
                Rect::from_xywh(
                    m as f32,
                    m as f32,
                    (256 - m * 2) as f32,
                    (360 - m * 2) as f32,
                )
                .unwrap(),
                &paint(color),
                Transform::identity(),
                None,
            );
        }
        for i in 0..=8 {
            for j in 0..=12 {
                let x = 32. + i as f32 * 24.;
                let y = 36. + j as f32 * 24.;
                for a in [-1., 1.] {
                    line(
                        &mut p,
                        (x - 10., y + a * 10.),
                        (x + 10., y - a * 10.),
                        1.1,
                        0x547185,
                    )
                }
                circle(&mut p, x, y, 2.2, GOLD);
            }
        }
        for (r, col) in [(69., GOLD), (66., INK), (60., GOLD), (59., INK)] {
            circle(&mut p, 128., 180., r, col)
        }
        crown(&mut p, 128., 180., 36., GOLD);
        return p;
    }
    let label = [
        "3", "4", "5", "6", "7", "8", "9", "10", "J", "Q", "K", "A", "2", "★",
    ][rank];
    if id == 52 {
        text(&mut p, "JK", 33., 47., 48., RED);
        crown(&mut p, 29., 71., 15., GOLD);
    } else {
        text(
            &mut p,
            label,
            32.,
            54.,
            if rank == 7 { 53. } else { 71. },
            c,
        );
        suit(&mut p, s, 32., 82., 19.);
    }
    for y in 0..100 {
        for x in 0..64 {
            let i = (y * 256 + x) * 4;
            let v = p.data()[i..i + 4].to_vec();
            let k = p.data().len() - 4 - i;
            p.data_mut()[k..k + 4].copy_from_slice(&v);
        }
    }
    if id == 52 || (8..=10).contains(&rank) {
        for (a, b) in [(1., 1.), (1., -1.), (-1., 1.), (-1., -1.)] {
            for (w, h) in [(87., 130.), (78., 117.)] {
                line(&mut p, (128. + a * w, 180.), (128., 180. + b * h), 2., GOLD)
            }
        }
        for (r, col) in [(61., GOLD), (57., c), (49., GOLD), (47., c)] {
            circle(&mut p, 128., 180., r, col);
        }
        crown(&mut p, 128., 178., 32., PAPER);
        if id == 52 {
            text(&mut p, "Joker", 128., 276., 35., RED);
        } else {
            suit(&mut p, s, 128., 97., 13.);
            suit(&mut p, s, 128., 263., 13.);
        }
    } else if rank == 11 {
        suit(&mut p, s, 128., 180., 77.)
    } else {
        let n = if rank == 12 { 2 } else { rank + 3 };
        if n <= 3 {
            for i in 0..n {
                suit(&mut p, s, 128., 77. + 206. * i as f32 / (n - 1) as f32, 30.)
            }
        } else {
            let rows = match n {
                4 | 5 => 2,
                6..=8 => 3,
                _ => 4,
            };
            for x in [80., 176.] {
                for i in 0..rows {
                    suit(&mut p, s, x, 69. + 222. * i as f32 / (rows - 1) as f32, 22.)
                }
            }
            if n == 5 || n == 9 {
                suit(&mut p, s, 128., 180., 21.)
            }
            if n == 7 || n == 8 || n == 10 {
                suit(&mut p, s, 128., 122., 21.);
            }
            if n == 8 || n == 10 {
                suit(&mut p, s, 128., 238., 21.);
            }
        }
    }
    p
}
fn main() {
    for size in [192, 512] {
        let mut icon = Pixmap::new(size, size).unwrap();
        icon.fill(Color::from_rgba8(13, 31, 42, 255));
        let mid = size as f32 * 0.5;
        crown(&mut icon, mid, mid, mid * 0.61, GOLD);
        icon.save_png(format!("web/icon-{size}.png")).unwrap();
    }
    let mut a = Pixmap::new(2048, 2520).unwrap();
    for i in 0..54 {
        a.draw_pixmap(
            (i % 8 * 256) as i32,
            (i / 8 * 360) as i32,
            card(i).as_ref(),
            &PixmapPaint::default(),
            Transform::identity(),
            None,
        );
    }
    a.save_png("assets/deck.png").unwrap();
    let mut p = Pixmap::new(1280, 960).unwrap();
    let mut seed = 14u32;
    for y in 0..960 {
        for x in 0..1280 {
            let u = (x as f32 - 640.) / 640.;
            let v = (y as f32 - 470.) / 480.;
            let d = (u * u * 0.77 + v * v).sqrt();
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            let grain = (seed >> 27) as f32 * 0.36 - 5.5;
            let light = (1. - d * 0.65 - v * 0.09).max(0.);
            let mut rgb = [5. + light * 16., 25. + light * 90., 30. + light * 65.];
            if (d - 0.902).abs() < 0.0015 || (d - 0.922).abs() < 0.0025 {
                rgb = [107., 112., 78.]
            }
            if (d - 0.912).abs() < 0.002 && (u.atan2(v) * 86.).sin() > 0.75 {
                rgb = [147., 130., 84.]
            }
            if d > 0.96 {
                rgb = [9., 26., 31.]
            }
            if (0.966..0.982).contains(&d) {
                let k = ((d - 0.966) * 196.).sin();
                rgb = [80. + 90. * k, 57. + 70. * k, 30. + 45. * k];
            }
            let i = (x + y * 1280) * 4;
            for (j, channel) in rgb.iter().enumerate() {
                p.data_mut()[i + j] = (channel + grain) as u8;
            }
            p.data_mut()[i + 3] = 255;
        }
    }
    p.save_png("assets/felt.png").unwrap();
}
