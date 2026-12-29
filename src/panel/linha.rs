use super::{
    canvas::{Align, Canvas, Sky, degrees, read_at},
    percentage,
};
use crate::{
    usage,
    weather::{Hour, Report, Weather, condition},
};
use cairo::ImageSurface;

const WIDTH: i32 = super::HEIGHT;
const HEIGHT: i32 = super::WIDTH;
const NIGHT: u32 = 0x10212b;
const WHITE: u32 = 0xffffff;
const MUTED: u32 = 0xa9c0ca;
const ACCENT: u32 = 0xffb84d;
const RAIN: u32 = 0x4cb8e8;
const DRIZZLE: u32 = 0x2f7596;
const SKY: Sky = Sky {
    light: ACCENT,
    cloud: 0xdbe6ea,
    water: RAIN,
    snow: WHITE,
};

/// Marks from now to the same time tomorrow, three hours apart.
const SLOTS: usize = 9;
const LEFT: f64 = 30.;
const HOUR_WIDTH: f64 = 17.5;
/// Where the curve goes, from the hottest to the coldest hour.
const TOP: f64 = 122.;
const BOTTOM: f64 = 184.;
/// Degrees between the top and the bottom, at least. A steady day must not look like a mountain.
const SPAN: f64 = 6.;
const GROUND: f64 = 258.;

/// The hours from the one that is running, which has the measured temperature.
fn upcoming(report: &Report, now: i64) -> Vec<Hour> {
    let past = report.hours.partition_point(|hour| hour.at <= now);
    let mut hours = report.hours[past.saturating_sub(1)..].to_vec();
    if let Some(first) = hours.first_mut() {
        first.temperature = report.temperature;
    }
    hours
}

/// When it is most likely to rain in the next twenty-four hours.
fn summary(report: &Report, now: i64) -> String {
    match report.rain_peak(now, 24) {
        None => "Chuva: --".into(),
        Some((chance, _)) if chance < 30 => format!("Sem chuva à vista ({chance}%)"),
        Some((chance, start)) if start <= now => format!("Chuva: {chance}% agora"),
        Some((chance, start)) => format!("Chuva: {chance}% às {}", usage::hour(start)),
    }
}

impl Canvas {
    fn curve(&self, hours: &[Hour]) -> Result<(), cairo::Error> {
        let hours = &hours[..hours.len().min((SLOTS - 1) * 3 + 1)];
        if hours.len() < 2 {
            return Ok(());
        }
        let range = |pick: fn(f64, f64) -> f64, from| {
            hours.iter().map(|hour| hour.temperature).fold(from, pick)
        };
        let (low, high) = (range(f64::min, f64::MAX), range(f64::max, f64::MIN));
        let span = (high - low).max(SPAN);
        let top = (high + low + span) / 2.;
        let place = |index: usize| {
            let y = TOP + (top - hours[index].temperature) / span * (BOTTOM - TOP);
            (LEFT + index as f64 * HOUR_WIDTH, y)
        };
        let trace = || {
            let start = place(0);
            self.ctx.new_path();
            self.ctx.move_to(start.0, start.1);
            // Each hour is crossed in the direction from the one before to the one after.
            let last = hours.len() - 1;
            let slope = |index: usize| {
                let (from, to) = (place(index.saturating_sub(1)), place((index + 1).min(last)));
                (to.1 - from.1) / (to.0 - from.0)
            };
            let third = HOUR_WIDTH / 3.;
            for index in 1..=last {
                let (from, to) = (place(index - 1), place(index));
                let leave = from.1 + slope(index - 1) * third;
                let arrive = to.1 - slope(index) * third;
                self.ctx
                    .curve_to(from.0 + third, leave, to.0 - third, arrive, to.0, to.1);
            }
        };
        trace();
        self.ctx.line_to(place(hours.len() - 1).0, 196.);
        self.ctx.line_to(LEFT, 196.);
        self.ctx.close_path();
        self.ink(ACCENT, 0.15);
        self.ctx.fill()?;
        trace();
        self.ink(ACCENT, 1.);
        self.ctx.set_line_width(4.);
        self.ctx.stroke()?;
        for index in (0..hours.len()).step_by(6) {
            let (x, y) = place(index);
            if index > 0 {
                self.disc(x, y, 4., ACCENT)?;
            }
            // A curve that climbs on either side would cross a number right above the mark.
            let near = index.saturating_sub(1)..=(index + 1).min(hours.len() - 1);
            let highest = near.map(|index| place(index).1).fold(y, f64::min);
            let number = degrees(hours[index].temperature);
            let above = (x, highest - 11.);
            self.text(above, (16., 50.), WHITE, &number, Align::Center)?;
        }
        let (x, y) = place(0);
        self.disc(x, y, 8., WHITE)?;
        self.disc(x, y, 5., ACCENT)
    }

