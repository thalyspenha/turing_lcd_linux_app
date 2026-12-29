use crate::metrics::Stats;
use crate::palette::{Palette, Theme};
use crate::podman::Podman;
use crate::usage::Usage;
use crate::weather::Weather;
mod ampulhetas;
mod batman;
mod boletim;
mod canvas;
mod cassete;
mod containers;
mod cupom;
mod estacao;
mod focas;
mod linha;
mod planta;
mod quadro;
use cairo::{Context, FontSlant, FontWeight, Format, ImageSurface};
use std::sync::{Mutex, PoisonError};

pub const WIDTH: i32 = 320;
pub const HEIGHT: i32 = 480;

pub(crate) fn percentage(value: Option<u64>) -> String {
    value.map_or_else(|| "--".into(), |v| format!("{v}%"))
}

/// Cairo prepares letters in a place shared by all threads. Two panels drawn at the same time
/// can come out with slightly different letters, so they take turns.
static DRAWING: Mutex<()> = Mutex::new(());

/// Draws a theme. Only the ones about Claude and Codex look at `usage`, only the ones about the
/// weather look at `weather`, and only the ones about containers look at `podman`.
pub fn draw_theme(
    stats: &Stats,
    usage: &Usage,
    weather: &Weather,
    podman: &Podman,
    now: i64,
    theme: Theme,
) -> Result<ImageSurface, cairo::Error> {
    let palette = theme.palette();
    let _turn = DRAWING.lock().unwrap_or_else(PoisonError::into_inner);
    match theme {
        Theme::Batman => batman::draw(stats, &palette),
        Theme::Ampulhetas => ampulhetas::draw(&stats.clock, usage, now),
        Theme::Cassete => cassete::draw(stats),
        Theme::Planta => planta::draw(stats, now),
        Theme::Estacao => estacao::draw(&stats.clock, weather, now),
        Theme::Linha => linha::draw(&stats.clock, weather, now),
        Theme::Boletim => boletim::draw(&stats.clock, weather, now),
        Theme::Focas => focas::draw(&stats.clock, podman),
        Theme::Quadro => quadro::draw(stats, podman),
        Theme::Cupom => cupom::draw(&stats.clock, usage, now),
        _ => metrics(stats, &palette),
    }
}

pub fn draw(stats: &Stats, palette: &Palette) -> Result<ImageSurface, cairo::Error> {
    let _turn = DRAWING.lock().unwrap_or_else(PoisonError::into_inner);
    metrics(stats, palette)
}

fn metrics(stats: &Stats, palette: &Palette) -> Result<ImageSurface, cairo::Error> {
    let surface = ImageSurface::create(Format::Rgb24, WIDTH, HEIGHT)?;
    let ctx = Context::new(&surface)?;
    let Palette {
        background: bg,
        foreground: fg,
        accent,
        gpu,
        ram,
    } = *palette;
    let color = |c: u32, a| {
        ctx.set_source_rgba(
            (c >> 16) as f64 / 255.,
            ((c >> 8) & 255) as f64 / 255.,
            (c & 255) as f64 / 255.,
            a,
        )
    };
    let label = |x: f64, y: f64, size: f64, c: u32, s: &str, right: bool| {
        color(c, 1.);
        ctx.set_font_size(size);
        ctx.move_to(
            if right {
                x - ctx.text_extents(s)?.x_advance()
            } else {
                x
            },
            y,
        );
        ctx.show_text(s)
    };
    ctx.select_font_face("monospace", FontSlant::Normal, FontWeight::Bold);
    color(bg, 1.);
    ctx.paint()?;
    label(20., 33., 16., accent, ">_ LINUX", false)?;
    label(300., 33., 15., fg, &stats.uptime, true)?;
    label(18., 103., 58., fg, &stats.clock, false)?;
    for (i, (name, value, detail, c)) in [
        ("CPU", stats.cpu, &stats.cpu_temp, accent),
        ("GPU", stats.gpu, &stats.gpu_temp, gpu),
        ("RAM", Some(stats.ram), &stats.memory, ram),
    ]
    .iter()
    .enumerate()
    {
        let y = 182. + i as f64 * 114.;
        label(20., y, 25., *c, name, false)?;
        label(80., y, 17., fg, detail, false)?;
        let percent = percentage(*value);
        label(300., y, 36., fg, &percent, true)?;
        for j in 0..40 {
            let active = j * 100 < value.unwrap_or_default() * 40;
            color(if active { *c } else { fg }, if active { 1. } else { 0.16 });
            ctx.rectangle(20. + j as f64 * 7., y + 18., 5., 21.);
            ctx.fill()?;
        }
    }
    Ok(surface)
}

