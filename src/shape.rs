//! The look: cursor outlines that can melt into each other, and the materials they are made of.

use crate::glide::Glide;
use tiny_skia::*;

pub const ARROW: usize = 0;
pub const HAND: usize = 1;
pub const TEXT: usize = 2;
pub const DROP: usize = 3;
pub const LOADER: usize = 4;
pub const RESIZE_WE: usize = 5;
pub const RESIZE_NS: usize = 6;
pub const RESIZE_NWSE: usize = 7;
pub const RESIZE_NESW: usize = 8;
pub const TICK: usize = 9;
/// The magnifier, with a plus or a minus on it.
pub const ZOOM_IN: usize = 10;
pub const ZOOM_OUT: usize = 11;
/// Four arrows, not allowed, crosshair, help, up arrow.
pub const MOVE: usize = 12;
pub const NO: usize = 13;
pub const CROSS: usize = 14;
pub const HELP: usize = 15;
pub const UP: usize = 16;
/// A browser's open hand, and the same hand holding something.
pub const OPEN: usize = 17;
pub const GRAB: usize = 18;
/// Arrow with a spinner (IDC_APPSTARTING), spreadsheet cell cross, copy (+), and alias (shortcut).
pub const PROGRESS: usize = 19;
pub const CELL: usize = 20;
pub const COPY: usize = 21;
pub const ALIAS: usize = 22;
pub const COL_RESIZE: usize = 23;
pub const ROW_RESIZE: usize = 24;
pub const SHAPES: usize = 25;

pub const GLASS: usize = 0;
pub const METAL: usize = 1;
pub const INK: usize = 2;
pub const CLAY: usize = 3;
/// Not a material to pick but a switch: black and white, as easy to see as it gets.
pub const CONTRAST: usize = 4;

/// Every outline has the same number of points, so blending them is just adding.
const N: usize = 90;
type Outline = [(f32, f32); N];

/// Window size and hot spot in design pixels. The hot spot is (0, 0) in every outline.
pub const SIZE: f32 = 150.0;
pub const ORIGIN: f32 = 65.0;
pub const BASE: f32 = 1.12;

const PATHS: [&str; 8] = [
    "M 3 0 Q 4.6 0 6 1.3 L 22 16.2 Q 25.6 20.2 20.6 20.7 L 14.2 21.2 Q 11.8 21.4 10.2 23.2 L 6 27.8 Q 2.2 31 1.6 26 L 0 3.4 Q -.2 0 3 0",
    "M 0 -1 Q 3 -1 3 2 L 3 11 Q 5 9.5 7 11 Q 9 10 11 12 Q 14 11.5 14 15 L 14 21 Q 14 30 5 30 Q -2 30 -5 25 L -10 17.5 Q -11 14 -7.5 14 L -3 17 L -3 2 Q -3 -1 0 -1",
    "M 0 -13 Q 1.8 -13 1.8 -11 L 1.8 11 Q 1.8 13 0 13 Q -1.8 13 -1.8 11 L -1.8 -11 Q -1.8 -13 0 -13",
    "M 4 0 Q 8.4 0 10.2 3 Q 12 5.4 12 8 Q 12 11 10 13.5 Q 7.6 16 4 16 Q .4 16 -2 13.5 Q -4 11 -4 8 Q -4 5.4 -2.2 3 Q -.4 0 4 0",
    "M 3 12.5 Q 5 10.3 7 12.3 L 9.6 15 L 17 6.6 Q 19 4.6 21 6.4 Q 22.8 8.2 21 10.2 L 11.6 20.6 Q 9.6 22.6 7.6 20.6 L 3 16 Q 1.2 14.4 3 12.5",
    "M -1 .6 Q 0 -.4 1 .6 L 6.6 6.6 Q 7.8 8.2 5.8 8.4 L 2 8.4 L 2 22 Q 2 24 0 24 Q -2 24 -2 22 L -2 8.4 L -5.8 8.4 Q -7.8 8.2 -6.6 6.6 L -1 .6",
    "M -8.2 1 L -8.2 -8 Q -8.2 -10.2 -6.1 -10.2 Q -4 -10.2 -4 -8 L -4 -3 L -3.8 -11 Q -3.8 -13.2 -1.7 -13.2 Q .4 -13.2 .4 -11 L .4 -3.4 L .6 -10.2 Q .6 -12.4 2.7 -12.4 Q 4.8 -12.4 4.8 -10.2 L 4.8 -2.8 L 5 -7.4 Q 5 -9.6 7 -9.6 Q 9 -9.6 9 -7.4 L 9 4 Q 9 13 .5 13 Q -4.5 13 -7 9 L -12.6 2.2 Q -14.2 -.2 -12.2 -1.4 Q -10.6 -2.2 -9.2 -.6 L -8.2 1",
    "M -8.2 1 L -8.2 -3 Q -8.2 -5.2 -6.1 -5.2 Q -4 -5.2 -4 -2.6 L -3.8 -4.4 Q -3.8 -6.6 -1.7 -6.6 Q .4 -6.6 .4 -3.4 L .6 -4.2 Q .6 -6.4 2.7 -6.4 Q 4.8 -6.4 4.8 -3 Q 5 -5.4 7 -5.4 Q 9 -5.4 9 -3.2 L 9 4 Q 9 12 .5 12 Q -4.5 12 -7 8.6 L -10.6 3.6 Q -11.6 1.4 -10 .8 Q -8.8 .4 -8.2 1",
];
/// The upper quarter of the four arrows and of the crosshair.
const ARM: &str =
    "-1.9 -1.9 L -1.9 -8.2 L -4.4 -8.2 Q -6 -8.4 -4.9 -9.6 L -1 -13.6 Q 0 -14.6 1 -13.6 L 4.9 -9.6 Q 6 -8.4 4.4 -8.2 L 1.9 -8.2 L 1.9 -1.9";
