//! Runs the Sprite theme over time: reads the CPU, advances the animation and sends the changes.

use crate::{
    display,
    metrics::Stats,
    partial::{self, Painter, Rect},
    scene,
    sprite::{Mood, MoodTracker, Sprites},
};
use cairo::ImageSurface;
use std::{
    io::{self, Write},
    time::{Duration, Instant},
};

/// Shortest time between two animation frames.
pub const FRAME: Duration = Duration::from_nanos(1_000_000_000 / 6);
const READING: Duration = Duration::from_secs(1);

pub struct Show {
    sprites: Sprites,
    painter: Painter,
    tracker: MoodTracker,
    mood: Mood,
    frame: usize,
    /// Numbers on display, which may be older than the last reading.
    stats: Option<Stats>,
    next_reading: Option<Instant>,
    interval: Duration,
    shown_at: Option<Instant>,
}

impl Show {
    /// `interval` is the pause between updates of the numbers. The character ignores it.
    pub fn new(sprites: Sprites, interval: Duration) -> Self {
        Self {
            sprites,
            painter: Painter::new(),
            tracker: MoodTracker::default(),
            mood: Mood::default(),
            frame: 0,
            stats: None,
            next_reading: None,
            interval,
            shown_at: None,
        }
    }

    pub fn set_interval(&mut self, interval: Duration) {
        self.interval = interval;
    }

    /// Sends the whole screen next time, after something else was drawn on the LCD.
    pub fn reset(&mut self) {
        self.painter.reset();
    }

    pub fn mood(&self) -> Mood {
        self.mood
    }

    /// Draws the next animation frame, taking a new reading when a second has passed.
    pub fn step(
        &mut self,
        now: Instant,
        sample: &mut dyn FnMut() -> Result<Stats, String>,
    ) -> Result<ImageSurface, String> {
        self.frame += 1;
        let due = self.next_reading.is_none_or(|at| now >= at);
        if due || self.stats.is_none() {
            let stats = sample()?;
            // Counting from the planned time keeps the clock from skipping seconds. After a long
            // delay it starts over, since two close readings would say little about the CPU.
            let planned = self
                .next_reading
                .filter(|at| now.duration_since(*at) < READING / 5)
                .unwrap_or(now);
            self.next_reading = Some(planned + READING);
            let mood = self.tracker.update(stats.cpu);
            if mood != self.mood || self.stats.is_none() {
                self.mood = mood;
                self.frame = 0;
            }
            // Readings land on animation frames, so allow the pause to end one frame early.
            if self
                .shown_at
                .is_none_or(|at| now.duration_since(at) + FRAME * 2 > self.interval)
            {
                self.stats = Some(stats);
                self.shown_at = Some(now);
            }
        }
        let stats = self.stats.as_ref().ok_or("Sem leitura das métricas.")?;
        let frames = self.sprites.frames(self.mood);
        scene::draw(stats, &frames[self.frame % frames.len()]).map_err(|e| e.to_string())
    }

    /// Writes what changed since the last call, in complete rectangles. Returns the bytes sent.
    pub fn transmit(
        &mut self,
        out: &mut impl Write,
        frame: &mut ImageSurface,
    ) -> io::Result<usize> {
        let wanted = partial::pixels(frame).map_err(io::Error::other)?;
        let mut sent = 0;
        for rect in self.painter.plan(&wanted, scene::STAGE) {
            display::send_rect(out, &wanted, rect)?;
            self.painter.sent(&wanted, rect);
            sent += size(rect);
        }
        Ok(sent)
    }
}

