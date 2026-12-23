use super::percentage;
use crate::{metrics::Stats, usage};
use cairo::{Context, FontSlant, FontWeight, Format, ImageSurface};
use std::f64::consts::{PI, TAU};

const WIDTH: i32 = super::HEIGHT;
const HEIGHT: i32 = super::WIDTH;
const PAPER: u32 = 0x1b57b8;
const WHITE: u32 = 0xffffff;
const NOTE: u32 = 0xffd34d;
const ALERT: u32 = 0xff8a75;

type Point = (f64, f64);

fn ink(ctx: &Context, rgb: u32, alpha: f64) {
    let [_, r, g, b] = rgb.to_be_bytes().map(|value| f64::from(value) / 255.);
    ctx.set_source_rgba(r, g, b, alpha);
}

fn lines(ctx: &Context, points: &[Point], rgb: u32, width: f64) -> Result<(), cairo::Error> {
    ink(ctx, rgb, 1.);
    ctx.set_line_width(width);
    ctx.new_path();
    for (x, y) in points {
        ctx.line_to(*x, *y);
    }
    ctx.stroke()
}

fn outline(ctx: &Context, [x, y, w, h]: [f64; 4], width: f64) -> Result<(), cairo::Error> {
    ink(ctx, WHITE, 1.);
    ctx.set_line_width(width);
    ctx.rectangle(x, y, w, h);
    ctx.stroke()
}

fn disc(ctx: &Context, x: f64, y: f64, radius: f64, rgb: u32) -> Result<(), cairo::Error> {
    ink(ctx, rgb, 1.);
    ctx.new_path();
    ctx.arc(x, y, radius, 0., TAU);
    ctx.fill()
}

/// Slanted lines from the bottom of a part up to `share` of it, from 0 to 1.
fn hatch(ctx: &Context, [x, y, w, h]: [f64; 4], share: f64, rgb: u32) -> Result<(), cairo::Error> {
    if share <= 0. {
        return Ok(());
    }
    let top = y + h * (1. - share.min(1.));
    ctx.save()?;
    ctx.rectangle(x, top, w, y + h - top);
    ctx.clip();
    ink(ctx, rgb, 0.85);
    ctx.set_line_width(2.);
    // They start from the bottom, so filling more never moves the lines already there.
    let mut start = x - h;
    while start < x + w {
        ctx.move_to(start, y + h);
        ctx.line_to(start + h, y);
        start += 6.;
    }
    ctx.stroke()?;
    ctx.restore()
}

/// The board without any reading. It never changes, so the LCD gets it only once.
fn board(ctx: &Context) -> Result<(), cairo::Error> {
    ink(ctx, PAPER, 1.);
    ctx.paint()?;
    for (count, length, vertical) in [(48, HEIGHT, true), (32, WIDTH, false)] {
        for step in 0..=count {
            ink(ctx, WHITE, if step % 5 == 0 { 0.15 } else { 0.07 });
            let (at, length) = (f64::from(step) * 10., f64::from(length));
            if vertical {
                ctx.rectangle(at, 0., 1., length);
            } else {
                ctx.rectangle(0., at, length, 1.);
            }
            ctx.fill()?;
        }
    }
    outline(ctx, [8., 8., 464., 304.], 2.)?;
    lines(ctx, &[(318., 8.), (318., 312.)], WHITE, 2.)?;
    lines(ctx, &[(318., 82.), (472., 82.)], WHITE, 2.)?;
    outline(ctx, [24., 24., 284., 272.], 2.5)?;
    ctx.set_line_width(1.5);
    for (x, y) in [(36., 36.), (296., 36.), (36., 284.), (296., 284.)] {
        ctx.new_path();
        ctx.arc(x, y, 5., 0., TAU);
        ctx.stroke()?;
    }
    // The processor and its pins.
    outline(ctx, [62., 60., 88., 88.], 2.5)?;
    for pin in 0..9 {
        let at = 66. + f64::from(pin) * 10.;
        for (from, to) in [(52., 60.), (148., 156.)] {
            lines(ctx, &[(at, from), (at, to)], WHITE, 2.)?;
        }
        for (from, to) in [(54., 62.), (150., 158.)] {
            lines(ctx, &[(from, at), (to, at)], WHITE, 2.)?;
        }
    }
    for stick in 0..4 {
        let x = 184. + f64::from(stick) * 26.;
        outline(ctx, [x, 48., 16., 116.], 2.)?;
    }
    // The graphics card: its contacts, two fans and the chip.
    outline(ctx, [44., 194., 236., 70.], 2.5)?;
    ctx.rectangle(60., 265., 150., 6.);
    ctx.fill()?;
    for x in [92., 166.] {
        ctx.set_line_width(2.);
        ctx.new_path();
        ctx.arc(x, 229., 27., 0., TAU);
        ctx.stroke()?;
        for blade in 0..7 {
            let turn = f64::from(blade) * TAU / 7.;
            let (sin, cos) = turn.sin_cos();
            ctx.new_path();
            ctx.arc(x + cos * 13., 229. + sin * 13., 13., turn, turn + PI * 0.8);
            ctx.stroke()?;
        }
        disc(ctx, x, 229., 6., WHITE)?;
    }
    outline(ctx, [210., 204., 60., 50.], 2.)
}