const HAIR: &str = "-1.3 -1.3 L -1.3 -12 Q -1.3 -13.2 0 -13.2 Q 1.3 -13.2 1.3 -12 L 1.3 -1.3";
const CELL_ARM: &str = "-3.2 -3.2 L -3.2 -10.5 Q -3.2 -11.5 -2.2 -11.5 L 2.2 -11.5 Q 3.2 -11.5 3.2 -10.5 L 3.2 -3.2";
const RESIZE: &str = "M -13 0 L -7.4 -5.6 Q -5.5 -7 -5.5 -4.6 L -5.5 -2 L 5.5 -2 L 5.5 -4.6 Q 5.5 -7 7.4 -5.6 L 13 0 L 7.4 5.6 Q 5.5 7 5.5 4.6 L 5.5 2 L -5.5 2 L -5.5 4.6 Q -5.5 7 -7.4 5.6 L -13 0";
const COL_BAR: &str = "M -13 0 L -7.4 -5.2 Q -5.6 -6.5 -5.6 -4.2 L -5.6 -1.6 L -1.8 -1.6 L -1.8 -11 Q -1.8 -12.6 0 -12.6 Q 1.8 -12.6 1.8 -11 L 1.8 -1.6 L 5.6 -1.6 L 5.6 -4.2 Q 5.6 -6.5 7.4 -5.2 L 13 0 L 7.4 5.2 Q 5.6 6.5 5.6 4.2 L 5.6 1.6 L 1.8 1.6 L 1.8 11 Q 1.8 12.6 0 12.6 Q -1.8 12.6 -1.8 11 L -1.8 1.6 L -5.6 1.6 L -5.6 4.2 Q -5.6 6.5 -7.4 5.2 L -13 0";

/// Loader character for each material: length, how much it breathes, thickness, speed.
const FLOW: [(f32, f32, f32, f32); 5] =
    [(1.5, 3.3, 4.3, 1.0), (3.0, 0.5, 3.6, 1.25), (1.8, 3.4, 4.9, 1.1), (1.3, 1.3, 5.6, 0.7), (2.4, 1.2, 4.4, 1.0)];

/// Radius of the magnifier.
const LENS: f32 = 10.0;

/// Reads the M/L/Q paths above and returns N points evenly spaced along them.
fn outline(d: &str) -> Outline {
    let mut t = d.split_whitespace();
    let mut poly: Vec<(f32, f32)> = vec![];
    while let Some(cmd) = t.next() {
        let mut p = || {
            let mut n = || t.next().unwrap().parse::<f32>().unwrap();
            (n(), n())
        };
        if cmd == "Q" {
            let (a, b, c) = (*poly.last().unwrap(), p(), p());
            for i in 1..=12 {
                let u = i as f32 / 12.0;
                let mix = |a: f32, b: f32, c: f32| (1.0 - u) * (1.0 - u) * a + 2.0 * u * (1.0 - u) * b + u * u * c;
                poly.push((mix(a.0, b.0, c.0), mix(a.1, b.1, c.1)));
            }
        } else {
            poly.push(p());
        }
    }
    let len = |w: &[(f32, f32)]| (w[1].0 - w[0].0).hypot(w[1].1 - w[0].1);
    let total: f32 = poly.windows(2).map(len).sum();
    let (mut seg, mut before) = (0, 0.0);
    std::array::from_fn(|i| {
        let at = total * i as f32 / N as f32;
        while seg + 2 < poly.len() && before + len(&poly[seg..seg + 2]) < at {
            before += len(&poly[seg..seg + 2]);
            seg += 1;
        }
        let (a, b) = (poly[seg], poly[seg + 1]);
        let u = ((at - before) / len(&poly[seg..seg + 2]).max(1e-6)).min(1.0);
        (a.0 + (b.0 - a.0) * u, a.1 + (b.1 - a.1) * u)
    })
}

/// A quarter, repeated all the way around.
fn four(quarter: &str, close: &str) -> Outline {
    let mut path = String::new();
    for turn in 0..4 {
        path += if turn == 0 { "M " } else { "L " };
        let mut t = quarter.split_whitespace();
        while let Some(word) = t.next() {
            let Ok(mut x) = word.parse::<f32>() else {
                path += &format!("{word} ");
                continue;
            };
            let mut y: f32 = t.next().unwrap().parse().unwrap();
            (0..turn).for_each(|_| (x, y) = (-y, x));
            path += &format!("{x} {y} ");
        }
    }
    outline(&(path + "L " + close))
}

/// Middle of the help bubble. Its point is the hot spot.
const BUBBLE: f32 = 12.6;

/// A magnifier around the hot spot with its handle to the lower right, a plain disc, and a bubble.
fn round() -> [Outline; 3] {
    let arc = |at: f32, from: i32, to: i32, r: f32| {
        (from..=to).step_by(6).map(move |a| {
            let (s, c) = (a as f32).to_radians().sin_cos();
            format!("L {} {} ", at + c * r, at + s * r)
        })
    };
    let closed = |path: String| outline(&path.replacen('L', "M", 1));
    [
        closed(arc(0.0, -90, 30, LENS).chain(arc(14.0, -45, 135, 2.7)).chain(arc(0.0, 60, 270, LENS)).collect()),
        closed(arc(0.0, -90, 270, LENS).collect()),
        closed(arc(0.7, -135, -135, 1.0).chain(arc(BUBBLE, -78, 168, LENS)).chain(arc(0.7, -135, -135, 1.0)).collect()),
    ]
}

