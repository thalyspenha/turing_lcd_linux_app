//! Chooses which parts of the screen to send, so a small animation stays fluid.

use crate::{
    display,
    panel::{HEIGHT, WIDTH},
};
use cairo::ImageSurface;
use std::{io::Write, ops::Range};

const W: usize = WIDTH as usize;
const H: usize = HEIGHT as usize;
/// Side of the blocks compared outside the stage.
const TILE: usize = 20;
const COLUMNS: usize = W / TILE;
/// Bytes sent beside each animation frame: about 50 ms at the 128 KB/s measured on the LCD.
const BUDGET: usize = 6 * 1024;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub x: usize,
    pub y: usize,
    pub w: usize,
    pub h: usize,
}

pub const FULL: Rect = Rect {
    x: 0,
    y: 0,
    w: W,
    h: H,
};

impl Rect {
    fn bytes(self) -> usize {
        self.w * self.h * 2
    }
}

/// The whole surface in the LCD's RGB565, row by row.
pub fn pixels(surface: &mut ImageSurface) -> Result<Vec<u16>, String> {
    let data = surface.data().map_err(|e| e.to_string())?;
    Ok(data
        .as_chunks::<4>()
        .0
        .iter()
        .map(|pixel| display::rgb565(u32::from_ne_bytes(*pixel)))
        .collect())
}

/// Remembers what the LCD shows and plans the rectangles that bring it up to date.
#[derive(Default)]
pub struct Painter {
    shown: Option<Vec<u16>>,
    /// Block where the next search outside the stage starts.
    cursor: usize,
}

impl Painter {
    pub fn new() -> Self {
        Self::default()
    }

    /// Forgets the LCD contents, after something else was drawn on it.
    pub fn reset(&mut self) {
        self.shown = None;
    }

    /// Rectangles to send now: what moved in the rows of `stage`, then a limited share of the
    /// other changes. Each search outside the stage resumes where the last one ended.
    pub fn plan(&mut self, wanted: &[u16], stage: Range<usize>) -> Vec<Rect> {
        self.search(wanted, stage, BUDGET)
    }

    /// Brings the LCD up to date with a whole drawing, sending only what changed. Returns the
    /// bytes sent.
    pub fn update(
        &mut self,
        out: &mut impl Write,
        frame: &mut ImageSurface,
    ) -> Result<usize, Box<dyn std::error::Error>> {
        let mut turned = display::turned(frame)?;
        let wanted = pixels(turned.as_mut().unwrap_or(frame))?;
        // Without a limit the search covers everything, so it can always start from the top.
        self.cursor = 0;
        let mut sent = 0;
        for rect in self.search(&wanted, 0..0, usize::MAX) {
            display::send_rect(out, &wanted, rect)?;
            self.sent(&wanted, rect);
            sent += rect.bytes();
        }
        Ok(sent)
    }

    fn search(&mut self, wanted: &[u16], stage: Range<usize>, budget: usize) -> Vec<Rect> {
        let Some(shown) = &self.shown else {
            return vec![FULL];
        };
        let changed = |area| difference(shown, wanted, area);
        let mut plan = Vec::new();
        plan.extend(changed(Rect {
            x: 0,
            y: stage.start,
            w: W,
            h: stage.len(),
        }));
        let rows: Vec<_> = strips(0..stage.start).chain(strips(stage.end..H)).collect();
        let total = rows.len() * COLUMNS;
        let mut left = budget;
        let mut step = 0;
        let mut next = self.cursor;
        while step < total {
            let index = (self.cursor + step) % total;
            let row = &rows[index / COLUMNS];
            let column = index % COLUMNS;
            let block = |column: usize| Rect {
                x: column * TILE,
                y: row.start,
                w: TILE,
                h: row.len(),
            };
            if changed(block(column)).is_none() {
                step += 1;
                continue;
            }
            let fits = left / block(column).bytes();
            if fits == 0 {
                break;
            }
            let count = (column..COLUMNS)
                .take(fits.min(total - step))
                .take_while(|column| changed(block(*column)).is_some())
                .count();
            let piece = changed(Rect {
                w: count * TILE,
                ..block(column)
            });
            if let Some(piece) = piece {
                left -= piece.bytes();
                plan.push(piece);
            }
            step += count;
            next = (index + count) % total;
        }
        self.cursor = next;
        plan
    }

