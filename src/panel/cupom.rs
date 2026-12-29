use super::{HEIGHT, WIDTH};
use crate::usage::{self, Account, Limit, Usage};
use cairo::{Context, FontSlant, FontWeight, Format, ImageSurface};

const INK: u32 = 0x191919;
const PAPER: u32 = 0xfffdf7;
const ALERT: u32 = 0xd3152f;

/// The left and right margins of what is printed on the paper.
const LEFT: f64 = 26.;
const RIGHT: f64 = 294.;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stamp {
    Balance,
    Attention,
    Ending,
}

impl Stamp {
    fn words(self) -> (&'static str, u32) {
        match self {
            Self::Balance => ("TEM SALDO", 0x0c8a4b),
            Self::Attention => ("ATENÇÃO", 0xc46a00),
            Self::Ending => ("NO FIM", ALERT),
        }
    }
}

/// Follows the most used of the four limits. Without any limit there is nothing to stamp.
fn stamp(usage: &Usage, now: i64) -> Option<Stamp> {
    [&usage.claude, &usage.codex]
        .into_iter()
        .flat_map(|account| [&account.five_hours, &account.week])
        .flatten()
        .map(|limit| limit.used_at(now))
        .max()
        .map(|used| match used {
            0..70 => Stamp::Balance,
            70..90 => Stamp::Attention,
            _ => Stamp::Ending,
        })
}

/// Thousands separated by dots, like `2.220.187`.
fn grouped(tokens: u64) -> String {
    let digits = tokens.to_string();
    let mut text = String::new();
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            text.push('.');
        }
        text.push(digit);
    }
    text
}

fn ink(ctx: &Context, rgb: u32, alpha: f64) {
    let [_, r, g, b] = rgb.to_be_bytes().map(|value| f64::from(value) / 255.);
    ctx.set_source_rgba(r, g, b, alpha);
}

/// The paper, torn at the bottom, over a striped counter.
fn paper(ctx: &Context) -> Result<(), cairo::Error> {
    let (width, height) = (f64::from(WIDTH), f64::from(HEIGHT));
    ink(ctx, 0x2148d8, 1.);
    ctx.paint()?;
    ink(ctx, 0x1c3fc4, 1.);
    for y in (-WIDTH..HEIGHT).step_by(32).map(f64::from) {
        ctx.move_to(0., y);
        ctx.line_to(width, y + width);
        ctx.line_to(width, y + width + 16.);
        ctx.line_to(0., y + 16.);
        ctx.close_path();
    }
    ctx.fill()?;
    // The shadow first, a little lower and wider than the paper.
    for (spread, drop, rgb, alpha) in [(3., 4., 0x000000, 0.3), (0., 0., PAPER, 1.)] {
        const TEETH: i32 = 40;
        let (left, right) = (14. - spread, 306. + spread);
        ink(ctx, rgb, alpha);
        ctx.move_to(left, 0.);
        ctx.line_to(right, 0.);
        for tooth in 0..=TEETH {
            let x = right - (right - left) * f64::from(tooth) / f64::from(TEETH);
            let depth = if tooth % 2 == 0 { 20. } else { 10. };
            ctx.line_to(x, height - depth + drop);
        }
        ctx.close_path();
        ctx.fill()?;
    }
    Ok(())
}

fn dashes(ctx: &Context, y: f64) -> Result<(), cairo::Error> {
    ink(ctx, INK, 1.);
    let mut x = LEFT;
    while x < RIGHT {
        ctx.rectangle(x, y, 5., 2.);
        x += 8.;
    }
    ctx.fill()
}

/// Thick lines for what was used and thin ones for the rest, all on whole pixels.
fn bar(ctx: &Context, y: f64, used: u64) -> Result<(), cairo::Error> {
    const LINES: u64 = 37;
    ink(ctx, if used >= 90 { ALERT } else { INK }, 1.);
    for line in 0..LINES {
        let width = if line * 100 < used * LINES { 2. } else { 1. };
        ctx.rectangle(122. + line as f64 * 3., y, width, 12.);
    }
    ctx.fill()
}

/// Decoration only: the lines say nothing and never change.
fn barcode(ctx: &Context) -> Result<(), cairo::Error> {
    ink(ctx, INK, 1.);
    let (mut x, mut seed) = (26, 7);
    while x < 290 {
        seed = (seed * 31 + 11) % 97;
        let width = 1 + seed % 4;
        ctx.rectangle(f64::from(x), 398., f64::from(width), 48.);
        x += width + 1 + seed % 3;
    }
    ctx.fill()
}

