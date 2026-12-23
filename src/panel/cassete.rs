use super::percentage;
use crate::metrics::Stats;
use cairo::{Context, FontSlant, FontWeight, Format, ImageSurface};
use std::f64::consts::{PI, TAU};

const WIDTH: i32 = super::HEIGHT;
const HEIGHT: i32 = super::WIDTH;
const SHELL: u32 = 0x26303a;
const CREAM: u32 = 0xf7eedb;
const RED: u32 = 0xe8542f;
const AMBER: u32 = 0xf7a531;
const TEAL: u32 = 0x1b9a94;
const DEEP: u32 = 0x134e5e;
const TAPE: u32 = 0x5b3a24;
const LOW: u32 = 0x5fd6b4;
const HIGH: u32 = 0xff5a3c;

fn ink(ctx: &Context, rgb: u32, alpha: f64) {
    let [_, r, g, b] = rgb.to_be_bytes().map(|value| f64::from(value) / 255.);
    ctx.set_source_rgba(r, g, b, alpha);
}

/// The outline of a box with round corners.
fn round(ctx: &Context, [x, y, w, h]: [f64; 4], radius: f64) {
    ctx.new_path();
    ctx.arc(x + w - radius, y + radius, radius, -PI / 2., 0.);
    ctx.arc(x + w - radius, y + h - radius, radius, 0., PI / 2.);
    ctx.arc(x + radius, y + h - radius, radius, PI / 2., PI);
    ctx.arc(x + radius, y + radius, radius, PI, PI * 1.5);
    ctx.close_path();
}

fn disc(ctx: &Context, x: f64, y: f64, radius: f64, rgb: u32) -> Result<(), cairo::Error> {
    ink(ctx, rgb, 1.);
    ctx.new_path();
    ctx.arc(x, y, radius, 0., TAU);
    ctx.fill()
}

/// The cassette. `memory` goes from 0 to 100 and says how much tape is on the right reel.
fn cassette(ctx: &Context, memory: f64) -> Result<(), cairo::Error> {
    let block = |area, radius, rgb, alpha| {
        ink(ctx, rgb, alpha);
        round(ctx, area, radius);
        ctx.fill()
    };
    let stripe = |x, y, w, h, rgb| {
        ink(ctx, rgb, 1.);
        ctx.rectangle(x, y, w, h);
        ctx.fill()
    };
    stripe(0., 0., 480., 226., RED)?;
    for (index, rgb) in [AMBER, 0xf3e2b8, TEAL, DEEP].into_iter().enumerate() {
        stripe(0., 150. + index as f64 * 16., 480., 8., rgb)?;
    }
    block([35., 15., 412., 204.], 14., 0x000000, 0.33)?;
    block([32., 10., 412., 204.], 14., SHELL, 1.)?;
    block([50., 22., 376., 150.], 8., CREAM, 1.)?;
    stripe(94., 57., 318., 2., 0xb9ad94)?;
    for (index, rgb) in [TEAL, AMBER, RED].into_iter().enumerate() {
        stripe(50., 70. + index as f64 * 10., 376., 10., rgb)?;
    }
    block([118., 84., 240., 76.], 38., SHELL, 1.)?;
    let window = [176., 96., 124., 52.];
    block(window, 6., 0x11171d, 1.)?;
    ctx.save()?;
    round(ctx, window, 6.);
    ctx.clip();
    disc(ctx, 156., 122., 24. + (100. - memory) * 0.42, TAPE)?;
    disc(ctx, 320., 122., 24. + memory * 0.42, TAPE)?;
    ctx.restore()?;
    for (x, turn) in [(156., 0.3), (320., 0.9)] {
        disc(ctx, x, 122., 21., CREAM)?;
        disc(ctx, x, 122., 13., SHELL)?;
        ink(ctx, CREAM, 1.);
        ctx.set_line_width(4.);
        for tooth in 0..6 {
            let (sin, cos) = (turn + f64::from(tooth) * TAU / 6.).sin_cos();
            ctx.move_to(x + cos * 8., 122. + sin * 8.);
            ctx.line_to(x + cos * 14., 122. + sin * 14.);
        }
        ctx.stroke()?;
    }
    ink(ctx, 0x1b232b, 1.);
    for (x, y) in [(112., 214.), (124., 182.), (352., 182.), (364., 214.)] {
        ctx.line_to(x, y);
    }
    ctx.fill()?;
    for x in [150., 196., 280., 326.] {
        disc(ctx, x, 199., 6., RED)?;
    }
    for (x, y) in [(44., 22.), (432., 22.), (44., 202.), (432., 202.)] {
        disc(ctx, x, y, 4., 0x8b97a3)?;
    }
    stripe(0., 226., 480., 94., DEEP)
}

/// Segments like the ones on a tape deck. All of them stay in sight, lit or not.
fn meter(ctx: &Context, x: f64, value: u64) -> Result<(), cairo::Error> {
    const SEGMENTS: u64 = 14;
    for segment in 0..SEGMENTS {
        let color = match segment {
            _ if segment * 100 >= value * SEGMENTS => 0x0d3743,
            0..9 => LOW,
            9..12 => AMBER,
            _ => HIGH,
        };
        ink(ctx, color, 1.);
        ctx.rectangle(x + segment as f64 * 10., 264., 8., 18.);
        ctx.fill()?;
    }
    Ok(())
}