    /// Records that `rect` of `wanted` was completely written to the LCD.
    pub fn sent(&mut self, wanted: &[u16], rect: Rect) {
        let shown = self.shown.get_or_insert_with(|| wanted.to_vec());
        for y in rect.y..rect.y + rect.h {
            let row = y * W + rect.x..y * W + rect.x + rect.w;
            shown[row.clone()].copy_from_slice(&wanted[row]);
        }
    }
}

fn strips(rows: Range<usize>) -> impl Iterator<Item = Range<usize>> {
    let end = rows.end;
    rows.step_by(TILE).map(move |y| y..(y + TILE).min(end))
}

/// The smallest rectangle inside `area` that holds every changed pixel.
fn difference(shown: &[u16], wanted: &[u16], area: Rect) -> Option<Rect> {
    let mut found: Option<(usize, usize, usize, usize)> = None;
    for y in area.y..area.y + area.h {
        let row = y * W + area.x..y * W + area.x + area.w;
        let (old, new) = (&shown[row.clone()], &wanted[row]);
        let Some(first) = old.iter().zip(new).position(|(a, b)| a != b) else {
            continue;
        };
        let last = old.iter().zip(new).rposition(|(a, b)| a != b)?;
        let (left, right, top, _) = found.unwrap_or((first, last, y, y));
        found = Some((left.min(first), right.max(last), top, y));
    }
    found.map(|(left, right, top, bottom)| Rect {
        x: area.x + left,
        y: top,
        w: right - left + 1,
        h: bottom - top + 1,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::display;

    const SIZE: usize = W * H;
    const STAGE: Range<usize> = 110..310;

    fn fill(screen: &mut [u16], rect: Rect, color: u16) {
        for y in rect.y..rect.y + rect.h {
            screen[y * W + rect.x..y * W + rect.x + rect.w].fill(color);
        }
    }

    fn rect(x: usize, y: usize, w: usize, h: usize) -> Rect {
        Rect { x, y, w, h }
    }

    /// A painter whose LCD already shows `screen`.
    fn showing(screen: &[u16]) -> Painter {
        let mut painter = Painter::new();
        painter.sent(screen, FULL);
        painter
    }

    #[test]
    fn first_plan_is_the_whole_screen() {
        let screen = vec![7; SIZE];
        let mut painter = Painter::new();
        assert_eq!(painter.plan(&screen, STAGE), [FULL]);
        // Nothing is taken as shown until it has been written.
        assert_eq!(painter.plan(&screen, STAGE), [FULL]);
        painter.sent(&screen, FULL);
        assert_eq!(painter.plan(&screen, STAGE), []);
        painter.reset();
        assert_eq!(painter.plan(&screen, STAGE), [FULL]);
    }

    #[test]
    fn stage_rect_covers_old_and_new_positions() {
        let mut before = vec![0; SIZE];
        let mut after = before.clone();
        fill(&mut before, rect(100, 200, 40, 40), 9);
        fill(&mut after, rect(110, 200, 40, 40), 9);
        // The square is solid, so only its two edges differ; the rectangle spans both.
        let mut painter = showing(&before);
        assert_eq!(painter.plan(&after, STAGE), [rect(100, 200, 50, 40)]);
        painter.sent(&after, rect(100, 200, 50, 40));
        assert_eq!(painter.plan(&after, STAGE), []);
    }

    #[test]
    fn irregular_shapes_are_covered_to_their_widest_row() {
        let mut after = vec![0; SIZE];
        // Wider in the middle on both sides, like a character with its arms open.
        fill(&mut after, rect(150, 200, 10, 5), 4);
        fill(&mut after, rect(120, 205, 70, 5), 4);
        fill(&mut after, rect(145, 210, 20, 5), 4);
        let mut painter = showing(&vec![0; SIZE]);
        assert_eq!(painter.plan(&after, STAGE), [rect(120, 200, 70, 15)]);
    }

    #[test]
    fn stage_goes_first_and_the_rest_stays_outside_it() {
        let mut painter = showing(&vec![0; SIZE]);
        let plan = painter.plan(&vec![1; SIZE], STAGE);
        assert_eq!(plan[0], rect(0, 110, W, 200));
        assert!(plan.len() > 1);
        for piece in &plan[1..] {
            assert!(piece.y + piece.h <= 110 || piece.y >= 310, "{piece:?}");
        }
    }

    #[test]
    fn metrics_respect_the_budget_and_all_arrive() {
        let before = vec![0; SIZE];
        let mut after = vec![1; SIZE];
        fill(&mut after, rect(0, 110, W, 200), 0);
        let mut painter = showing(&before);
        let mut lcd = before;
        let mut plans = 0;
        loop {
            let plan = painter.plan(&after, STAGE);
            if plan.is_empty() {
                break;
            }
            assert!(plan.iter().map(|r| r.w * r.h * 2).sum::<usize>() <= 6144);
            for piece in plan {
                fill(&mut lcd, piece, 1);
                painter.sent(&after, piece);
            }
            plans += 1;
            assert!(plans < 60, "os números não terminaram de chegar");
        }
        assert!(lcd == after);
    }

    #[test]
    fn small_changes_send_only_their_own_area() {
        let mut after = vec![0; SIZE];
        fill(&mut after, rect(25, 43, 30, 4), 5);
        let mut painter = showing(&vec![0; SIZE]);
        assert_eq!(painter.plan(&after, STAGE), [rect(25, 43, 30, 4)]);
    }

    #[test]
    fn any_changes_arrive_whole() {
        let before = vec![0; SIZE];
        let mut seed = 1u32;
        let mut random = |limit: usize| {
            seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12_345);
            (seed >> 16) as usize % limit
        };
        for _ in 0..60 {
            let mut after = before.clone();
            for _ in 0..3 {
                let (x, y) = (random(W), random(H));
                let (w, h) = (1 + random(W - x), 1 + random((H - y).min(90)));
                fill(&mut after, rect(x, y, w, h), 1);
            }
            let mut painter = showing(&before);
            let mut lcd = before.clone();
            for _ in 0..60 {
                let plan = painter.plan(&after, STAGE);
                if plan.is_empty() {
                    break;
                }
                for piece in plan {
                    let mut bytes = Vec::new();
                    display::send_rect(&mut bytes, &after, piece).unwrap();
                    for y in piece.y..piece.y + piece.h {
                        let row = y * W + piece.x..y * W + piece.x + piece.w;
                        lcd[row.clone()].copy_from_slice(&after[row]);
                    }
                    painter.sent(&after, piece);
                }
            }
            assert!(lcd == after);
        }
    }

    /// Each write to the port leaves as its own USB transfer.
    #[test]
    fn header_travels_without_pixels() {
        struct Writes(Vec<usize>);
        impl std::io::Write for Writes {
            fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
                self.0.push(bytes.len());
                Ok(bytes.len())
            }
            fn flush(&mut self) -> std::io::Result<()> {
                Ok(())
            }
        }
        let mut writes = Writes(Vec::new());
        display::send_rect(&mut writes, &vec![0; SIZE], rect(96, 198, 56, 44)).unwrap();
        assert_eq!(writes.0, [6, 56 * 44 * 2]);
    }

    #[test]
    fn busy_pieces_do_not_starve_the_others() {
        let mut screen = vec![0; SIZE];
        let mut painter = showing(&screen);
        let late = rect(0, 460, W, 1);
        fill(&mut screen, late, 3);
        for round in 1..=60 {
            fill(&mut screen, rect(0, 0, W, 100), round);
            for piece in painter.plan(&screen, STAGE) {
                painter.sent(&screen, piece);
                if piece.y == 460 && piece.x + piece.w == W {
                    return;
                }
            }
        }
        panic!("a linha 460 nunca foi enviada");
    }

    #[test]
    fn rect_header_matches_the_protocol() {
        let mut surface =
            cairo::ImageSurface::create(cairo::Format::Rgb24, W as i32, H as i32).unwrap();
        {
            let mut data = surface.data().unwrap();
            for (i, pixel) in data.as_chunks_mut::<4>().0.iter_mut().enumerate() {
                *pixel = ((i as u32 * 97) & 0xff_ffff).to_ne_bytes();
            }
        }
        let screen = pixels(&mut surface).unwrap();
        let (mut whole, mut old) = (Vec::new(), Vec::new());
        display::send_rect(&mut whole, &screen, FULL).unwrap();
        display::send(&mut old, &mut surface).unwrap();
        assert_eq!(whole[..6], [0, 0, 4, 253, 223, 197]);
        assert!(whole == old);

        let mut part = Vec::new();
        display::send_rect(&mut part, &screen, rect(112, 192, 96, 96)).unwrap();
        assert_eq!(part[..6], [28, 12, 3, 61, 31, 197]);
        assert_eq!(part.len(), 6 + 18_432);
        let second_row = &part[6 + 96 * 2..][..2];
        assert_eq!(second_row, screen[193 * W + 112].to_le_bytes());

        // A wrong rectangle must not leave the LCD waiting for pixels.
        for bad in [rect(300, 0, 21, 1), rect(0, 480, 1, 1), rect(0, 0, 0, 5)] {
            let mut out = Vec::new();
            assert!(display::send_rect(&mut out, &screen, bad).is_err());
            assert!(out.is_empty());
        }
    }

    /// Reads the rectangles in `bytes` into `screen`, as the LCD does.
    fn receive(mut bytes: &[u8], screen: &mut [u16]) {
        while let Some((header, rest)) = bytes.split_at_checked(6) {
            assert_eq!(header[5], 197);
            let packed = header[..5].iter().fold(0u64, |p, b| p << 8 | u64::from(*b));
            let [x, y, right, bottom] = [30, 20, 10, 0].map(|s| (packed >> s & 1023) as usize);
            let w = right + 1 - x;
            let (body, next) = rest.split_at(w * (bottom + 1 - y) * 2);
            let colors = body
                .as_chunks::<2>()
                .0
                .iter()
                .map(|p| u16::from_le_bytes(*p));
            for (index, color) in colors.enumerate() {
                screen[(y + index / w) * W + x + index % w] = color;
            }
            bytes = next;
        }
        assert!(bytes.is_empty());
    }

    #[test]
    fn panels_are_updated_exactly_with_few_bytes() {
        use crate::{metrics::Stats, palette::Theme, panel, usage::Usage};
        let stats = |clock: &str, cpu, temp: &str| Stats {
            clock: clock.into(),
            uptime: "UP 02h 30m".into(),
            cpu: Some(cpu),
            gpu: None,
            ram: 75,
            memory: "12.0 GiB".into(),
            cpu_temp: temp.into(),
            gpu_temp: String::new(),
            memory_total: 0,
        };
        for theme in [
            Theme::System,
            Theme::Terminal,
            Theme::Batman,
            Theme::Cassete,
            Theme::Planta,
        ] {
            let name = theme.name();
            let mut screen = vec![0; SIZE];
            let mut painter = Painter::new();
            for (index, stats) in [
                stats("12:59:59", 9, "52°C"),
                stats("13:00:00", 100, ""),
                stats("13:00:01", 12, "61°C"),
                stats("13:00:01", 12, "61°C"),
            ]
            .iter()
            .enumerate()
            {
                let mut frame = panel::draw_theme(
                    stats,
                    &Usage::default(),
                    &crate::weather::Weather::default(),
                    &crate::podman::Podman::default(),
                    0,
                    theme,
                )
                .unwrap();
                let mut bytes = Vec::new();
                let sent = painter.update(&mut bytes, &mut frame).unwrap();
                receive(&bytes, &mut screen);
                // A whole frame must leave the LCD showing the same.
                let mut whole = Vec::new();
                display::send(&mut whole, &mut frame).unwrap();
                let mut wanted = vec![0; SIZE];
                receive(&whole, &mut wanted);
                assert!(screen == wanted, "{name} {index}");
                match index {
                    0 => assert_eq!(sent, SIZE * 2),
                    3 => assert_eq!(sent, 0),
                    _ => assert!((1..SIZE / 2).contains(&sent), "{name} {sent}"),
                }
            }
        }
    }
}