/// Header and pixels.
fn size(rect: Rect) -> usize {
    6 + rect.w * rect.h * 2
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        panel::{HEIGHT, WIDTH},
        partial::FULL,
        scene::STAGE,
    };

    const W: usize = WIDTH as usize;

    fn show(interval: u64) -> Show {
        // Each mood has its own width, and each frame its own height.
        let strip = |width: i32| {
            [20, 40, 60]
                .map(|height| {
                    let surface =
                        ImageSurface::create(cairo::Format::ARgb32, width, height).unwrap();
                    let ctx = cairo::Context::new(&surface).unwrap();
                    ctx.set_source_rgb(1., 1., 1.);
                    ctx.paint().unwrap();
                    drop(ctx);
                    surface
                })
                .into()
        };
        let sprites = Sprites::from_frames([strip(40), strip(80), strip(120)]);
        Show::new(sprites, Duration::from_secs(interval))
    }

    fn stats(second: u64, cpu: u64) -> Stats {
        Stats {
            clock: format!("12:34:{:02}", second % 60),
            uptime: String::new(),
            cpu: Some(cpu),
            gpu: Some(second * 7 % 101),
            ram: 40,
            memory: "8.0 GiB".into(),
            cpu_temp: "50°C".into(),
            gpu_temp: "40°C".into(),
            memory_total: 0,
        }
    }

    fn rows(frame: &mut ImageSurface) -> Vec<u16> {
        partial::pixels(frame).unwrap()
    }

    /// Width and height of the white character.
    fn character(screen: &[u16]) -> (usize, usize) {
        let stage = &screen[STAGE.start * W..150 * W];
        let lines: Vec<_> = stage
            .chunks(W)
            .map(|row| row.iter().filter(|p| **p == 0xffff).count())
            .filter(|count| *count > 0)
            .collect();
        (lines[0], lines.len())
    }

    #[test]
    fn mood_changes_the_animation() {
        let mut show = show(1);
        let start = Instant::now();
        let mut seen = Vec::new();
        for step in 0..12u32 {
            let mut frame = show
                .step(start + FRAME * step, &mut || Ok(stats(0, 90)))
                .unwrap();
            seen.push(character(&rows(&mut frame)));
        }
        // Calm until the second reading, a second later, then furious from its first frame.
        assert_eq!(seen[..4], [(40, 20), (40, 40), (40, 60), (40, 20)]);
        let change = seen.iter().position(|(width, _)| *width == 120).unwrap();
        assert!((6..=7).contains(&change), "{seen:?}");
        assert_eq!(seen[change..change + 3], [(120, 20), (120, 40), (120, 60)]);
        assert_eq!(show.mood(), Mood::Furious);
    }

    #[test]
    fn interval_holds_the_numbers_but_not_the_character() {
        let mut show = show(60);
        let start = Instant::now();
        let mut second = 0;
        let mut readings = 0;
        let mut draw = |show: &mut Show, step: u32| {
            let mut frame = show
                .step(start + FRAME * step, &mut || {
                    second += 1;
                    readings += 1;
                    Ok(stats(second, 10))
                })
                .unwrap();
            rows(&mut frame)
        };
        let first = draw(&mut show, 0);
        let mut moved = false;
        for step in 1..30 {
            let next = draw(&mut show, step);
            for y in (0..HEIGHT as usize).filter(|y| !STAGE.contains(y)) {
                assert!(first[y * W..][..W] == next[y * W..][..W], "linha {y}");
            }
            moved |= first != next;
        }
        assert!(moved);
        // A shorter pause shows the latest numbers on the next reading.
        show.set_interval(Duration::from_secs(1));
        let mut later = first.clone();
        for step in 30..37 {
            later = draw(&mut show, step);
        }
        assert!(first[STAGE.end * W..] != later[STAGE.end * W..]);
        // The CPU is still read once per second, whatever the pause.
        assert!((6..=7).contains(&readings), "{readings}");
    }

    /// Applies every rectangle of `bytes` to `screen`, as the LCD does.
    fn decode(mut bytes: &[u8], screen: &mut [u16]) -> Vec<Rect> {
        let mut found = Vec::new();
        while !bytes.is_empty() {
            assert_eq!(bytes[5], 197);
            let packed = bytes[..5].iter().fold(0u64, |p, b| p << 8 | u64::from(*b));
            let part = |shift: u32| (packed >> shift & 1023) as usize;
            let (x, y) = (part(30), part(20));
            let rect = Rect {
                x,
                y,
                w: part(10) + 1 - x,
                h: part(0) + 1 - y,
            };
            let (data, rest) = bytes[6..].split_at(rect.w * rect.h * 2);
            for (row, line) in data.chunks(rect.w * 2).enumerate() {
                for (column, pixel) in line.as_chunks::<2>().0.iter().enumerate() {
                    screen[(y + row) * W + x + column] = u16::from_le_bytes(*pixel);
                }
            }
            found.push(rect);
            bytes = rest;
        }
        found
    }

    #[test]
    fn screen_rebuilt_from_the_bytes_matches_the_drawing() {
        let mut show = show(1);
        let start = Instant::now();
        let mut lcd = vec![0x1234; W * HEIGHT as usize];
        let mut last = None;
        for step in 0..60u32 {
            let second = u64::from(step) / 6;
            let mut frame = show
                .step(start + FRAME * step, &mut || {
                    Ok(stats(second, second * 20 % 101))
                })
                .unwrap();
            let mut bytes = Vec::new();
            let sent = show.transmit(&mut bytes, &mut frame).unwrap();
            assert_eq!(sent, bytes.len());
            let rects = decode(&bytes, &mut lcd);
            assert_eq!(rects.contains(&FULL), step == 0, "passo {step}");
            // The character is never late: its rows match on every step.
            let wanted = rows(&mut frame);
            let stage = STAGE.start * W..STAGE.end * W;
            assert!(lcd[stage.clone()] == wanted[stage], "passo {step}");
            last = Some(frame);
        }
        let mut frame = last.unwrap();
        for _ in 0..60 {
            let mut bytes = Vec::new();
            if show.transmit(&mut bytes, &mut frame).unwrap() == 0 {
                assert!(lcd == rows(&mut frame));
                show.reset();
                show.transmit(&mut bytes, &mut frame).unwrap();
                assert_eq!(decode(&bytes, &mut lcd), [FULL]);
                return;
            }
            decode(&bytes, &mut lcd);
        }
        panic!("a tela nunca ficou em dia");
    }

    #[test]
    fn slow_first_frame_does_not_bunch_the_readings() {
        let mut show = show(1);
        let start = Instant::now();
        let mut readings = Vec::new();
        // The first frame fills the screen and takes 2.4 s.
        for millis in std::iter::once(0).chain((2400..6000).step_by(170)) {
            let now = start + Duration::from_millis(millis);
            show.step(now, &mut || {
                readings.push(millis);
                Ok(stats(0, 10))
            })
            .unwrap();
        }
        assert!(readings.len() >= 4);
        for pair in readings.windows(2) {
            assert!(pair[1] - pair[0] >= 800, "{readings:?}");
        }
    }

    #[test]
    fn readings_do_not_drift_away_from_the_clock() {
        let mut show = show(1);
        let start = Instant::now();
        let mut readings = 0;
        // Steps of 180 ms never fall exactly on a second.
        for step in 0..334u32 {
            show.step(start + Duration::from_millis(180) * step, &mut || {
                readings += 1;
                Ok(stats(0, 10))
            })
            .unwrap();
        }
        assert!((60..=61).contains(&readings), "{readings} em 60 s");
    }
}