pub(super) fn draw(clock: &str, usage: &Usage, now: i64) -> Result<ImageSurface, cairo::Error> {
    let surface = ImageSurface::create(Format::Rgb24, WIDTH, HEIGHT)?;
    let ctx = Context::new(&surface)?;
    paper(&ctx)?;
    // `place` is how much of the text stays to the left of x: 0, half or all of it.
    let text = |x: f64, y: f64, size: f64, s: &str, place: f64, weight| {
        ink(&ctx, INK, 1.);
        ctx.select_font_face("Noto Sans Mono", FontSlant::Normal, weight);
        ctx.set_font_size(size);
        ctx.move_to(x - ctx.text_extents(s)?.x_advance() * place, y);
        ctx.show_text(s)
    };
    let (bold, normal) = (FontWeight::Bold, FontWeight::Normal);
    text(160., 30., 20., "CUPOM DE TOKENS", 0.5, bold)?;
    text(LEFT, 53., 15., &usage::full_date(now), 0., normal)?;
    // Seconds would send pixels for nothing.
    text(RIGHT, 53., 17., clock.get(..5).unwrap_or(clock), 1., bold)?;
    dashes(&ctx, 63.)?;
    let accounts: [(&str, &Account, f64); 2] =
        [("CLAUDE", &usage.claude, 0.), ("CODEX", &usage.codex, 146.)];
    for (name, account, top) in accounts {
        text(LEFT, top + 90., 21., name, 0., bold)?;
        text(RIGHT, top + 90., 18., &grouped(account.today), 1., bold)?;
        let when: [fn(i64) -> String; 2] = [usage::time, usage::day_time];
        let limits: [(&str, &Option<Limit>); 2] =
            [("5 HORAS", &account.five_hours), ("SEMANA", &account.week)];
        for (row, (label, limit)) in limits.into_iter().enumerate() {
            let y = top + row as f64 * 52.;
            let used = limit.as_ref().map(|limit| limit.used_at(now));
            text(LEFT, y + 115., 16., label, 0., bold)?;
            text(RIGHT, y + 115., 19., &super::percentage(used), 1., bold)?;
            bar(&ctx, y + 103., used.unwrap_or(0))?;
            if let Some(at) = limit.as_ref().and_then(|limit| limit.returns_at(now)) {
                let line = format!("volta {}", when[row](at));
                text(LEFT, y + 134., 14., &line, 0., normal)?;
            }
        }
        if let Some(at) = account.read_at.filter(|_| account.is_stale(now)) {
            let line = format!("lido {}", usage::time(at));
            text(RIGHT, top + 134., 14., &line, 1., normal)?;
        }
        dashes(&ctx, top + 202.)?;
    }
    let total = usage.claude.today + usage.codex.today;
    text(LEFT, 382., 22., "TOTAL", 0., bold)?;
    text(RIGHT, 382., 20., &grouped(total), 1., bold)?;
    barcode(&ctx)?;
    if let Some(stamp) = stamp(usage, now) {
        let (words, rgb) = stamp.words();
        ctx.translate(214., 424.);
        ctx.rotate(-0.12);
        ctx.rectangle(-72., -19., 144., 38.);
        ink(&ctx, PAPER, 0.94);
        ctx.fill_preserve()?;
        ink(&ctx, rgb, 1.);
        ctx.set_line_width(3.);
        ctx.stroke()?;
        ctx.select_font_face("Noto Sans Mono", FontSlant::Normal, bold);
        ctx.set_font_size(22.);
        ctx.move_to(-ctx.text_extents(words)?.x_advance() / 2., 8.);
        ctx.show_text(words)?;
    }
    Ok(surface)
}

#[cfg(test)]
mod tests {
    use super::*;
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