pub(super) fn draw(stats: &Stats, now: i64) -> Result<ImageSurface, cairo::Error> {
    let surface = ImageSurface::create(Format::Rgb24, WIDTH, HEIGHT)?;
    let ctx = Context::new(&surface)?;
    board(&ctx)?;
    let color = |value: Option<u64>| match value {
        Some(90..) => ALERT,
        _ => WHITE,
    };
    let share = |value: Option<u64>| value.unwrap_or(0) as f64 / 100.;
    let ram = Some(stats.ram);
    hatch(
        &ctx,
        [66., 64., 80., 80.],
        share(stats.cpu),
        color(stats.cpu),
    )?;
    hatch(
        &ctx,
        [213., 207., 54., 44.],
        share(stats.gpu),
        color(stats.gpu),
    )?;
    for stick in 0..4 {
        let stick = f64::from(stick);
        let area = [187. + stick * 26., 52., 10., 108.];
        hatch(&ctx, area, share(ram) * 4. - stick, color(ram))?;
    }

    let text = |x: f64, y: f64, size: f64, rgb, s: &str, right: bool, weight| {
        ink(&ctx, rgb, 1.);
        ctx.select_font_face("Noto Sans Mono", FontSlant::Normal, weight);
        ctx.set_font_size(size);
        let offset = if right {
            ctx.text_extents(s)?.x_advance()
        } else {
            0.
        };
        ctx.move_to(x - offset, y);
        ctx.show_text(s)
    };
    let (bold, normal) = (FontWeight::Bold, FontWeight::Normal);
    let clock = stats.clock.get(..5).unwrap_or(&stats.clock);
    text(462., 62., 42., WHITE, clock, true, bold)?;
    // Each arrow leaves its part and ends under the value.
    let notes: [(_, _, &str, _, &[Point]); 3] = [
        (
            "RAM",
            ram,
            &stats.memory,
            112.,
            &[(262., 120.), (326., 120.)],
        ),
        (
            "CPU",
            stats.cpu,
            &stats.cpu_temp,
            180.,
            &[(142., 140.), (142., 178.), (318., 178.), (326., 188.)],
        ),
        (
            "GPU",
            stats.gpu,
            &stats.gpu_temp,
            248.,
            &[(262., 246.), (318., 246.), (326., 256.)],
        ),
    ];
    for (name, value, detail, y, arrow) in notes {
        lines(&ctx, arrow, NOTE, 1.5)?;
        disc(&ctx, arrow[0].0, arrow[0].1, 4., NOTE)?;
        lines(&ctx, &[(326., y + 8.), (462., y + 8.)], NOTE, 1.5)?;
        text(326., y, 17., NOTE, name, false, bold)?;
        text(
            462.,
            y + 1.,
            25.,
            color(value),
            &percentage(value),
            true,
            bold,
        )?;
        text(326., y + 26., 15., WHITE, detail, false, normal)?;
    }
    text(
        326.,
        303.,
        14.,
        WHITE,
        &usage::full_date(now),
        false,
        normal,
    )?;
    Ok(surface)
}