#[test]
fn panel_without_amd_sensors() -> Result<(), Box<dyn std::error::Error>> {
    let stats = Stats {
        clock: "12:34:56".into(),
        uptime: "UP 02h 30m".into(),
        cpu: Some(100),
        gpu: None,
        ram: 75,
        memory: "12.0 GiB".into(),
        cpu_temp: String::new(),
        gpu_temp: String::new(),
        memory_total: 0,
    };
    assert_eq!(percentage(stats.gpu), "--");
    assert_eq!(percentage(Some(0)), "0%");
    let mut frame = draw(&stats, &Palette::default())?;
    let stride = frame.stride() as usize;
    let pixels = frame.data()?;
    let background = &pixels[..4];
    // Inspect the label areas without depending on a specific font or glyph shape.
    let has_text = |left: usize, right: usize, baseline: usize| {
        (baseline - 32..baseline).any(|y| {
            let row = &pixels[y * stride..];
            row[left * 4..right * 4]
                .as_chunks::<4>()
                .0
                .iter()
                .any(|pixel| pixel != background)
        })
    };
    for y in [182, 296] {
        assert!(!has_text(80, 180, y), "unexpected temperature at {y}");
    }
    for y in [182, 296, 410] {
        assert!(has_text(200, 300, y), "missing value at {y}");
    }
    assert!(has_text(80, 180, 410), "missing memory usage");
    Ok(())
}

#[test]
fn panels_drawn_at_the_same_time_come_out_equal() {
    let draw = || {
        let stats = Stats {
            clock: "12:34:56".into(),
            uptime: "UP 02h 30m".into(),
            cpu: Some(50),
            gpu: None,
            ram: 75,
            memory: "12.0 GiB".into(),
            cpu_temp: String::new(),
            gpu_temp: String::new(),
            memory_total: 0,
        };
        Theme::ALL.map(|theme| {
            let mut frame = draw_theme(
                &stats,
                &Usage::default(),
                &Weather::default(),
                &Podman::default(),
                0,
                theme,
            )
            .unwrap();
            frame.data().unwrap().to_vec()
        })
    };
    let expected = draw();
    std::thread::scope(|scope| {
        for _ in 0..8 {
            scope.spawn(|| (0..5).for_each(|_| assert!(draw() == expected)));
        }
    });
}

/// What the tests of the drawings share.
#[cfg(test)]
mod probe {
    use super::*;

    pub fn stats(clock: &str, cpu: Option<u64>, gpu: Option<u64>, ram: u64) -> Stats {
        Stats {
            clock: clock.into(),
            uptime: "UP 02h 30m".into(),
            cpu,
            gpu,
            ram,
            memory: "12.0 GiB".into(),
            cpu_temp: "58°C".into(),
            gpu_temp: "55°C".into(),
            memory_total: 0,
        }
    }

    pub fn pixels(stats: &Stats, theme: Theme) -> Vec<u32> {
        let mut frame = draw_theme(
            stats,
            &Usage::default(),
            &Weather::default(),
            &Podman::default(),
            0,
            theme,
        )
        .unwrap();
        let data = frame.data().unwrap();
        let words = data.as_chunks::<4>().0.iter();
        words.map(|p| u32::from_ne_bytes(*p) & 0xffffff).collect()
    }

    /// Pixels of a color inside a box given as x, y, width and height.
    pub fn count(pixels: &[u32], row: usize, [x, y, w, h]: [usize; 4], color: u32) -> usize {
        (y..y + h)
            .flat_map(|y| &pixels[y * row + x..][..w])
            .filter(|p| **p == color)
            .count()
    }
}
