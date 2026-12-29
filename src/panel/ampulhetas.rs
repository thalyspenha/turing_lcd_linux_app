use super::{HEIGHT, WIDTH};
use crate::usage::{self, Account, Usage};
use cairo::{Context, FontSlant, FontWeight, Format, ImageSurface, LinearGradient};
use std::f64::consts::{PI, TAU};

const CLAUDE: u32 = 0xff9a4d;
const CODEX: u32 = 0x3fd0c9;
const ALERT: u32 = 0xff4d5e;
const MOONLIGHT: u32 = 0xffeec2;
const WHITE: u32 = 0xffffff;

/// The glass: top and bottom edges, the neck between them and half of its width.
const TOP: f64 = 112.;
const BOTTOM: f64 = 332.;
const NECK: f64 = 222.;
const HALF: f64 = 56.;

fn ink(ctx: &Context, rgb: u32, alpha: f64) {
    let [_, r, g, b] = rgb.to_be_bytes();
    let part = |value: u8| f64::from(value) / 255.;
    ctx.set_source_rgba(part(r), part(g), part(b), alpha);
}

/// Dusk over the dunes. It never changes, so the LCD gets it only once.
fn desert(ctx: &Context) -> Result<(), cairo::Error> {
    let (width, height) = (f64::from(WIDTH), f64::from(HEIGHT));
    let sky = LinearGradient::new(0., 0., 0., height);
    for (at, rgb) in [
        (0., 0x2a1a4a_u32),
        (0.5, 0x7c3560),
        (0.8, 0xe0805a),
        (1., 0xe0805a),
    ] {
        let [_, r, g, b] = rgb.to_be_bytes().map(|value| f64::from(value) / 255.);
        sky.add_color_stop_rgb(at, r, g, b);
    }
    ctx.set_source(&sky)?;
    ctx.paint()?;
    for i in 0..40 {
        ink(ctx, WHITE, 0.3 + f64::from(i % 5) * 0.14);
        let size = if i % 4 == 0 { 2.5 } else { 1.5 };
        ctx.rectangle(f64::from(i * 97 % 320), f64::from(i * 53 % 210), size, size);
        ctx.fill()?;
    }
    for (y, rise, length, rgb) in [
        (338., 16., 52., 0xa34a50),
        (372., 12., -40., 0x6b2c4a),
        (400., 6., 70., 0x2f1636),
    ] {
        ink(ctx, rgb, 1.);
        ctx.move_to(0., height);
        for x in (0..=WIDTH).step_by(4).map(f64::from) {
            ctx.line_to(x, y + (x / length).sin() * rise);
        }
        ctx.line_to(width, height);
        ctx.fill()?;
    }
    Ok(())
}

fn glass(ctx: &Context, x: f64) {
    ctx.new_path();
    ctx.move_to(x - HALF, TOP);
    ctx.curve_to(x - HALF, NECK - 40., x - 6., NECK - 22., x - 4., NECK);
    ctx.curve_to(x - 6., NECK + 22., x - HALF, NECK + 40., x - HALF, BOTTOM);
    ctx.line_to(x + HALF, BOTTOM);
    ctx.curve_to(x + HALF, NECK + 40., x + 6., NECK + 22., x + 4., NECK);
    ctx.curve_to(x + 6., NECK - 22., x + HALF, NECK - 40., x + HALF, TOP);
    ctx.close_path();
}