    fn bars(&self, hours: &[Hour]) -> Result<(), cairo::Error> {
        for slot in 0..SLOTS {
            let Some(start) = hours.get(slot * 3) else {
                break;
            };
            let x = LEFT + (slot * 3) as f64 * HOUR_WIDTH;
            let inside = hours.iter().skip(slot * 3 + 1).take(3);
            if let Some(chance) = inside.filter_map(|hour| hour.rain).max() {
                let height = (f64::from(chance.min(100)) * 0.46).max(2.);
                let color = if chance >= 50 { RAIN } else { DRIZZLE };
                self.round(
                    [x - 15., GROUND - height, 30., height],
                    height.min(3.),
                    color,
                )?;
            }
            let (name, color) = if slot == 0 {
                ("agora".into(), WHITE)
            } else {
                (usage::hour(start.at), MUTED)
            };
            self.text((x, 276.), (14., 50.), color, &name, Align::Center)?;
        }
        Ok(())
    }
}

pub(super) fn draw(clock: &str, weather: &Weather, now: i64) -> Result<ImageSurface, cairo::Error> {
    let (surface, canvas) = Canvas::new(WIDTH, HEIGHT)?;
    canvas.block([0., 0., 480., 320.], NIGHT)?;
    let report = weather.report.as_ref();
    // An expired reading says nothing about now, so only its time stays.
    let current = report.filter(|report| !report.is_expired(now));
    let or_dashes = |text: Option<String>| text.unwrap_or_else(|| "--".into());

    let temperature = or_dashes(current.map(|report| degrees(report.temperature)));
    canvas.text((16., 72.), (68., 118.), WHITE, &temperature, Align::Left)?;
    if let Some(report) = current {
        canvas.sky((166., 42.), 1., report.code, report.daylight, &SKY)?;
    }
    let state = match report {
        // The sign already says what is missing.
        None if weather.city.is_none() => String::new(),
        None => "Sem dados".into(),
        Some(report) if report.is_old(now) => read_at(report, now),
        Some(report) => condition(report.code, report.daylight).into(),
    };
    canvas.text((198., 38.), (22., 140.), WHITE, &state, Align::Left)?;
    let feels = or_dashes(current.map(|report| degrees(report.feels)));
    let feels = format!("Sensação {feels}");
    canvas.text((198., 64.), (17., 140.), MUTED, &feels, Align::Left)?;
    // Seconds would only send more pixels.
    let clock = clock.get(..5).unwrap_or(clock);
    canvas.text((464., 38.), (26., 100.), WHITE, clock, Align::Right)?;
    let today = current
        .and_then(|report| report.today(now))
        .map(|day| format!("{} a {}", degrees(day.low), degrees(day.high)));
    canvas.text(
        (464., 64.),
        (17., 100.),
        MUTED,
        &or_dashes(today),
        Align::Right,
    )?;

    canvas.line((14., GROUND), (466., GROUND), 1.5, 0x35505d)?;
    let footer = match current {
        Some(report) => {
            let hours = upcoming(report, now);
            canvas.bars(&hours)?;
            canvas.curve(&hours)?;
            summary(report, now)
        }
        None => "Sem dados recentes".into(),
    };
    let color = if footer.starts_with("Chuva") {
        RAIN
    } else {
        WHITE
    };
    canvas.text((16., 307.), (20., 218.), color, &footer, Align::Left)?;
    let humidity = percentage(current.map(|report| u64::from(report.humidity)));
    let wind = or_dashes(current.map(|report| (report.wind.round() as i64).to_string()));
    let air = format!("Umidade {humidity}   Vento {wind} km/h");
    canvas.text((464., 306.), (15., 220.), MUTED, &air, Align::Right)?;
    if weather.city.is_none() {
        canvas.sign((240., 160.))?;
    }
    Ok(surface)
}

#[cfg(test)]
mod tests {
    use super::super::{
        canvas::SIGN,
        probe::{count, stats},
    };
    use super::*;
    use crate::{palette::Theme, panel, usage::Usage, weather::*};

    const HOUR: i64 = 3600;
    /// The top of an hour. The drawings are made twenty minutes later.
    const START: i64 = 1_798_480_800;
    const NOW: i64 = START + 20 * 60;
    const CURVE: [usize; 4] = [20, 100, 440, 98];