fn turned(o: Outline, degrees: f32) -> Outline {
    let (s, c) = degrees.to_radians().sin_cos();
    o.map(|(x, y)| (x * c - y * s, x * s + y * c))
}

/// Loading: a stream with a round head that stretches out and gathers in as it circles.
fn stream(t: f32, material: usize) -> Outline {
    let (short, breath, thick, speed) = FLOW[material];
    let t = t * speed;
    let e = (1.0 - (t * 2.6).cos()) / 2.0;
    let (len, head) = (short + breath * e, t * 5.2 + e * 1.5);
    let half = N / 2;
    std::array::from_fn(|i| {
        let (k, side) = if i < half { (half - 1 - i, 1.0) } else { (i - half, -1.0) };
        let u = (k as f32 / (half - 1) as f32).powf(1.7);
        let cap = (0.4 / len).min(0.45);
        let round = if u < cap { (1.0 - (1.0 - u / cap).powi(2)).max(0.0).sqrt() } else { 1.0 };
        let h = (thick * (1.0 - u).sqrt() * (1.0 - 0.35 * u) + 0.5) * round;
        let (a, r) = (head - len * u, 11.0 + side * h);
        (10.0 + a.cos() * r, 13.0 + a.sin() * r)
    })
}

pub fn rgba(r: u8, g: u8, b: u8, a: f32) -> Color {
    Color::from_rgba8(r, g, b, (a.clamp(0.0, 1.0) * 255.0) as u8)
}

pub fn mix(a: Color, b: Color, t: f32) -> Color {
    let t = t.clamp(0.0, 1.0);
    let m = |a: f32, b: f32| a + (b - a) * t;
    Color::from_rgba(m(a.red(), b.red()), m(a.green(), b.green()), m(a.blue(), b.blue()), m(a.alpha(), b.alpha())).unwrap_or(a)
}

pub fn gradient(from: (f32, f32), to: (f32, f32), stops: &[(f32, Color)]) -> Paint<'static> {
    let stops: Vec<_> = stops.iter().map(|s| GradientStop::new(s.0, s.1)).collect();
    let shader = LinearGradient::new(from.into(), to.into(), stops, SpreadMode::Pad, Transform::identity());
    Paint { shader: shader.unwrap_or(Shader::SolidColor(Color::TRANSPARENT)), ..Paint::default() }
}

/// White light that fades out from `at`.
fn glow(at: (f32, f32), r: f32, a: f32) -> Paint<'static> {
    let stops = vec![GradientStop::new(0.0, rgba(255, 255, 255, a)), GradientStop::new(1.0, rgba(255, 255, 255, 0.0))];
    let shader = RadialGradient::new(at.into(), 0.0, at.into(), r.max(0.1), stops, SpreadMode::Pad, Transform::identity());
    Paint { shader: shader.unwrap_or(Shader::SolidColor(Color::TRANSPARENT)), ..Paint::default() }
}

pub fn solid(c: Color) -> Paint<'static> {
    Paint { shader: Shader::SolidColor(c), ..Paint::default() }
}

/// What is on the screen behind the cursor, as 0xRRGGBB pixels.
#[derive(Default)]
pub struct Behind {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    pub px: Vec<u32>,
}

impl Behind {
    /// Colour at a point on the screen, blended between pixels. None outside what was read.
    fn at(&self, x: f32, y: f32) -> Option<[f32; 3]> {
        let (x, y) = (x - self.x as f32 - 0.5, y - self.y as f32 - 0.5);
        if x < 0.0 || y < 0.0 || x >= (self.w - 1) as f32 || y >= (self.h - 1) as f32 {
            return None;
        }
        let (i, j) = (x as usize, y as usize);
        let (u, v) = (x - i as f32, y - j as f32);
        let p = |i: usize, j: usize| self.px[j * self.w as usize + i];
        let (a, b, c, d) = (p(i, j), p(i + 1, j), p(i, j + 1), p(i + 1, j + 1));
        Some([16, 8, 0].map(|s| {
            let ch = |p: u32| (p >> s & 255) as f32;
            (ch(a) * (1.0 - u) + ch(b) * u) * (1.0 - v) + (ch(c) * (1.0 - u) + ch(d) * u) * v
        }))
    }
}

impl Behind {
    /// Average brightness (0 to 255) of a square of the screen.
    pub fn brightness(&self, x: i32, y: i32, side: i32) -> Option<u32> {
        let (mut sum, mut n) = (0, 0);
        for y in y.max(self.y)..(y + side).min(self.y + self.h) {
            for x in x.max(self.x)..(x + side).min(self.x + self.w) {
                let p = self.px[((y - self.y) * self.w + x - self.x) as usize];
                sum += ((p >> 16 & 255) * 77 + (p >> 8 & 255) * 150 + (p & 255) * 29) >> 8;
                n += 1;
            }
        }
        (n > 0).then(|| sum / n)
    }
}

/// How wide the bending edge of the glass is, and how far it throws the picture, in design pixels.
const BEVEL: f32 = 7.5;
const THROW: f32 = 15.0;

/// For a point inside the outline: the direction to the nearest edge, scaled by how strongly it bends.
fn bend(p: (f32, f32), edge: &[(f32, f32)], bevel: f32) -> (f32, f32) {
    let (mut best, mut to) = (f32::MAX, (0.0, 0.0));
    let mut a = edge[edge.len() - 1];
    for &b in edge {
        let (ex, ey) = (b.0 - a.0, b.1 - a.1);
        let u = (((p.0 - a.0) * ex + (p.1 - a.1) * ey) / (ex * ex + ey * ey).max(1e-6)).clamp(0.0, 1.0);
        let d = (a.0 + ex * u - p.0, a.1 + ey * u - p.1);
        let q = d.0 * d.0 + d.1 * d.1;
        if q < best {
            (best, to) = (q, d);
        }
        a = b;
    }
    let d = best.sqrt();
    let k = (1.0 - (d / bevel).min(1.0)).powi(2) / d.max(0.35);
    (to.0 * k, to.1 * k)
}