#[cfg(test)]
mod tests {
    use super::super::probe::{count, pixels, stats};
    use super::*;
    use crate::palette::Theme;

    fn image(stats: &Stats) -> Vec<u32> {
        pixels(stats, Theme::Planta)
    }

    fn at(cpu: u64, gpu: u64, ram: u64) -> Vec<u32> {
        image(&stats("15:42:10", Some(cpu), Some(gpu), ram))
    }

    const CHIPS: [[usize; 4]; 2] = [[66, 64, 80, 80], [213, 207, 54, 44]];

    /// How many pixels of a box differ between two drawings.
    fn changed(a: &[u32], b: &[u32], [x, y, w, h]: [usize; 4]) -> usize {
        (y..y + h)
            .flat_map(|y| y * 480 + x..y * 480 + x + w)
            .filter(|i| a[*i] != b[*i])
            .count()
    }

    #[test]
    fn processor_and_card_fill_with_their_own_use() {
        let empty = at(0, 0, 0);
        for place in 0..2 {
            let mut last = 0;
            for value in [5, 35, 60, 100] {
                let mut values = [0; 2];
                values[place] = value;
                let image = at(values[0], values[1], 0);
                let filled = changed(&image, &empty, CHIPS[place]);
                assert!(filled > last, "{place} {value}");
                last = filled;
                assert_eq!(changed(&image, &empty, CHIPS[1 - place]), 0);
            }
        }
    }

    #[test]
    fn memory_sticks_fill_one_at_a_time() {
        let empty = at(0, 0, 0);
        let sticks = |ram| {
            let image = at(0, 0, ram);
            [0, 1, 2, 3].map(|i| changed(&image, &empty, [187 + i * 26, 52, 10, 108]))
        };
        let full = sticks(100)[0];
        assert!(full > 300);
        assert_eq!(sticks(25), [full, 0, 0, 0]);
        let [first, second, third, fourth] = sticks(60);
        assert_eq!([first, second, fourth], [full, full, 0]);
        assert!(third > 0 && third < full);
        // The arrow touches the last stick, so it can have a few pixels less.
        assert!(sticks(100)[3] > full * 9 / 10);
    }

    #[test]
    fn last_tenth_turns_red_only_where_it_happens() {
        let red =
            |image: &[u32]| [84, 152, 220].map(|y| count(image, 480, [380, y, 84, 32], ALERT) > 0);
        assert_eq!(red(&at(89, 89, 89)), [false; 3]);
        assert_eq!(red(&at(0, 0, 90)), [true, false, false]);
        assert_eq!(red(&at(90, 0, 0)), [false, true, false]);
        assert_eq!(red(&at(0, 90, 0)), [false, false, true]);
    }

    #[test]
    fn missing_sensors_leave_the_chips_empty() {
        let empty = at(0, 0, 50);
        let missing = image(&stats("15:42:10", None, None, 50));
        for chip in CHIPS {
            assert_eq!(changed(&missing, &empty, chip), 0);
        }
        // The value is not zero, it is missing.
        assert!(changed(&missing, &empty, [380, 156, 84, 28]) > 0);
    }

    #[test]
    fn seconds_do_not_change_the_drawing_and_the_widest_texts_fit() {
        let full = |clock| image(&stats(clock, Some(100), Some(100), 100));
        assert!(full("23:58:00") == full("23:58:59"));
        assert!(full("23:58:00") != full("23:59:00"));
        // Nothing written passes the frame on the right.
        let base = at(0, 0, 0);
        assert_eq!(changed(&full("23:58:00"), &base, [464, 12, 16, 296]), 0);
        assert_eq!(changed(&full("23:58:00"), &base, [309, 12, 16, 296]), 0);
    }
}