    fn weather(temperature: impl Fn(i64) -> f64, rain: impl Fn(i64) -> u8) -> Weather {
        let hour = |n| Hour {
            at: START + n * HOUR,
            temperature: temperature(n),
            rain: Some(rain(n)),
        };
        Weather {
            city: Some(City {
                name: "Springfield".into(),
                region: String::new(),
                latitude: 0.,
                longitude: 0.,
            }),
            report: Some(Report {
                read_at: NOW,
                temperature: temperature(0),
                feels: 26.,
                humidity: 86,
                wind: 22.,
                wind_from: 225.,
                code: 3,
                daylight: true,
                hours: (0..30).map(hour).collect(),
                days: vec![Day {
                    at: START - HOUR,
                    low: 18.,
                    high: 27.,
                    rain: Some(80),
                    code: 61,
                }],
            }),
        }
    }

    fn image_at(clock: &str, weather: &Weather, now: i64) -> Vec<u32> {
        let stats = stats(clock, None, None, 0);
        let usage = Usage::default();
        let mut frame = panel::draw_theme(
            &stats,
            &usage,
            weather,
            &Default::default(),
            now,
            Theme::Linha,
        )
        .unwrap();
        let data = frame.data().unwrap();
        let words = data.as_chunks::<4>().0.iter();
        words.map(|p| u32::from_ne_bytes(*p) & 0xffffff).collect()
    }

    fn image(weather: &Weather) -> Vec<u32> {
        image_at("14:20:10", weather, NOW)
    }

    /// The height of the curve near a column, from the top of the screen.
    fn curve(image: &[u32], x: usize) -> f64 {
        let rows: Vec<_> = (CURVE[1]..CURVE[1] + CURVE[3])
            .filter(|y| image[y * 480 + x] == ACCENT)
            .collect();
        assert!(!rows.is_empty(), "no curve at {x}");
        rows.iter().sum::<usize>() as f64 / rows.len() as f64
    }

    /// The height of each bar, bright or not.
    fn bars(image: &[u32]) -> [usize; 9] {
        std::array::from_fn(|slot| {
            let x = 30 + (slot as f64 * 52.5) as usize;
            let bar = [x, 205, 1, 52];
            count(image, 480, bar, RAIN) + count(image, 480, bar, DRIZZLE)
        })
    }

    #[test]
    fn curve_follows_the_next_hours() {
        let rising = image(&weather(|n| n as f64, |_| 0));
        let heights = [60, 150, 240, 330, 430].map(|x| curve(&rising, x));
        assert!(heights.is_sorted_by(|a, b| a > b), "{heights:?}");
        // One warm hour between two marks of three hours is not lost.
        let peak = image(&weather(|n| if n == 13 { 30. } else { 15. }, |_| 0));
        assert!(curve(&peak, 257) < curve(&peak, 200) - 20.);
    }

    /// The number beside the first mark is the measured one, the same as in the header.
    #[test]
    fn curve_starts_at_the_temperature_of_now() {
        let mut chosen = weather(|n| if n == 1 { 10. } else { 20. }, |_| 0);
        let before = image(&chosen);
        chosen.report.as_mut().unwrap().temperature = 10.;
        assert!(curve(&image(&chosen), 40) > curve(&before, 40) + 15.);
    }

    /// Smoothing must not stop at every hour, which would draw stairs.
    #[test]
    fn steep_climb_does_not_stop_at_each_hour() {
        let image = image(&weather(|n| n.clamp(7, 13) as f64, |_| 0));
        // Ten pixels up in each hour of the climb, so more than two in these four columns.
        let steps = [9, 10, 11].map(|hour| {
            let x = 30 + (hour as f64 * HOUR_WIDTH) as usize;
            curve(&image, x - 2) - curve(&image, x + 2)
        });
        assert!(steps.iter().all(|step| *step > 1.4), "{steps:?}");
    }

    #[test]
    fn steady_and_extreme_days_stay_in_their_place() {
        let steady = image(&weather(|n| 20. + (n % 2) as f64 * 0.4, |_| 0));
        let heights = [60, 150, 240, 330, 430].map(|x| curve(&steady, x));
        let spread = heights
            .iter()
            .fold(0_f64, |most, y| most.max((y - heights[0]).abs()));
        assert!(spread < 8., "{heights:?}");
        let wild = image(&weather(|n| if n < 12 { -38. } else { 48. }, |_| 0));
        assert!(curve(&wild, 100) > curve(&wild, 400) + 30.);
        // Nothing of the curve goes over the header or the bars.
        for band in [[230, 76, 230, 20], [20, 200, 440, 58]] {
            assert_eq!(count(&wild, 480, band, ACCENT), 0);
        }
    }