/// Real glass: every pixel shows what is behind it, pulled inward near the edge. Red, green and blue
/// bend by slightly different amounts, which gives the faint colour split of thick glass.
pub fn glass(out: &mut PixmapMut, edge: &[(f32, f32)], inside: &Mask, behind: &Behind, corner: (f32, f32), scale: f32) -> bool {
    surface(out, edge, inside, (BEVEL * scale, 0), scale, |x, y, bx, by| {
        let one = |split: f32| behind.at(corner.0 + x - bx * THROW * scale * split, corner.1 + y - by * THROW * scale * split);
        // a touch brighter than the background, the way thick glass gathers light
        let lit = |c: f32| c * 1.05 + 5.0;
        Some([lit(one(0.9)?[0]), lit(one(1.0)?[1]), lit(one(1.1)?[2])])
    })
}

/// Polished metal: a rounded edge that mirrors a bright sky above and a dark floor below, around a
/// soft silver middle. `turn` slides the reflection as the cursor travels.
fn chrome(out: &mut PixmapMut, edge: &[(f32, f32)], inside: &Mask, middle: (f32, f32), size: f32, turn: f32, scale: f32) {
    const MIRROR: [(f32, [f32; 3]); 8] = [
        (-1.0, [150.0, 160.0, 172.0]), // light thrown back up by the floor
        (-0.72, [70.0, 78.0, 90.0]),
        (-0.36, [128.0, 138.0, 150.0]),
        (-0.12, [190.0, 198.0, 207.0]),
        (0.06, [226.0, 231.0, 236.0]),
        (0.26, [246.0, 249.0, 251.0]),
        (0.5, [205.0, 213.0, 221.0]),
        (0.8, [255.0, 255.0, 255.0]),
    ];
    surface(out, edge, inside, (9.0 * scale, 4), scale, |x, y, bx, by| {
        let slope = -(bx * 0.55 + by * 0.83);
        let across = ((x - middle.0) * 0.6 - (y - middle.1) * 0.8) / size;
        let v = (slope * 1.05 + 0.08 + (across * 2.2 + turn).sin() * 0.2).clamp(-1.0, 0.799);
        let n = MIRROR.iter().position(|m| m.0 > v).unwrap_or(1).max(1);
        let ((a, from), (b, to)) = (MIRROR[n - 1], MIRROR[n]);
        let u = (v - a) / (b - a);
        let u = u * u * (3.0 - 2.0 * u);
        Some(std::array::from_fn(|i| from[i] + (to[i] - from[i]) * u))
    });
}

/// Colours every pixel inside the outline, given its place and which way (and how steeply) the
/// surface slopes there. `bevel` is how wide the sloping edge is, and how often to smooth it. Pixels without a colour are left alone; false when none had one.
fn surface(
    out: &mut PixmapMut,
    edge: &[(f32, f32)],
    inside: &Mask,
    bevel: (f32, usize),
    scale: f32,
    color: impl Fn(f32, f32, f32, f32) -> Option<[f32; 3]>,
) -> bool {
    let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
    for p in edge {
        (x0, y0, x1, y1) = (x0.min(p.0), y0.min(p.1), x1.max(p.0), y1.max(p.1));
    }
    let (w, h) = (out.width() as usize, out.height() as usize);
    let (x0, y0) = (x0.floor().max(0.0) as usize, y0.floor().max(0.0) as usize);
    let (x1, y1) = ((x1.ceil() as usize).min(w - 1), (y1.ceil() as usize).min(h - 1));
    // big cursors work the bending out on a coarser grid and blend between, to stay fast
    let q = (scale / 1.4).ceil().max(1.0) as usize;
    let (gw, gh) = ((x1 - x0) / q + 2, (y1 - y0) / q + 2);
    let mask = inside.data();
    let grid_len = gw * gh;
    thread_local! {
        static SCRATCH: std::cell::RefCell<(Vec<(f32, f32)>, Vec<(f32, f32)>)> = const { std::cell::RefCell::new((Vec::new(), Vec::new())) };
    }
    SCRATCH.with(|cell| {
        let both: &mut (Vec<(f32, f32)>, Vec<(f32, f32)>) = &mut cell.borrow_mut();
        let (grid, old) = (&mut both.0, &mut both.1);
        grid.clear();
        grid.reserve(grid_len);
        for gy in 0..gh {
            let y = y0 + gy * q;
            for gx in 0..gw {
                let x = x0 + gx * q;
                let slope = bend((x as f32 + 0.5, y as f32 + 0.5), edge, bevel.0);
                // just outside, the nearest edge lies the other way
                let out = bevel.1 > 0 && (x >= w || y >= h || mask[y * w + x] == 0);
                grid.push(if out { (-slope.0, -slope.1) } else { slope });
            }
        }
        for _ in 0..bevel.1 {
            old.clear();
            old.extend_from_slice(grid);
            for y in 1..gh - 1 {
                for x in 1..gw - 1 {
                    let i = y * gw + x;
                    let sum = [i, i, i - 1, i + 1, i - gw, i + gw].iter().fold((0.0, 0.0), |s, &j| (s.0 + old[j].0, s.1 + old[j].1));
                    grid[i] = (sum.0 / 6.0, sum.1 / 6.0);
                }
            }
        }
        let px = out.pixels_mut();
        let mut found = false;
        for y in y0..=y1 {
            for x in x0..=x1 {
                let cover = mask[y * w + x];
                if cover == 0 {
                    continue;
                }
                let (gx, gy) = ((x - x0) / q, (y - y0) / q);
                let (u, v) = (((x - x0) % q) as f32 / q as f32, ((y - y0) % q) as f32 / q as f32);
                let (a, b) = (grid[gy * gw + gx], grid[gy * gw + gx + 1]);
                let (c, d) = (grid[(gy + 1) * gw + gx], grid[(gy + 1) * gw + gx + 1]);
                let l = |a: f32, b: f32, c: f32, d: f32| (a * (1.0 - u) + b * u) * (1.0 - v) + (c * (1.0 - u) + d * u) * v;
                let (bx, by) = (l(a.0, b.0, c.0, d.0), l(a.1, b.1, c.1, d.1));
                let Some(new) = color(x as f32 + 0.5, y as f32 + 0.5, bx, by) else { continue };
                found = true;
                let k = cover as f32 / 255.0;
                let [r, g, b] = new.map(|c| (c.clamp(0.0, 255.0) * k) as u8);
                let under = px[y * w + x];
                let over = |new: u8, old: u8| new.saturating_add((old as f32 * (1.0 - k)) as u8);
                let alpha = over(cover, under.alpha());
                let (r, g, b) = (over(r, under.red()), over(g, under.green()), over(b, under.blue()));
                if let Some(p) = PremultipliedColorU8::from_rgba(r.min(alpha), g.min(alpha), b.min(alpha), alpha) {
                    px[y * w + x] = p;
                }
            }
        }
        found
    })
}

