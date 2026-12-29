//! The Sprite theme: the character in a jungle clearing, above large metrics set in the soil.
//!
//! Everything is drawn on a grid of 2 px cells, the same as the character, and enlarged without
//! smoothing.

use crate::{
    metrics::Stats,
    panel::{HEIGHT, WIDTH},
};
use cairo::{Context, Filter, Format, ImageSurface};
use std::{ops::Range, sync::OnceLock};

mod jungle;
mod letters;

/// Rows that belong to the character. Everything else there stands still.
pub const STAGE: Range<usize> = 10..160;
const COLUMNS: i32 = WIDTH / 2;
const ROWS: i32 = HEIGHT / 2;
/// First row of the ground, in cells.
const FLOOR: i32 = 75;

pub fn draw(stats: &Stats, sprite: &ImageSurface) -> Result<ImageSurface, cairo::Error> {
    static SCENERY: OnceLock<Canvas> = OnceLock::new();
    let mut canvas = SCENERY.get_or_init(jungle::scenery).clone();
    jungle::metrics(&mut canvas, stats);
    canvas.finish(sprite)
}

/// How many of `cells` are lit. Anything above zero lights at least one.
fn share(value: Option<u64>, cells: i32) -> i32 {
    let value = value.unwrap_or_default().min(100) as i32;
    (value * cells + 50) / 100 + i32::from(value > 0 && value * cells < 50)
}

/// A repeatable pseudorandom number for a position.
fn noise(x: i32, y: i32, seed: u32) -> u32 {
    let mut n = (x as u32).wrapping_mul(0x9e37_79b1)
        ^ (y as u32).wrapping_mul(0x85eb_ca77)
        ^ seed.wrapping_mul(0xc2b2_ae3d);
    n = (n ^ n >> 15).wrapping_mul(0x2c1b_3c6d);
    n = (n ^ n >> 12).wrapping_mul(0x297a_2d39);
    n ^ n >> 15
}

/// Ordered dithering: true for `level` of every 16 cells.
fn dither(x: i32, y: i32, level: i32) -> bool {
    const BAYER: [[i32; 4]; 4] = [[0, 8, 2, 10], [12, 4, 14, 6], [3, 11, 1, 9], [15, 7, 13, 5]];
    BAYER[(y & 3) as usize][(x & 3) as usize] < level
}

#[derive(Clone)]
struct Canvas {
    cells: Vec<u32>,
}

impl Canvas {
    fn new() -> Self {
        Self {
            cells: vec![0; (COLUMNS * ROWS) as usize],
        }
    }

    fn put(&mut self, x: i32, y: i32, color: u32) {
        if (0..COLUMNS).contains(&x) && (0..ROWS).contains(&y) {
            self.cells[(y * COLUMNS + x) as usize] = color;
        }
    }

    fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, color: u32) {
        for row in y..y + h {
            for column in x..x + w {
                self.put(column, row, color);
            }
        }
    }

    fn disc(&mut self, cx: i32, cy: i32, r: i32, color: u32) {
        for y in -r..=r {
            for x in -r..=r {
                if x * x + y * y <= r * r + r / 2 {
                    self.put(cx + x, cy + y, color);
                }
            }
        }
    }

    /// Draws `rows`, asking `color` for each letter. `.` is clear.
    fn bitmap(
        &mut self,
        x: i32,
        y: i32,
        rows: &[&str],
        color: impl Fn(i32, i32, u8) -> Option<u32>,
    ) {
        for (row, line) in (0..).zip(rows) {
            for (column, cell) in (0..).zip(line.bytes()) {
                if cell != b'.'
                    && let Some(color) = color(column, row, cell)
                {
                    self.put(x + column, y + row, color);
                }
            }
        }
    }

    fn finish(self, sprite: &ImageSurface) -> Result<ImageSurface, cairo::Error> {
        let mut small = ImageSurface::create(Format::Rgb24, COLUMNS, ROWS)?;
        let stride = small.stride() as usize;
        {
            let mut data = small.data().map_err(|_| cairo::Error::SurfaceFinished)?;
            for (row, line) in self.cells.chunks(COLUMNS as usize).enumerate() {
                for (column, color) in line.iter().enumerate() {
                    let at = row * stride + column * 4;
                    data[at..at + 4].copy_from_slice(&color.to_ne_bytes());
                }
            }
        }
        let surface = ImageSurface::create(Format::Rgb24, WIDTH, HEIGHT)?;
        let ctx = Context::new(&surface)?;
        ctx.save()?;
        ctx.scale(2., 2.);
        ctx.set_source_surface(&small, 0., 0.)?;
        ctx.source().set_filter(Filter::Nearest);
        ctx.paint()?;
        ctx.restore()?;
        // Even coordinates keep the character on the same grid as the scenery.
        let left = (WIDTH - sprite.width()) / 4 * 2;
        let top = FLOOR * 2 - sprite.height();
        ctx.set_source_surface(sprite, f64::from(left), f64::from(top))?;
        ctx.paint()?;
        drop(ctx);
        Ok(surface)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::panel::{HEIGHT, WIDTH};

    const WHITE: u32 = 0xffffff;

    fn stats(clock: &str, cpu: Option<u64>, gpu: Option<u64>) -> Stats {
        Stats {
            clock: clock.into(),
            uptime: "UP 02h 30m".into(),
            cpu,
            gpu,
            ram: 75,
            memory: "12.0 GiB".into(),
            cpu_temp: "52°C".into(),
            gpu_temp: String::new(),
            memory_total: 0,
        }
    }

    fn sprite(width: i32, height: i32) -> ImageSurface {
        let surface = ImageSurface::create(Format::ARgb32, width, height).unwrap();
        let ctx = Context::new(&surface).unwrap();
        ctx.set_source_rgb(1., 1., 1.);
        ctx.paint().unwrap();
        surface
    }

    fn scene(stats: &Stats, sprite: &ImageSurface) -> Vec<u32> {
        let mut surface = draw(stats, sprite).unwrap();
        assert_eq!((surface.width(), surface.height()), (WIDTH, HEIGHT));
        let data = surface.data().unwrap();
        data.as_chunks::<4>()
            .0
            .iter()
            .map(|pixel| u32::from_ne_bytes(*pixel) & 0xffffff)
            .collect()
    }

    /// Rows where two drawings differ.
    fn changed(a: &[u32], b: &[u32]) -> Vec<usize> {
        let width = WIDTH as usize;
        (0..HEIGHT as usize)
            .filter(|y| a[y * width..][..width] != b[y * width..][..width])
            .collect()
    }

    #[test]
    fn sprite_stands_on_the_floor_and_stays_on_stage() {
        let stats = stats("12:34:56", Some(50), Some(10));
        let small = scene(&stats, &sprite(40, 40));
        let large = scene(&stats, &sprite(104, 128));
        let at = |x: usize, y: usize| large[y * WIDTH as usize + x];
        // 104 wide and 128 tall: x from 108 to 211, y from 22 to 149.
        for (x, y) in [(108, 22), (211, 22), (108, 149), (211, 149)] {
            assert_eq!(at(x, y), WHITE, "({x}, {y})");
        }
        for (x, y) in [(107, 50), (212, 50), (160, 21), (160, 150)] {
            assert_ne!(at(x, y), WHITE, "({x}, {y})");
        }
        let rows = changed(&small, &large);
        assert!(!rows.is_empty() && rows.iter().all(|y| STAGE.contains(y)));
    }

    #[test]
    fn largest_sprite_fits_the_stage() {
        let stats = stats("12:34:56", Some(50), Some(10));
        let rows = changed(
            &scene(&stats, &sprite(1, 1)),
            &scene(&stats, &sprite(320, 140)),
        );
        assert_eq!(rows.first(), Some(&STAGE.start));
        assert!(rows.iter().all(|y| STAGE.contains(y)));
    }

    #[test]
    fn changing_stats_does_not_touch_the_stage() {
        let sprite = sprite(40, 40);
        let idle = scene(&stats("11:11:11", Some(5), Some(0)), &sprite);
        let later = scene(&stats("08:58:08", Some(5), Some(0)), &sprite);
        assert!(idle == later, "o tema não mostra relógio");
        let busy = scene(&stats("11:11:11", Some(100), None), &sprite);
        let rows = changed(&idle, &busy);
        assert!(rows.iter().all(|y| !STAGE.contains(y)), "{rows:?}");
        assert!(!rows.is_empty());
        // Nothing is cut at the edges of the screen: only the scenery reaches them.
        let width = WIDTH as usize;
        for (index, (a, b)) in idle.iter().zip(&busy).enumerate() {
            let (x, y) = (index % width, index / width);
            assert!(
                a == b || ((18..302).contains(&x) && y < HEIGHT as usize - 20),
                "({x}, {y})"
            );
        }
    }

    #[test]
    fn bananas_follow_the_value() {
        let sprite = sprite(40, 40);
        // Yellow cells in the row of bananas of the CPU.
        let lit = |cpu| {
            let frame = scene(&stats("", cpu, None), &sprite);
            let rows = &frame[232 * WIDTH as usize..256 * WIDTH as usize];
            rows.iter().filter(|p| **p == 0xffd820).count()
        };
        assert_eq!([lit(None), lit(Some(0))], [0, 0]);
        let steps = [1, 10, 25, 48, 75, 100].map(|cpu| lit(Some(cpu)));
        assert!(
            steps[0] > 0 && steps.is_sorted_by(|a, b| a < b),
            "{steps:?}"
        );
        assert_eq!(lit(Some(100)), 10 * lit(Some(10)));
        assert_eq!(lit(Some(250)), lit(Some(100)));
    }

    #[test]
    fn longest_texts_do_not_touch() {
        let number = letters::number_width("100%");
        for detail in ["105°C", "125.6 GiB"] {
            let end = jungle::LEFT + letters::text_width(detail, 1);
            assert!(end + 4 < jungle::RIGHT - number, "{detail}");
        }
    }
}