pub(super) fn draw(stats: &Stats) -> Result<ImageSurface, cairo::Error> {
    let surface = ImageSurface::create(Format::Rgb24, WIDTH, HEIGHT)?;
    let ctx = Context::new(&surface)?;
    cassette(&ctx, stats.ram.min(100) as f64)?;
    ctx.select_font_face("Cantarell", FontSlant::Normal, FontWeight::Bold);
    let text = |x: f64, y: f64, size: f64, rgb, s: &str, right: bool| {
        ink(&ctx, rgb, 1.);
        ctx.set_font_size(size);
        let offset = if right {
            ctx.text_extents(s)?.x_advance()
        } else {
            0.
        };
        ctx.move_to(x - offset, y);
        ctx.show_text(s)
    };
    text(64., 54., 28., RED, "A", false)?;
    text(98., 51., 21., SHELL, "Hoje no PC", false)?;
    // The tape has no room for seconds, and they would only send more pixels.
    let clock = stats.clock.get(..5).unwrap_or(&stats.clock);
    text(412., 51., 26., SHELL, clock, true)?;
    for (index, (name, value, detail)) in [
        ("CPU", stats.cpu, &stats.cpu_temp),
        ("GPU", stats.gpu, &stats.gpu_temp),
        ("RAM", Some(stats.ram), &stats.memory),
    ]
    .into_iter()
    .enumerate()
    {
        let x = 14. + index as f64 * 156.;
        text(x, 252., 18., CREAM, name, false)?;
        text(x + 140., 254., 26., 0xffffff, &percentage(value), true)?;
        meter(&ctx, x, value.unwrap_or(0))?;
        text(x, 306., 16., CREAM, detail, false)?;
    }
    Ok(surface)
}

#[cfg(test)]
mod tests {
    use super::super::probe::{count, pixels, stats};
    use super::*;
    use crate::palette::Theme;

    fn image(stats: &Stats) -> Vec<u32> {
        pixels(stats, Theme::Cassete)
    }

    /// The segments of CPU, GPU and RAM.
    const METERS: [[usize; 4]; 3] = [[14, 264, 140, 18], [170, 264, 140, 18], [326, 264, 140, 18]];

    #[test]
    fn each_meter_follows_its_own_value_and_warns_at_the_end() {
        let lit = |cpu, gpu, ram| {
            let image = image(&stats("15:42:10", Some(cpu), Some(gpu), ram));
            METERS.map(|meter| [LOW, AMBER, HIGH].map(|color| count(&image, 480, meter, color)))
        };
        let none = [0, 0, 0];
        assert_eq!(lit(0, 0, 0), [none; 3]);
        for place in 0..3 {
            let mut values = [0; 3];
            let mut last = 0;
            for value in [1, 40, 60, 80, 100] {
                values[place] = value;
                let meters = lit(values[0], values[1], values[2]);
                let [low, middle, high] = meters[place];
                assert!(low + middle + high > last, "{place} {value}");
                last = low + middle + high;
                assert_eq!(middle > 0, value > 64, "{place} {value}");
                assert_eq!(high > 0, value > 85, "{place} {value}");
                for other in (0..3).filter(|other| *other != place) {
                    assert_eq!(meters[other], none, "{place} {value}");
                }
            }
        }
    }

    #[test]
    fn tape_moves_to_the_right_reel_as_memory_fills() {
        let mut last: Option<[usize; 2]> = None;
        for ram in [0, 31, 58, 100] {
            let image = image(&stats("15:42:10", Some(0), Some(0), ram));
            let [left, right] =
                [[178, 98, 60, 48], [238, 98, 60, 48]].map(|half| count(&image, 480, half, TAPE));
            if let Some(last) = last {
                assert!(left < last[0] && right > last[1], "{ram}: {left} {right}");
            }
            last = Some([left, right]);
        }
    }

    #[test]
    fn missing_sensors_leave_the_meter_dark_and_no_temperature() {
        let mut missing = stats("15:42:10", None, None, 50);
        missing.cpu_temp.clear();
        missing.gpu_temp.clear();
        let image = image(&missing);
        for meter in &METERS[..2] {
            assert_eq!(count(&image, 480, *meter, LOW), 0);
        }
        // The line under the meters: empty for CPU and GPU, but not for RAM.
        let line = |x| count(&image, 480, [x, 290, 140, 24], DEEP);
        assert_eq!([line(14), line(170)], [140 * 24; 2]);
        assert!(line(326) < 140 * 24);
    }

    #[test]
    fn seconds_do_not_change_the_drawing_and_the_widest_texts_fit() {
        let at = |clock| image(&stats(clock, Some(100), Some(100), 100));
        assert!(at("23:58:00") == at("23:58:59"));
        assert!(at("23:58:00") != at("23:59:00"));
        // Between two meters there is only background.
        for x in [155, 311] {
            assert_eq!(count(&at("23:58:00"), 480, [x, 228, 14, 90], DEEP), 14 * 90);
        }
    }
}