pub struct Artist {
    shapes: [Outline; SHAPES],
    inside: Option<Mask>,
    outside: Option<Mask>,
}

pub struct Look<'a> {
    pub material: usize,
    /// Pixels per design pixel, including the chosen cursor size.
    pub scale: f32,
    /// Seconds, drives the loader.
    pub time: f32,
    pub behind: Option<&'a Behind>,
    /// Where the canvas's top left corner is on the screen.
    pub corner: (f32, f32),
}

impl Artist {
    pub fn new() -> Self {
        let r = outline(RESIZE);
        let col = outline(COL_BAR);
        let p = PATHS.map(outline);
        let [lens, disc, bubble] = round();
        Artist {
            shapes: [
                p[0],
                p[1],
                p[2],
                p[3],
                stream(0.0, 0),
                r,
                turned(r, 90.0),
                turned(r, 45.0),
                turned(r, -45.0),
                p[4],
                lens,
                lens,
                four(ARM, "-1.9 -1.9"),
                disc,
                four(HAIR, "-1.3 -1.3"),
                bubble,
                p[5],
                p[6],
                p[7],
                p[0],
                four(CELL_ARM, "-3.2 -3.2"),
                p[0],
                p[0],
                col,
                turned(col, 90.0),
            ],
            inside: None,
            outside: None,
        }
    }

    /// Where a point of the design lands, with the cursor's size, lean and stretch.
    fn place(g: &Glide, at: (f32, f32), scale: f32) -> impl Fn((f32, f32)) -> (f32, f32) {
        let k = BASE * scale * g.press.x as f32;
        let (sin, cos) = (g.lean.x as f32).to_radians().sin_cos();
        let e = [0, 1].map(|n| (g.stretch[n].x as f32).clamp(-0.42, 0.42));
        move |(x, y)| {
            let (u, v) = ((x * cos - y * sin) * k, (x * sin + y * cos) * k);
            ((1.0 + e[0]) * u + e[1] * v + at.0, e[1] * u + (1.0 - e[0]) * v + at.1)
        }
    }

    fn edge(&self, g: &Glide, at: (f32, f32), scale: f32) -> Outline {
        let place = Self::place(g, at, scale);
        std::array::from_fn(|i| {
            let (mut x, mut y) = (0.0, 0.0);
            for (s, b) in self.shapes.iter().zip(&g.blend) {
                x += s[i].0 * b.x as f32;
                y += s[i].1 * b.x as f32;
            }
            place((x, y))
        })
    }

