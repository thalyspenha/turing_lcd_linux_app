//! Experiment: how fast the LCD accepts small rectangles, and whether they leave streaks.
//! Run with `cargo run --release --example teste_parcial`. It takes about 40 seconds.

use nix::sys::{
    signal::{SigSet, Signal},
    termios::tcdrain,
};
use std::{
    error::Error,
    fs::File,
    io::Write,
    sync::atomic::{AtomicBool, Ordering},
    thread,
    time::{Duration, Instant},
};
use turing::display;

const WIDTH: usize = 320;
const HEIGHT: usize = 480;
const BACKGROUND: u16 = 0x0841;
const GRID: u16 = 0x2945;

static STOP: AtomicBool = AtomicBool::new(false);

#[derive(Clone, Copy)]
struct Rect {
    x: usize,
    y: usize,
    w: usize,
    h: usize,
}

const FULL: Rect = Rect {
    x: 0,
    y: 0,
    w: WIDTH,
    h: HEIGHT,
};

/// Four packed 10-bit coordinates, both corners included, then the bitmap command.
fn header(r: Rect) -> [u8; 6] {
    assert!(r.w > 0 && r.h > 0 && r.x + r.w <= WIDTH && r.y + r.h <= HEIGHT);
    let (ex, ey) = (r.x + r.w - 1, r.y + r.h - 1);
    let packed = (r.x as u64) << 30 | (r.y as u64) << 20 | (ex as u64) << 10 | ey as u64;
    let [_, _, _, a, b, c, d, e] = packed.to_be_bytes();
    [a, b, c, d, e, 197]
}

/// Sends one complete rectangle, coloured by position on the screen.
fn send(
    port: &mut File,
    r: Rect,
    color: impl Fn(usize, usize) -> u16,
) -> Result<(), Box<dyn Error>> {
    let mut bytes = Vec::with_capacity(r.w * r.h * 2);
    for y in r.y..r.y + r.h {
        for x in r.x..r.x + r.w {
            bytes.extend(color(x, y).to_le_bytes());
        }
    }
    port.write_all(&header(r))?;
    port.write_all(&bytes)?;
    tcdrain(port)?;
    Ok(())
}

/// A grid makes displaced or overwritten pixels easy to see.
fn background(x: usize, y: usize) -> u16 {
    if x.is_multiple_of(20) || y.is_multiple_of(20) {
        GRID
    } else {
        BACKGROUND
    }
}

/// A square that bounces sideways inside `area`, over the grid.
fn animate(port: &mut File, area: Rect, frame: usize) -> Result<(), Box<dyn Error>> {
    let side = area.w / 2;
    let steps = 8;
    let phase = frame % (2 * steps);
    let step = if phase < steps {
        phase
    } else {
        2 * steps - phase
    };
    let left = area.x + (area.w - side) * step / steps;
    let top = area.y + (area.h - side) / 2;
    let color = if frame.is_multiple_of(2) {
        0xfd20
    } else {
        0x07ff
    };
    send(port, area, |x, y| {
        if (left..left + side).contains(&x) && (top..top + side).contains(&y) {
            color
        } else {
            background(x, y)
        }
    })
}

fn centered(size: usize) -> Rect {
    Rect {
        x: (WIDTH - size) / 2,
        y: (HEIGHT - size) / 2,
        w: size,
        h: size,
    }
}

fn main() -> Result<(), Box<dyn Error>> {
    // The whole screen must match the header the application already uses.
    assert_eq!(header(FULL), [0, 0, 4, 253, 223, 197]);
    let mut signals = SigSet::empty();
    signals.add(Signal::SIGINT);
    signals.add(Signal::SIGTERM);
    signals.thread_block()?;
    thread::spawn(move || {
        let _ = signals.wait();
        // Read between rectangles, so none is cut short.
        STOP.store(true, Ordering::SeqCst);
    });

    let mut port = display::open(display::DEFAULT_BRIGHTNESS)?;
    for _ in 0..2 {
        let started = Instant::now();
        send(&mut port, FULL, background)?;
        println!("tela inteira: {:.2} s", started.elapsed().as_secs_f64());
    }
    for size in [64, 96, 128] {
        let area = centered(size);
        let (started, mut frames, mut slowest) = (Instant::now(), 0, Duration::ZERO);
        while started.elapsed() < Duration::from_secs(7) && !STOP.load(Ordering::SeqCst) {
            let one = Instant::now();
            animate(&mut port, area, frames)?;
            slowest = slowest.max(one.elapsed());
            frames += 1;
        }
        println!(
            "{size} x {size}: {:.1} quadros/s em {frames} quadros, mais lento {} ms",
            frames as f64 / started.elapsed().as_secs_f64(),
            slowest.as_millis()
        );
        send(&mut port, area, background)?;
    }
    // The sprite plus what a live panel would update: four lines of 280 x 20 every second.
    let area = centered(96);
    let (started, mut frames, mut slowest) = (Instant::now(), 0, Duration::ZERO);
    let (mut panel, mut updates) = (Instant::now(), 0);
    let mut last = Instant::now();
    while started.elapsed() < Duration::from_secs(10) && !STOP.load(Ordering::SeqCst) {
        animate(&mut port, area, frames)?;
        frames += 1;
        slowest = slowest.max(last.elapsed());
        last = Instant::now();
        if panel.elapsed() >= Duration::from_secs(1) {
            panel = Instant::now();
            updates += 1;
            for line in [40, 120, 340, 420] {
                let bar = Rect {
                    x: 20,
                    y: line,
                    w: 280,
                    h: 20,
                };
                send(&mut port, bar, |x, _| {
                    if x < 20 + 28 * (updates % 11) {
                        0x07e0
                    } else {
                        GRID
                    }
                })?;
            }
        }
    }
    println!(
        "96 x 96 com 4 barras por segundo: {:.1} quadros/s, maior intervalo {} ms",
        frames as f64 / started.elapsed().as_secs_f64(),
        slowest.as_millis()
    );
    Ok(())
}
