//! A jungle clearing. The ground is cut open, with one layer of soil for each metric.

use super::{COLUMNS, Canvas, FLOOR, ROWS, dither, letters, noise, share};
use crate::{metrics::Stats, panel::percentage};

const MIST: [u32; 5] = [0x3f8f94, 0x5aa9a0, 0x7cc0a8, 0xa0d4b0, 0xc4e6bc];
const FAR: u32 = 0x58a094;
const MIDDLE: u32 = 0x2f7470;
const NEAR: u32 = 0x174a4a;
const LEAF: [u32; 3] = [0x0c2a24, 0x1c5a2c, 0x3f8f34];
const CREAM: u32 = 0xfff3cf;

/// First and last columns of the metrics.
pub const LEFT: i32 = 10;
pub const RIGHT: i32 = COLUMNS - 10;

/// The part that never changes, so the LCD receives it only once.
pub fn scenery() -> Canvas {
    let mut canvas = Canvas::new();
    sky(&mut canvas);
    ground(&mut canvas);
    canvas
}

pub fn metrics(c: &mut Canvas, stats: &Stats) {
    let rows = [
        ("CPU", stats.cpu, &stats.cpu_temp, 0xffb04a),
        ("GPU", stats.gpu, &stats.gpu_temp, 0x8fdc6a),
        ("RAM", Some(stats.ram), &stats.memory, 0x7cc8f0),
    ];
    for (index, (name, value, detail, tint)) in (0..).zip(rows) {
        let y = 88 + index * 50;
        letters::text(c, LEFT, y, 2, name, tint);
        letters::text(c, LEFT, y + 17, 1, detail, CREAM);
        let percent = percentage(value);
        let x = RIGHT - letters::number_width(&percent);
        let color = |row| if row < 12 { CREAM } else { 0xffd978 };
        letters::number(c, x, y, &percent, color);
        bananas(c, y + 28, share(value, 120));
    }
}

/// Colour of a banana cell, `None` outside it. The crescent is what is left of one disc after
/// another covers its top.
fn banana(x: i32, y: i32, on: bool) -> Option<u32> {
    let inside = |x: i32, y: i32| {
        let (x, y) = (x * 2, y * 2);
        let disc = |cx: i32, cy: i32, r: i32| (x - cx).pow(2) + (y - cy).pow(2) <= r * r;
        disc(13, 7, 13) && !disc(10, -3, 14) && y >= 2
    };
    if matches!((x, y), (12, 0..=1) | (11, 0)) {
        return Some(if on { 0x8a9a30 } else { 0x4a3830 });
    }
    if !inside(x, y) {
        let near = [(1, 0), (-1, 0), (0, 1), (0, -1)]
            .iter()
            .any(|(dx, dy)| inside(x + dx, y + dy));
        return near.then_some(if on { 0x2a1206 } else { 0x120c0c });
    }
    Some(if !on {
        0x4a3830
    } else if !inside(x, y + 1) || !inside(x + 1, y + 1) {
        0xc87810
    } else if !inside(x, y - 1) {
        0xfff6a0
    } else if !inside(x, y + 2) {
        0xf4b018
    } else {
        0xffd820
    })
}

/// Ten bananas. `lit` counts columns, twelve for each one.
fn bananas(c: &mut Canvas, y: i32, lit: i32) {
    for index in 0..10 {
        // Slivers of one or two columns would look like loose pixels.
        let part = match (lit - index * 12).clamp(0, 12) {
            1..=3 if index == 0 => 4,
            0..=2 => 0,
            10.. => 99,
            part => part,
        };
        for row in -1..13 {
            for column in -1..15 {
                if let Some(color) = banana(column, row, column < part) {
                    c.put(LEFT + index * 14 + column, y + row, color);
                }
            }
        }
    }
}

fn sky(c: &mut Canvas) {
    // Light comes from the clearing behind the character, in steps joined by dithering.
    for y in 0..FLOOR {
        for x in 0..COLUMNS {
            let (dx, dy) = ((x - 80) * 10, (y - 46) * 14);
            let far = ((dx * dx + dy * dy) as f64).sqrt() as i32;
            let level = (4 * 16 - far * 16 / 210).clamp(0, 4 * 16);
            let step = level / 16;
            let next = dither(x, y, level % 16);
            c.put(x, y, MIST[(step + i32::from(next)).min(4) as usize]);
        }
    }
    for (layer, (color, gap)) in (0..).zip([(FAR, 26), (MIDDLE, 46), (NEAR, 62)]) {
        for side in [-1, 1] {
            let mut x = gap;
            while x < 96 {
                let seed = noise(x, side, layer as u32);
                let center = 80 + side * x;
                let w = 2 + layer + (seed % 2) as i32;
                c.rect(center - w / 2, 0, w, FLOOR, color);
                // Roots.
                c.rect(center - w / 2 - 1, FLOOR - 4, w + 2, 4, color);
                x += 9 + layer * 4 + (seed >> 5) as i32 % 6;
            }
        }
        // A continuous canopy, lower towards the sides.
        for x in (-4..COLUMNS + 4).step_by(4) {
            let seed = noise(x, layer, 21);
            let depth = (x - 80).abs() / 7 + 4 - layer * 5 + (seed % 5) as i32;
            if depth > -2 {
                c.rect(x - 2, 0, 4, depth, color);
                c.disc(x, depth, 3 + (seed >> 8) as i32 % 3, color);
            }
        }
        // Undergrowth.
        for x in 0..COLUMNS {
            let away = (x - 80).abs() - gap + 8;
            let height = (away / 5).clamp(0, 9) + (noise(x / 2, 0, layer as u32) % 4) as i32;
            if away > 0 {
                c.rect(x, FLOOR - height, 1, height, color);
            }
        }
    }
    for (x, y, dx, dy) in [(-4, 14, 40, 10), (-2, 4, 46, 4), (0, 26, 26, 18)] {
        frond(c, x, y, dx, dy);
        frond(c, COLUMNS - 1 - x, y + 2, -dx + 3, dy);
    }
    // Vines.
    for (x, length) in [(37, 40), (126, 33), (133, 46)] {
        for y in 0..length {
            let sway = [0, 0, 1, 1, 1, 0][(y / 4 % 6) as usize];
            c.put(x + sway, y, LEAF[1]);
            if y % 7 == 3 {
                c.rect(x + sway - 1, y, 1, 2, LEAF[2]);
            }
        }
    }
}