    /// The ring and the plus or minus on the magnifier, where the plus folds into a minus. Also the bar across
    /// "not allowed" and the question mark on "help".
    fn sign(out: &mut PixmapMut, g: &Glide, at: (f32, f32), look: &Look) {
        let [plus, minus, no, help, progress, copy, alias] =
            [ZOOM_IN, ZOOM_OUT, NO, HELP, PROGRESS, COPY, ALIAS].map(|s| (g.blend[s].x as f32).clamp(0.0, 1.0));
        let zoom = (plus + minus).min(1.0);
        if zoom.max(no).max(help).max(progress).max(copy).max(alias) < 0.02 {
            return;
        }
        let place = Self::place(g, at, look.scale);
        let t = g.tone.x as f32;
        let color = match look.material {
            METAL => rgba(40, 48, 60, 1.0),
            INK => mix(rgba(255, 240, 236, 1.0), rgba(53, 9, 31, 1.0), t),
            CLAY => rgba(140, 46, 42, 1.0),
            CONTRAST => mix(rgba(255, 255, 255, 1.0), rgba(0, 0, 0, 1.0), t),
            _ => mix(rgba(22, 22, 26, 1.0), rgba(255, 255, 255, 1.0), t),
        };
        let badge_bg = match look.material {
            METAL => rgba(242, 246, 250, 0.96),
            INK => mix(rgba(53, 9, 31, 0.96), rgba(255, 240, 236, 0.96), t),
            CLAY => rgba(255, 232, 218, 0.96),
            CONTRAST => mix(rgba(0, 0, 0, 1.0), rgba(255, 255, 255, 1.0), t),
            _ => mix(rgba(255, 255, 255, 0.92), rgba(28, 30, 36, 0.88), t),
        };
        let line = |out: &mut PixmapMut, points: &[(f32, f32)], width: f32, alpha: f32| {
            if alpha < 0.02 {
                return;
            }
            let mut pb = PathBuilder::new();
            for (i, &p) in points.iter().enumerate() {
                let (x, y) = place(p);
                if i == 0 { pb.move_to(x, y) } else { pb.line_to(x, y) }
            }
            let mut color = color;
            color.apply_opacity(alpha.min(1.0));
            let stroke = Stroke { width: width * look.scale, line_cap: LineCap::Round, ..Stroke::default() };
            if let Some(path) = pb.finish() {
                out.stroke_path(&path, &solid(color), &stroke, Transform::identity(), None);
            }
        };
        let badge_disc = |out: &mut PixmapMut, center: (f32, f32), radius: f32, alpha: f32| {
            if alpha < 0.02 {
                return;
            }
            let (cx, cy) = place(center);
            let r = radius * look.scale;
            if let Some(circle) = PathBuilder::from_circle(cx, cy, r) {
                let mut bg = badge_bg;
                bg.apply_opacity(alpha.min(1.0));
                out.fill_path(&circle, &solid(bg), FillRule::Winding, Transform::identity(), None);
                let mut rim = color;
                rim.apply_opacity((alpha * 0.72).min(1.0));
                let stroke = Stroke { width: 0.9 * look.scale, ..Stroke::default() };
                out.stroke_path(&circle, &solid(rim), &stroke, Transform::identity(), None);
            }
        };
        let ring: [(f32, f32); 49] = std::array::from_fn(|i| {
            let (s, c) = (i as f32 / 48.0 * std::f32::consts::TAU).sin_cos();
            (c * 7.6, s * 7.6)
        });
        line(out, &ring, 0.8, 0.4 * zoom);
        let long = 3.9 * zoom;
        line(out, &[(-long, 0.0), (long, 0.0)], 2.1, zoom);
        let tall = long * plus / (plus + minus).max(0.01);
        if tall > 0.1 {
            line(out, &[(0.0, -tall), (0.0, tall)], 2.1, zoom);
        }
        let inner_ring = ring.map(|p| (p.0 * 0.78, p.1 * 0.78));
        line(out, &inner_ring, 2.1, no);
        line(out, &[(-4.0 * no, -4.0 * no), (4.0 * no, 4.0 * no)], 2.1, no);
        let (x, y) = (BUBBLE, BUBBLE - 2.2);
        let hook: [(f32, f32); 16] = std::array::from_fn(|idx| match idx {
            14 => (x, y + 3.4),
            15 => (x, y + 4.0),
            i => {
                let (s, c) = ((i as i32 - 5) as f32 * 0.33).sin_cos();
                (x + s * 3.0, y - c * 3.0)
            }
        });
        line(out, &hook, 1.9, help);
        line(out, &[(x, y + 7.2), (x, y + 7.3)], 2.2, help);
        // mini spinner badge for IDC_APPSTARTING ("progress")
        if progress > 0.02 {
            let (bx, by) = (19.5, 4.0);
            badge_disc(out, (bx, by), 6.2, progress * 0.92);
            let spin = look.time * 5.8;
            let track: [(f32, f32); 25] = std::array::from_fn(|i| {
                let (s, c) = (i as f32 / 24.0 * std::f32::consts::TAU).sin_cos();
                (bx + c * 3.6, by + s * 3.6)
            });
            line(out, &track, 1.5, progress * 0.28);
            let arc: [(f32, f32); 17] = std::array::from_fn(|i| {
                let (s, c) = (spin + i as f32 / 16.0 * std::f32::consts::TAU * 0.62).sin_cos();
                (bx + c * 3.6, by + s * 3.6)
            });
            line(out, &arc, 1.8, progress);
        }
        // "+" badge for copy
        if copy > 0.02 {
            let (bx, by) = (19.5, 4.0);
            badge_disc(out, (bx, by), 5.8, copy);
            let s = 2.7 * copy;
            line(out, &[(bx - s, by), (bx + s, by)], 1.8, copy);
            line(out, &[(bx, by - s), (bx, by + s)], 1.8, copy);
        }
        // curved shortcut arrow badge for alias
        if alias > 0.02 {
            let (bx, by) = (19.5, 4.0);
            badge_disc(out, (bx, by), 5.8, alias);
            let s = alias;
            line(out, &[(bx - 2.3 * s, by + 2.3 * s), (bx - 0.6 * s, by - 0.4 * s), (bx + 2.3 * s, by - 2.1 * s)], 1.7, alias);
            line(out, &[(bx - 0.2 * s, by - 2.3 * s), (bx + 2.5 * s, by - 2.2 * s), (bx + 2.1 * s, by + 0.5 * s)], 1.7, alias);
        }
    }