/// Sand for the share of the limit still left, from 0 to 1.
fn sand(ctx: &Context, x: f64, left: f64) -> Result<(), cairo::Error> {
    let side = HALF + 4.;
    // The glass narrows towards the neck, so the height falls slower than the sand.
    if left > 0. {
        let top = NECK - left.powf(0.75) * 100.;
        ctx.move_to(x - side, top - 3.);
        ctx.curve_to(x - 20., top + 6., x + 20., top + 6., x + side, top - 3.);
        ctx.line_to(x + side, NECK);
        ctx.line_to(x - side, NECK);
        ctx.fill()?;
    }
    if left < 1. {
        let peak = BOTTOM - (1. - left).powf(0.75) * 84.;
        let foot = (peak + 26.).min(BOTTOM);
        ctx.move_to(x - side, foot);
        ctx.curve_to(x - 30., peak + 11., x - 9., peak + 3., x, peak);
        ctx.curve_to(x + 9., peak + 3., x + 30., peak + 11., x + side, foot);
        ctx.line_to(x + side, BOTTOM);
        ctx.line_to(x - side, BOTTOM);
        ctx.fill()?;
        if left > 0. {
            ctx.rectangle(x - 1.5, NECK - 4., 3., BOTTOM - NECK);
            ctx.fill()?;
        }
    }
    Ok(())
}

fn hourglass(ctx: &Context, x: f64, left: Option<u64>, rgb: u32) -> Result<(), cairo::Error> {
    glass(ctx, x);
    ink(ctx, WHITE, 0.15);
    ctx.fill()?;
    if let Some(left) = left {
        ctx.save()?;
        glass(ctx, x);
        ctx.clip();
        ink(ctx, if left <= 10 { ALERT } else { rgb }, 1.);
        sand(ctx, x, left as f64 / 100.)?;
        ctx.restore()?;
    }
    glass(ctx, x);
    ink(ctx, WHITE, 1.);
    ctx.set_line_width(2.5);
    ctx.stroke()?;
    // Light on the glass.
    ink(ctx, WHITE, 0.6);
    ctx.set_line_width(4.);
    ctx.set_line_cap(cairo::LineCap::Round);
    ctx.move_to(x - HALF + 10., TOP + 12.);
    ctx.curve_to(x - 45., TOP + 31., x - 42., TOP + 45., x - 34., TOP + 56.);
    ctx.stroke()?;
    for y in [TOP - 10., BOTTOM] {
        ink(ctx, 0xf2d7a6, 1.);
        ctx.new_path();
        ctx.arc(x - 60., y + 5., 5., PI / 2., PI * 1.5);
        ctx.arc(x + 60., y + 5., 5., PI * 1.5, PI / 2.);
        ctx.fill()?;
        ink(ctx, 0xb9854d, 1.);
        ctx.rectangle(x - 60., y + 6., 120., 3.);
        ctx.fill()?;
    }
    Ok(())
}

/// A moon lit from below up to the share of the week still left.
fn moon(ctx: &Context, x: f64, y: f64, left: Option<u64>) -> Result<(), cairo::Error> {
    const RADIUS: f64 = 17.;
    ctx.save()?;
    ctx.new_path();
    ctx.arc(x, y, RADIUS, 0., TAU);
    ink(ctx, 0x5b3a68, 1.);
    ctx.fill_preserve()?;
    ctx.clip();
    if let Some(left) = left {
        // A thinner slice than this would not be seen on the LCD.
        let least = if left > 0 { 5. } else { 0. };
        let height = (2. * RADIUS * left as f64 / 100.).max(least);
        ink(ctx, if left <= 10 { ALERT } else { MOONLIGHT }, 1.);
        ctx.rectangle(x - RADIUS, y + RADIUS - height, 2. * RADIUS, height);
        ctx.fill()?;
    }
    ctx.restore()
}