    fn usage(claude: Account, codex: Account) -> Usage {
        Usage { claude, codex }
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
            Theme::Cupom,
        )
        .unwrap()
    }

    fn pixels(clock: &str, usage: &Usage, now: i64) -> Vec<u32> {
        let mut surface = frame(clock, usage, now);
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

    /// Claude's 5 hours, Claude's week, Codex's 5 hours and Codex's week.
    const BARS: [[usize; 4]; 4] = [
        [122, 103, 111, 12],
        [122, 155, 111, 12],
        [122, 249, 111, 12],
        [122, 301, 111, 12],
    ];
    const STAMP: [usize; 4] = [135, 395, 160, 60];

    #[test]
    fn stamp_follows_the_worst_limit() {
        for (used, expected) in [
            (0, Stamp::Balance),
            (69, Stamp::Balance),
            (70, Stamp::Attention),
            (89, Stamp::Attention),
            (90, Stamp::Ending),
            (100, Stamp::Ending),
        ] {
            for place in 0..4 {
                let mut used_of = [0; 4];
                used_of[place] = used;
                let [a, b, c, d] = used_of;
                let usage = usage(account(a, b), account(c, d));
                assert_eq!(stamp(&usage, NOW), Some(expected), "{used} {place}");
            }
        }
        // A limit that renewed no longer counts, and one that is missing never did.
        let renewed = usage(account(95, 10), Account::default());
        assert_eq!(stamp(&renewed, NOW + 2 * 3600), Some(Stamp::Balance));
        assert_eq!(stamp(&Usage::default(), NOW), None);
    }

    #[test]
    fn tokens_are_grouped_by_thousands() {
        for (tokens, text) in [
            (0, "0"),
            (999, "999"),
            (1000, "1.000"),
            (100_000, "100.000"),
            (2_220_187, "2.220.187"),
        ] {
            assert_eq!(grouped(tokens), text);
        }
    }

    #[test]
    fn each_bar_follows_its_own_limit() {
        let bars = |used: [u64; 4]| {
            let [a, b, c, d] = used;
            let image = pixels("15:42:10", &usage(account(a, b), account(c, d)), NOW);
            BARS.map(|bar| (count(&image, bar, INK), count(&image, bar, ALERT)))
        };
        let base = bars([0; 4]);
        for place in 0..4 {
            let mut last = base[place].0;
            for used in [20, 50, 89] {
                let mut all = [0; 4];
                all[place] = used;
                let now = bars(all);
                assert!(now[place].0 > last, "{place} {used}");
                assert_eq!(now[place].1, 0, "{place} {used}");
                last = now[place].0;
                for other in (0..4).filter(|other| *other != place) {
                    assert_eq!(now[other], base[other], "{place} {used}");
                }
            }
            let mut all = [0; 4];
            all[place] = 90;
            assert!(bars(all)[place].1 > 500, "{place}");
        }
    }

    #[test]
    fn nothing_known_prints_no_stamp_and_no_percentage() {
        let empty = pixels("15:42:10", &Usage::default(), NOW);
        for color in [ALERT, 0x0c8a4b, 0xc46a00] {
            assert_eq!(count(&empty, [0, 0, 320, 480], color), 0);
        }
        let zero = usage(account(0, 0), account(0, 0));
        let zero = pixels("15:42:10", &zero, NOW);
        assert!(count(&zero, STAMP, 0x0c8a4b) > 100);
        let percent = |image: &[u32]| count(image, [236, 100, 60, 18], INK);
        assert_ne!(percent(&empty), percent(&zero));
    }

    #[test]
    fn old_reading_shows_its_time_and_seconds_change_nothing() {
        let usage = usage(account(20, 30), account(40, 50));
        let fresh = pixels("15:42:10", &usage, NOW + 3600);
        let old = pixels("15:42:10", &usage, NOW + 3601);
        for y in [120, 266] {
            let place = [210, y, 86, 16];
            assert_eq!(count(&fresh, place, INK), 0);
            assert!(count(&old, place, INK) > 0);
        }
        assert!(fresh == pixels("15:42:59", &usage, NOW + 3600));
        assert!(fresh != pixels("15:43:00", &usage, NOW + 3600));
    }

    #[test]
    fn large_numbers_stay_on_the_paper() {
        let heavy = |five_hours, week| Account {
            today: 888_888_888,
            ..account(five_hours, week)
        };
        let image = pixels("23:59:59", &usage(heavy(100, 100), heavy(100, 100)), NOW);
        // Names on the left never touch the numbers on the right.
        for [x, y, w, h] in [
            [116, 74, 14, 18],
            [110, 364, 14, 20],
            [234, 103, 3, 12],
            [15, 20, 9, 420],
            [296, 20, 9, 420],
        ] {
            let paper = count(&image, [x, y, w, h], PAPER);
            assert_eq!(paper, w * h, "{x} {y}");
        }
    }
}