/// An arched palm leaf from a corner.
fn frond(c: &mut Canvas, x: i32, y: i32, dx: i32, dy: i32) {
    for shade in 0..3 {
        for step in 0..=40 {
            let at = |v: i32| v * step / 40;
            let px = x + at(dx);
            let py = y + at(at(dy * 2)) - at(dy) / 2 - (step * (40 - step)) / 100;
            let length = (step * (44 - step) / 44).min(9);
            for k in 0..=length {
                let lean = px + dx.signum() * k / 2;
                match shade {
                    0 => c.rect(lean, py + k, 2, 2, LEAF[0]),
                    1 if step % 4 < 2 => c.put(lean, py + k, LEAF[1]),
                    2 if step % 4 == 0 && k < length / 2 => c.put(lean, py + k, LEAF[2]),
                    _ => {}
                }
            }
            if shade == 2 {
                c.put(px, py, LEAF[2]);
            }
        }
    }
}

fn ground(c: &mut Canvas) {
    // Three layers of soil, one for each metric, with uneven borders.
    const SOIL: [(u32, u32, u32); 3] = [
        (0x3c2418, 0x4e3020, 0x281610),
        (0x2c1e22, 0x3c2a2e, 0x1c1216),
        (0x1a1c28, 0x282c3c, 0x10121a),
    ];
    for (index, (base, light, dark)) in (0..).zip(SOIL) {
        let top = [FLOOR, 133, 183][index as usize];
        for x in 0..COLUMNS {
            let edge = top + [0, 1, 1, 0, -1, -1, 0, 0][(x / 5 % 8) as usize] * index.min(1);
            c.rect(x, edge, 1, ROWS - edge, base);
            if index > 0 {
                c.put(x, edge, dark);
                c.put(x, edge + 1, light);
            }
        }
        // Stones only in the margins and in the gaps between the metrics.
        for n in 0..9 {
            let seed = noise(n, index, 5);
            let x = (seed % 160) as i32;
            let y = top + if n % 2 == 0 { -4 } else { 4 };
            if index > 0 {
                let w = 3 + (seed >> 9) as i32 % 4;
                c.rect(x, y, w, 2, light);
                c.rect(x, y + 1, w, 1, dark);
            }
        }
    }
    // Pebbles between the names and the numbers, and the bedrock at the bottom.
    for n in 0..24 {
        let seed = noise(n, 4, 12);
        let (x, y) = (66 + (seed % 26) as i32, 88 + n * 6 + (seed >> 8) as i32 % 4);
        if (0..3).any(|row| (112 + row * 50..130 + row * 50).contains(&y)) || y > 220 {
            continue;
        }
        let (_, light, dark) = SOIL[((y - 83) / 50).clamp(0, 2) as usize];
        let w = 2 + (seed >> 16) as i32 % 4;
        c.rect(x, y, w, 3, dark);
        c.rect(x, y, w, 2, light);
    }
    for x in (0..COLUMNS + 6).step_by(9) {
        let seed = noise(x, 2, 30);
        let (r, y) = (4 + (seed % 3) as i32, ROWS + (seed >> 8) as i32 % 2);
        c.disc(x, y, r + 1, 0x10121a);
        c.disc(x, y, r, 0x36405a);
        c.disc(x + 1, y + 1, r - 1, 0x242a3c);
    }
    // Grass: a bright edge, blades hanging over the soil and a shadow.
    for x in 0..COLUMNS {
        let seed = noise(x / 2, 3, 1);
        let hang = 3 + (seed % 4) as i32;
        c.rect(x, FLOOR, 1, hang + 1, 0x1c0e0a);
        c.rect(x, FLOOR, 1, hang, 0x1f6a28);
        c.rect(x, FLOOR, 1, hang - 1, 0x46a030);
        c.put(x, FLOOR, 0xb4e04c);
        if seed.is_multiple_of(3) {
            c.put(x, FLOOR + 1, 0xb4e04c);
        }
        let blade = (noise(x, 8, 2) % 9) as i32 - 5;
        if blade > 0 && (x - 80).abs() > 34 {
            c.rect(x, FLOOR - blade, 1, blade, 0x46a030);
        }
    }
}