pub(super) fn draw(clock: &str, usage: &Usage, now: i64) -> Result<ImageSurface, cairo::Error> {
    let surface = ImageSurface::create(Format::Rgb24, WIDTH, HEIGHT)?;
    let ctx = Context::new(&surface)?;
    desert(&ctx)?;
    ctx.select_font_face("Cantarell", FontSlant::Normal, FontWeight::Bold);
    // `place` is how much of the text stays to the left of x: 0, half or all of it.
    let text = |x: f64, y: f64, size: f64, rgb, s: &str, place: f64| {
        ink(&ctx, rgb, 1.);
        ctx.set_font_size(size);
        ctx.move_to(x - ctx.text_extents(s)?.x_advance() * place, y);
        ctx.show_text(s)
    };
    // Seconds would only distract here, and would send pixels for nothing.
    text(16., 48., 42., WHITE, clock.get(..5).unwrap_or(clock), 0.)?;
    text(304., 46., 20., WHITE, &usage::date(now), 1.)?;
    let sides: [(&str, &Account, f64, u32, u32); 2] = [
        ("Claude", &usage.claude, 80., CLAUDE, 0xffc58a),
        ("Codex", &usage.codex, 240., CODEX, 0xa0f0ea),
    ];
    for (name, account, x, rgb, light) in sides {
        let left = |limit: &usage::Limit| 100 - limit.used_at(now);
        let hours = account.five_hours.as_ref().map(left);
        let week = account.week.as_ref().map(left);
        text(x, 86., 23., WHITE, name, 0.5)?;
        hourglass(&ctx, x, hours, rgb)?;
        text(x, 378., 38., WHITE, &super::percentage(hours), 0.5)?;
        let returns = account.five_hours.as_ref().and_then(|l| l.returns_at(now));
        if let Some(at) = returns {
            let line = format!("volta {}", usage::time(at));
            text(x, 399., 16., WHITE, &line, 0.5)?;
        }
        moon(&ctx, x - 46., 436., week)?;
        let line = format!("{} semana", super::percentage(week));
        let ending = week.is_some_and(|left| left <= 10);
        let color = if ending { ALERT } else { WHITE };
        text(x - 24., 433., 14., color, &line, 0.)?;
        let line = match account.read_at {
            Some(at) if account.is_stale(now) => format!("lido {}", usage::time(at)),
            _ => format!("{} hoje", usage::short_tokens(account.today)),
        };
        text(x - 24., 453., 14., light, &line, 0.)?;
    }
    Ok(surface)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::usage::Limit;
    use crate::{metrics::Stats, palette::Theme, panel};

    const NOW: i64 = 1_797_940_800;

    fn account(five_hours: u64, week: u64) -> Account {
        let limit = |used, hours: i64| {
            Some(Limit {
                used,
                resets_at: NOW + hours * 3600,
            })
        };
        Account {
            five_hours: limit(five_hours, 2),
            week: limit(week, 60),
            read_at: Some(NOW),
            today: 2_220_187,
        }
    }

    /// Goes through the panel, so that tests running together take turns.
    fn frame(clock: &str, usage: &Usage, now: i64) -> ImageSurface {
        let stats = Stats {
            clock: clock.into(),
            uptime: String::new(),
            cpu: None,
            gpu: None,
            ram: 0,
            memory: String::new(),
            cpu_temp: String::new(),
            gpu_temp: String::new(),
            memory_total: 0,
        };
        panel::draw_theme(
            &stats,
            usage,
            &Default::default(),
            &Default::default(),
            now,
            Theme::Ampulhetas,
        )
        .unwrap()
    }

    fn pixels(clock: &str, claude: Account, codex: Account, now: i64) -> Vec<u32> {
        let mut surface = frame(clock, &Usage { claude, codex }, now);
        let data = surface.data().unwrap();
        let words = data.as_chunks::<4>().0.iter();
        words.map(|p| u32::from_ne_bytes(*p) & 0xffffff).collect()
    }

    /// Pixels of a color inside a box given as x, y, width and height.
    fn count(pixels: &[u32], [x, y, w, h]: [usize; 4], color: u32) -> usize {
        (y..y + h)
            .flat_map(|y| &pixels[y * 320 + x..][..w])
            .filter(|p| **p == color)
            .count()
    }

    const TOP: [usize; 4] = [24, 124, 112, 90];
    const BOTTOM: [usize; 4] = [24, 240, 112, 90];
    const MOON: [usize; 4] = [17, 419, 34, 34];

    #[test]
    fn sand_and_moon_shrink_as_the_limits_are_used() {
        let mut last = [usize::MAX, 0, usize::MAX];
        for used in [0, 18, 68, 89] {
            let image = pixels("15:42:10", account(used, used), account(0, 0), NOW);
            let now = [
                count(&image, TOP, CLAUDE),
                count(&image, BOTTOM, CLAUDE),
                count(&image, MOON, MOONLIGHT),
            ];
            assert!(now[0] < last[0] && now[2] < last[2], "{used}: {now:?}");
            assert!(now[1] >= last[1], "{used}: {now:?}");
            assert_eq!(count(&image, TOP, ALERT), 0);
            last = now;
        }
        assert!(last[0] > 0, "ainda resta areia com 11%");
    }

    #[test]
    fn last_tenth_turns_red_only_where_it_happens() {
        let image = pixels("15:42:10", account(90, 95), account(10, 10), NOW);
        assert!(count(&image, BOTTOM, ALERT) > 1000);
        assert_eq!(count(&image, BOTTOM, CLAUDE), 0);
        assert!(count(&image, MOON, ALERT) > 0);
        assert!(
            count(&image, [56, 420, 80, 15], ALERT) > 0,
            "texto da semana"
        );
        assert_eq!(count(&image, [160, 100, 160, 380], ALERT), 0);
        assert!(count(&image, [184, 240, 112, 90], CODEX) > 0);
    }

    #[test]
    fn unknown_limits_leave_the_glass_and_the_moon_empty() {
        let image = pixels("15:42:10", Account::default(), account(50, 50), NOW);
        for color in [CLAUDE, ALERT] {
            assert_eq!(count(&image, TOP, color) + count(&image, BOTTOM, color), 0);
        }
        assert_eq!(count(&image, MOON, MOONLIGHT), 0);
        // Not the same as a full glass or an empty one: the percentage is missing too.
        assert_ne!(
            image,
            pixels("15:42:10", account(0, 0), account(50, 50), NOW)
        );
    }

    #[test]
    fn renewed_limit_fills_the_glass_and_old_reading_shows_its_time() {
        let full = pixels("15:42:10", account(0, 0), account(0, 0), NOW);
        let renewed = pixels("15:42:10", account(94, 0), account(0, 0), NOW + 2 * 3600);
        assert_eq!(count(&renewed, TOP, CLAUDE), count(&full, TOP, CLAUDE));
        assert_eq!(count(&renewed, BOTTOM, ALERT), 0);
        let last_line = |image: &[u32]| image[440 * 320..460 * 320].to_vec();
        let later = pixels("15:42:10", account(20, 0), account(0, 0), NOW + 3601);
        let fresh = pixels("15:42:10", account(20, 0), account(0, 0), NOW + 3600);
        assert_ne!(last_line(&later), last_line(&fresh));
    }

    #[test]
    fn seconds_do_not_change_the_drawing() {
        let at = |clock| pixels(clock, account(50, 50), account(50, 50), NOW);
        assert_eq!(at("15:42:10"), at("15:42:59"));
        assert_ne!(at("15:42:10"), at("15:43:00"));
    }

    #[test]
    fn long_texts_stay_inside_their_half() {
        // The widest texts: three-digit percentages and tokens in thousands.
        let wide = Account {
            today: 888_888,
            ..account(0, 0)
        };
        let empty = |image: &[u32], x: usize| {
            let text = |p: &&u32| **p == 0xffffff || **p == 0xffc58a;
            let column = |y: usize| &image[y * 320 + x..][..3];
            (342..460).flat_map(column).filter(text).count() == 0
        };
        let image = pixels("23:59:59", wide.clone(), wide, NOW);
        assert!(empty(&image, 159), "textos do Claude invadem o Codex");
        assert!(empty(&image, 317), "textos do Codex saem da tela");
    }
}