    /// Draws the cursor with its hot spot at `at`, in pixels of `out`.
    pub fn draw(&mut self, out: &mut PixmapMut, g: &Glide, at: (f32, f32), look: &Look) {
        let scale = look.scale;
        if g.blend[LOADER].x > 0.001 {
            self.shapes[LOADER] = stream(look.time, look.material);
        }
        let edge = self.edge(g, at, scale);
        let mut pb = PathBuilder::new();
        pb.move_to(edge[0].0, edge[0].1);
        edge[1..].iter().for_each(|p| pb.line_to(p.0, p.1));
        pb.close();
        let Some(path) = pb.finish() else { return };
        let id = Transform::identity();
        let stroke = |w: f32| Stroke { width: w * scale, line_join: LineJoin::Round, ..Stroke::default() };

        let (w, h) = (out.width(), out.height());
        if self.inside.as_ref().is_none_or(|m| m.width() != w || m.height() != h) {
            self.inside = Mask::new(w, h);
            self.outside = Mask::new(w, h);
        }
        let (Some(inside), Some(outside)) = (self.inside.as_mut(), self.outside.as_mut()) else { return };
        inside.clear();
        inside.fill_path(&path, FillRule::Winding, true, id);
        // the shadow stays outside, or it would show through and turn the glass grey
        for (dst, &src) in outside.data_mut().iter_mut().zip(inside.data()) {
            *dst = 255 - src;
        }
        for (d, a) in [(1.5, 0.12), (3.0, 0.09), (4.5, 0.05)] {
            let t = Transform::from_translate(d * 0.5 * scale, d * scale);
            out.fill_path(&path, &solid(rgba(0, 0, 0, a)), FillRule::Winding, t, Some(outside));
        }

        let b = path.bounds();
        let (tl, br) = ((b.left(), b.top()), (b.right(), b.bottom()));
        let (cx, cy) = ((tl.0 + br.0) / 2.0, (tl.1 + br.1) / 2.0);
        let t = g.tone.x as f32;
        // light slides across the surface against the movement
        let (vx, vy) = ((g.x.v / 130.0) as f32 / scale, (g.y.v / 130.0) as f32 / scale);
        let shine =
            |r: f32, a: f32| glow((at.0 + (6.0 - vx.clamp(-9.0, 9.0)) * scale, tl.1 + (7.0 - vy.clamp(-9.0, 9.0)) * scale), r * scale, a);

        match look.material {
            METAL => {
                let size = (br.0 - tl.0).max(br.1 - tl.1).max(1.0);
                let turn = (g.x.x * 0.006 + g.y.x * 0.004) as f32 / (scale / BASE).max(1.0) + (vx - vy) * 0.03;
                chrome(out, &edge, inside, (cx, cy), size, turn, scale);
                out.fill_path(&path, &shine(7.0, 0.55), FillRule::Winding, id, None);
                out.stroke_path(&path, &solid(rgba(48, 56, 68, 0.9)), &stroke(0.7), id, None);
            }
            INK => {
                let body = [
                    (0.0, mix(rgba(74, 20, 46, 1.0), rgba(255, 255, 255, 1.0), t)),
                    (1.0, mix(rgba(30, 4, 17, 1.0), rgba(255, 230, 223, 1.0), t)),
                ];
                out.fill_path(&path, &gradient(tl, br, &body), FillRule::Winding, id, None);
                out.fill_path(&path, &shine(9.0, 0.25), FillRule::Winding, id, None);
                let line = mix(rgba(255, 255, 255, 0.85), rgba(53, 9, 31, 0.8), t);
                out.stroke_path(&path, &solid(line), &stroke(1.0), id, None);
            }
            CLAY => {
                let c = |r, g, b| rgba(r, g, b, 1.0);
                let body = [(0.0, c(255, 226, 207)), (0.5, c(247, 166, 140)), (1.0, c(212, 104, 95))];
                out.fill_path(&path, &gradient(tl, br, &body), FillRule::Winding, id, None);
                out.stroke_path(&path, &solid(rgba(150, 50, 45, 0.12)), &stroke(6.0), id, Some(inside));
                out.fill_path(&path, &shine(10.0, 0.4), FillRule::Winding, id, None);
                out.stroke_path(&path, &solid(rgba(168, 69, 63, 1.0)), &stroke(1.0), id, None);
            }
            CONTRAST => {
                let (black, white) = (rgba(0, 0, 0, 1.0), rgba(255, 255, 255, 1.0));
                let (body, edge) = (mix(black, white, t), mix(white, black, t));
                // around the outline and not in it, or the text cursor would be nothing but edge
                out.stroke_path(&path, &solid(body), &stroke(6.4), id, None);
                out.stroke_path(&path, &solid(edge), &stroke(4.6), id, None);
                out.fill_path(&path, &solid(body), FillRule::Winding, id, None);
            }
            _ => {
                let bent = look.behind.is_some_and(|b| glass(out, &edge, inside, b, look.corner, scale));
                // Clear glass has no colour of its own: a breath of white, shade near the edge, light on the rim.
                // Bent glass shows its shape by itself and needs much less of it.
                let k = if bent { 0.4 } else { 1.0 };
                let white = |a: f32| rgba(255, 255, 255, a * k);
                let body = gradient(tl, br, &[(0.0, white(0.46)), (0.5, white(0.16)), (1.0, white(0.34))]);
                out.fill_path(&path, &body, FillRule::Winding, id, None);
                for w in [9.0, 7.0, 5.0, 3.0] {
                    let shade = solid(rgba(0, 0, 0, 0.035));
                    out.stroke_path(&path, &shade, &stroke(w), id, Some(inside));
                }
                let turn = 0.86 + ((g.x.v - g.y.v) as f32 / 2600.0 / scale).clamp(-0.9, 0.9);
                let r = (br.0 - tl.0).max(br.1 - tl.1) / 2.0 + 1.0;
                let (dx, dy) = (turn.cos() * r, turn.sin() * r);
                // light gathers on the far side, opposite the highlight
                let far = glow((cx + dx * 0.45, cy + dy * 0.45), 9.0 * scale, 0.32);
                out.fill_path(&path, &far, FillRule::Winding, id, None);
                out.fill_path(&path, &shine(6.0, 0.5), FillRule::Winding, id, None);
                let w = |a| rgba(255, 255, 255, a);
                let rim = [(0.0, w(1.0)), (0.35, w(0.45)), (0.62, w(0.25)), (1.0, w(0.95))];
                let rim = gradient((cx - dx, cy - dy), (cx + dx, cy + dy), &rim);
                out.stroke_path(&path, &rim, &stroke(2.8), id, Some(inside));
                let line = mix(rgba(22, 22, 26, 0.72), rgba(0, 0, 0, 0.45), t);
                out.stroke_path(&path, &solid(line), &stroke(0.9), id, None);
            }
        }
        Self::sign(out, g, at, look);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::glide::Spring;

    fn look(material: usize, scale: f32) -> Look<'static> {
        Look { material, scale, time: 1.2, behind: None, corner: (0.0, 0.0) }
    }