    #[test]
    fn bars_show_the_highest_chance_of_each_three_hours() {
        let flat = bars(&image(&weather(|_| 20., |_| 0)));
        assert!(flat.iter().all(|height| *height == flat[0] && *height <= 3));
        // The value of an hour is about the sixty minutes before it.
        for (hour, slot) in [(1, 0), (3, 0), (4, 1), (5, 1), (6, 1), (24, 7), (27, 8)] {
            let image = image(&weather(|_| 20., |n| if n == hour { 80 } else { 0 }));
            let bars = bars(&image);
            assert!(bars[slot] > 30, "{hour}: {bars:?}");
            for other in (0..9).filter(|other| *other != slot) {
                assert_eq!(bars[other], flat[0], "{hour}: {bars:?}");
            }
        }
        let bright = |chance| {
            let image = image(&weather(|_| 20., |_| chance));
            count(&image, 480, [15, 205, 450, 52], RAIN) > 0
        };
        assert!(!bright(49) && bright(50));
    }

    #[test]
    fn footer_tells_when_it_rains() {
        let say = |hour: i64, chance| {
            let weather = weather(|_| 20., |n| if n == hour { chance } else { 5 });
            summary(&weather.report.unwrap(), NOW)
        };
        let at = |n| usage::hour(START + n * HOUR);
        assert_eq!(say(4, 80), format!("Chuva: 80% às {}", at(3)));
        assert_eq!(say(24, 30), format!("Chuva: 30% às {}", at(23)));
        // The hour that is already running.
        assert_eq!(say(1, 90), "Chuva: 90% agora");
        assert_eq!(say(4, 29), "Sem chuva à vista (29%)");
        // Only the next twenty-four hours count.
        assert_eq!(say(26, 90), "Sem chuva à vista (5%)");
        let mut report = weather(|_| 20., |_| 0).report.unwrap();
        report.hours.clear();
        assert_eq!(summary(&report, NOW), "Chuva: --");
    }

    #[test]
    fn old_reading_keeps_the_curve_and_expired_one_removes_it() {
        let chosen = weather(|n| n as f64, |_| 80);
        let at = |age| image_at("14:20:10", &chosen, NOW + age);
        let marks = |image: &[u32]| {
            let area = [20, 205, 440, 52];
            (
                count(image, 480, CURVE, ACCENT),
                count(image, 480, area, RAIN),
            )
        };
        let (line, bars) = marks(&at(2 * HOUR));
        assert!(line > 500 && bars > 500);
        assert_eq!(marks(&at(3 * HOUR + 1)), (0, 0));
        let other = weather(|n| -n as f64, |_| 10);
        assert!(image_at("14:20:10", &other, NOW + 3 * HOUR + 1) == at(3 * HOUR + 1));
    }

    #[test]
    fn short_or_empty_forecasts_do_not_fail() {
        for hours in [0, 1, 2, 10] {
            let mut chosen = weather(|n| n as f64, |_| 80);
            chosen.report.as_mut().unwrap().hours.truncate(hours);
            image(&chosen);
        }
        let nowhere = image(&Weather::default());
        assert!(count(&nowhere, 480, [100, 140, 20, 30], SIGN) > 500);
    }

    #[test]
    fn seconds_do_not_change_the_drawing_and_the_widest_texts_fit() {
        let mut wide = weather(|_| -28., |_| 100);
        let report = wide.report.as_mut().unwrap();
        (report.feels, report.humidity, report.wind) = (-38., 100, 120.);
        (report.days[0].low, report.days[0].high) = (-38., -28.);
        (report.code, report.daylight) = (0, true);
        assert!(image_at("23:58:00", &wide, NOW) == image_at("23:58:59", &wide, NOW));
        // Between the texts of each row, and at the edges, there is only background.
        let image = image_at("23:58:00", &wide, NOW);
        for area in [
            [136, 10, 5, 70],
            [340, 10, 18, 70],
            [236, 288, 6, 30],
            [0, 0, 8, 320],
            [470, 0, 10, 320],
        ] {
            assert_eq!(
                count(&image, 480, area, NIGHT),
                area[2] * area[3],
                "{area:?}"
            );
        }
    }
}