    /// Clicks land where the tip is, so the tip must not drift as the cursor grows.
    #[test]
    fn the_tip_stays_put_at_every_size() {
        let mut artist = Artist::new();
        for size in [0.5, 1.0, 1.5, 2.0, 3.0f32] {
            let px = (SIZE * size) as u32;
            let mut p = Pixmap::new(px, px).unwrap();
            let o = ORIGIN * size;
            artist.draw(&mut p.as_mut(), &Glide::new(0.0, 0.0), (o, o), &look(INK, size));
            let solid = |i: u32| p.pixel(i % px, i / px).unwrap().alpha() > 128;
            let tip = (0..px * px).filter(|&i| solid(i)).map(|i| (i % px, i / px));
            let (left, top) = tip.fold((px, px), |m, p| (m.0.min(p.0), m.1.min(p.1)));
            let off = (left as f32 - o).abs().max((top as f32 - o).abs());
            assert!(off <= 1.0 + size, "tip is {off} px off at size {size}");
        }
    }

    /// Glass must bend the picture near its edge, and leave it alone in the middle of a wide shape.
    #[test]
    fn glass_bends_only_near_the_edge() {
        let square: Outline = std::array::from_fn(|i| {
            let u = i as f32 / N as f32 * 4.0;
            let (side, f) = (u as i32, u.fract() * 60.0);
            [(f, 0.0), (60.0, f), (60.0 - f, 60.0), (0.0, 60.0 - f)][side as usize]
        });
        assert_eq!(bend((30.0, 30.0), &square, BEVEL), (0.0, -0.0));
        let near = bend((58.0, 30.0), &square, BEVEL);
        assert!(near.0 > 0.4 && near.1.abs() < 0.01, "{near:?}");
    }

    /// Every shape in every material, on light, dark and a busy picture that glass must bend.
    /// Writes target/shapes.png to look at.
    #[test]
    fn every_shape_draws_inside_the_window() {
        let scale = 2.0;
        let px = (SIZE * scale) as u32;
        let o = ORIGIN * scale;
        let mut sheet = Pixmap::new(px * SHAPES as u32, px * 8).unwrap();
        let mut behind = Behind { x: 0, y: 0, w: px as i32, h: px as i32, px: vec![] };
        behind.px = (0..px * px)
            .map(|i| {
                let (x, y) = (i % px, i / px);
                if (y / 5) % 5 == 0 {
                    0xE8503A
                } else if (x / 5) % 6 == 0 {
                    0x7FD0D6
                } else {
                    0x20242C
                }
            })
            .collect();
        let mut artist = Artist::new();
        for row in 0..8u32 {
            let material = [GLASS, GLASS, GLASS, METAL, INK, CLAY, CONTRAST, CONTRAST][row as usize];
            let dark = matches!(row, 1 | 7);
            for s in 0..SHAPES {
                let mut g = Glide::new(0.0, 0.0);
                g.blend = [Spring::default(); SHAPES];
                g.blend[s].x = 1.0;
                g.tone.x = dark as u8 as f64;
                // stretched as far as it ever gets, to prove nothing is cut off
                g.stretch[0].x = 0.42;
                let mut one = Pixmap::new(px, px).unwrap();
                artist.draw(&mut one.as_mut(), &g, (o, o), &look(material, scale));
                let seen = |x: u32, y: u32| one.pixel(x, y).unwrap().alpha() > 0;
                assert!((0..px).any(|x| (0..px).any(|y| seen(x, y))), "shape {s} is empty");
                assert!(!(0..px).any(|i| seen(i, 0) || seen(0, i) || seen(i, px - 1) || seen(px - 1, i)), "shape {s} is cut off");

                g.stretch[0].x = 0.0;
                one.fill(Color::TRANSPARENT);
                let mut l = look(material, scale);
                l.behind = (row == 2).then_some(&behind);
                artist.draw(&mut one.as_mut(), &g, (o, o), &l);
                if material == CONTRAST {
                    // both have to be there in every shape: one of them shows on any background
                    let many =
                        |v: u8| one.pixels().iter().filter(|p| p.alpha() == 255 && p.red() == v && p.green() == v && p.blue() == v).count();
                    assert!(many(0) > 80 && many(255) > 80, "shape {s}: {} black, {} white", many(0), many(255));
                }
                let mut back = Pixmap::new(px, px).unwrap();
                back.fill([rgba(255, 255, 255, 1.0), rgba(60, 12, 36, 1.0)][dark as usize]);
                if row == 2 {
                    for (p, c) in back.pixels_mut().iter_mut().zip(&behind.px) {
                        *p = PremultipliedColorU8::from_rgba((c >> 16) as u8, (c >> 8) as u8, *c as u8, 255).unwrap();
                    }
                }
                back.draw_pixmap(0, 0, one.as_ref(), &PixmapPaint::default(), Transform::identity(), None);
                sheet.draw_pixmap(
                    (s as u32 * px) as i32,
                    (row * px) as i32,
                    back.as_ref(),
                    &PixmapPaint::default(),
                    Transform::identity(),
                    None,
                );
            }
        }
        sheet.save_png(concat!(env!("CARGO_MANIFEST_DIR"), "/target/shapes.png")).unwrap();
    }
}
