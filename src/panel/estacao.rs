use super::{
    canvas::{Align, Canvas, compass, degrees, read_at},
    percentage,
};
use crate::weather::{Weather, condition};
use cairo::ImageSurface;
use std::f64::consts::TAU;

const WIDTH: i32 = super::HEIGHT;
const HEIGHT: i32 = super::WIDTH;
const WOOD: u32 = 0x4a2a1a;
const GROOVE: u32 = 0x3b2013;
const BRASS: u32 = 0xc99a3e;
const DARK_BRASS: u32 = 0x7a5a1f;
const IVORY: u32 = 0xf6eed8;
const INK: u32 = 0x2a2118;
const RED: u32 = 0xc4262b;
const GLASS: u32 = 0xe4ecec;
const WATER: u32 = 0x4a9fce;
const LABEL: u32 = 0xd9b98c;
const AMBER: u32 = 0xffd98a;

/// The scale of the thermometer. The number beside it goes further.
const COLDEST: f64 = -10.;
const HOTTEST: f64 = 40.;

impl Canvas {
    /// The face of a round instrument, with its brass ring and shadow.
    fn dial(&self, x: f64, y: f64, radius: f64) -> Result<(), cairo::Error> {
        self.ink(0, 0.4);
        self.ctx.new_path();
        self.ctx.arc(x + 2., y + 3., radius + 9., 0., TAU);
        self.ctx.fill()?;
        self.disc(x, y, radius + 8., BRASS)?;
        self.disc(x, y, radius + 3., DARK_BRASS)?;
        self.disc(x, y, radius, IVORY)
    }

    fn thermometer(&self, temperature: Option<f64>) -> Result<(), cairo::Error> {
        let level =
            |t: f64| 246. - (t.clamp(COLDEST, HOTTEST) - COLDEST) * 196. / (HOTTEST - COLDEST);
        self.round([16., 14., 84., 292.], 14., BRASS)?;
        self.round([22., 20., 72., 280.], 10., IVORY)?;
        for t in (COLDEST as i32..=HOTTEST as i32).step_by(5) {
            let y = level(f64::from(t));
            let (end, width) = if t % 10 == 0 { (66., 2.) } else { (69., 1.2) };
            self.line((60., y), (end, y), width, INK)?;
            if t % 10 == 0 {
                let place = (90., y + 5.);
                self.text(place, (13., 24.), INK, &t.to_string(), Align::Right)?;
            }
        }
        self.round([42., 42., 14., 216.], 7., 0xd9cfb6)?;
        self.disc(49., 268., 17., RED)?;
        if let Some(t) = temperature {
            let top = level(t);
            self.block([45., top, 8., 266. - top], RED)?;
        }
        Ok(())
    }

    fn humidity(&self, value: Option<u8>) -> Result<(), cairo::Error> {
        let (x, y) = (196., 96.);
        let at = |percent: f64, radius: f64| {
            let (sin, cos) = (135. + percent * 2.7).to_radians().sin_cos();
            (x + cos * radius, y + sin * radius)
        };
        self.dial(x, y, 76.)?;
        for mark in 0..=10 {
            let percent = f64::from(mark) * 10.;
            let width = if mark % 5 == 0 { 3. } else { 1.5 };
            self.line(at(percent, 64.), at(percent, 73.), width, INK)?;
        }
        let number = percentage(value.map(u64::from));
        self.text((x, 148.), (25., 70.), INK, &number, Align::Center)?;
        self.text((x, 164.), (14., 70.), INK, "Umidade", Align::Center)?;
        if let Some(value) = value {
            self.line((x, y), at(f64::from(value.min(100)), 60.), 4., RED)?;
        }
        self.disc(x, y, 7., DARK_BRASS)
    }

    /// The red end points to where the wind comes from.
    fn wind(&self, from: Option<f64>) -> Result<(), cairo::Error> {
        let (x, y) = (196., 242.);
        self.dial(x, y, 58.)?;
        for (name, dx, dy) in [
            ("N", 0., -40.),
            ("S", 0., 51.),
            ("L", 45., 5.),
            ("O", -45., 5.),
        ] {
            self.text((x + dx, y + dy), (15., 20.), INK, name, Align::Center)?;
        }
        if let Some(from) = from {
            let (sin, cos) = from.to_radians().sin_cos();
            for (tip, rgb) in [(-34., RED), (34., 0x8d8371)] {
                self.ink(rgb, 1.);
                self.ctx.move_to(x - sin * tip, y + cos * tip);
                self.ctx.line_to(x + cos * 8., y + sin * 8.);
                self.ctx.line_to(x - cos * 8., y - sin * 8.);
                self.ctx.fill()?;
            }
        }
        self.disc(x, y, 5., DARK_BRASS)
    }

    fn rain(&self, chance: Option<u8>) -> Result<(), cairo::Error> {
        let glass = [308., 22., 56., 276.];
        self.round([300., 14., 72., 292.], 12., BRASS)?;
        self.round(glass, 8., GLASS)?;
        let height = f64::from(chance.unwrap_or(0).min(100)) * 2.36;
        self.ctx.save()?;
        self.outline(glass, 8.);
        self.ctx.clip();
        self.block([308., 298. - height, 56., height], WATER)?;
        self.ctx.restore()?;
        for mark in 1..=9 {
            let y = 298. - f64::from(mark) * 23.6;
            self.line((350., y), (364., y), 1.5, INK)?;
        }
        self.text((336., 36.), (13., 50.), INK, "Chuva", Align::Center)?;
        let number = percentage(chance.map(u64::from));
        self.text((336., 54.), (20., 50.), INK, &number, Align::Center)
    }
}

pub(super) fn draw(clock: &str, weather: &Weather, now: i64) -> Result<ImageSurface, cairo::Error> {
    let (surface, canvas) = Canvas::new(WIDTH, HEIGHT)?;
    canvas.block([0., 0., 480., 320.], WOOD)?;
    for plank in 0..9 {
        canvas.block([0., f64::from(plank) * 36. + 34., 480., 2.], GROOVE)?;
    }
    let report = weather.report.as_ref();
    // An expired reading says nothing about now, so only its time stays.
    let current = report.filter(|report| !report.is_expired(now));
    canvas.thermometer(current.map(|report| report.temperature))?;
    canvas.humidity(current.map(|report| report.humidity))?;
    canvas.wind(current.map(|report| report.wind_from))?;
    canvas.rain(current.and_then(|report| report.rain(now)))?;

    // Between the gauge and the edge of the screen.
    let right = |y: f64, size: f64, rgb, text: &str| {
        canvas.text((468., y), (size, 90.), rgb, text, Align::Right)
    };
    let or_dashes = |text: Option<String>| text.unwrap_or_else(|| "--".into());
    // Seconds would only send more pixels.
    right(44., 25., IVORY, clock.get(..5).unwrap_or(clock))?;
    let temperature = or_dashes(current.map(|report| degrees(report.temperature)));
    right(108., 50., AMBER, &temperature)?;
    let state = match report {
        // The sign already says what is missing.
        None if weather.city.is_none() => String::new(),
        None => "Sem dados".into(),
        Some(report) if report.is_old(now) => read_at(report, now),
        Some(report) => condition(report.code, report.daylight).into(),
    };
    right(138., 16., IVORY, &state)?;
    let today = current.and_then(|report| report.today(now));
    let wind = current.map_or("Vento".into(), |report| {
        format!("Vento {}", compass(report.wind_from))
    });
    for (index, (name, value)) in [
        ("Sensação", current.map(|report| degrees(report.feels))),
        (
            "Mín / máx",
            today.map(|day| format!("{} / {}", degrees(day.low), degrees(day.high))),
        ),
        (
            &wind,
            current.map(|report| format!("{} km/h", report.wind.round() as i64)),
        ),
    ]
    .into_iter()
    .enumerate()
    {
        let y = 178. + index as f64 * 48.;
        right(y, 14., LABEL, name)?;
        right(y + 21., 19., IVORY, &or_dashes(value))?;
    }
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

    const NOW: i64 = 1_798_480_800;
    /// The column over the bulb, the dial of humidity, the one of wind and the rain gauge.
    const COLUMN: [usize; 4] = [45, 42, 8, 200];
    const HUMIDITY: [usize; 4] = [130, 30, 132, 130];
    const WIND: [usize; 4] = [140, 186, 112, 112];
    const RAIN: [usize; 4] = [310, 58, 38, 238];

    fn weather() -> Weather {
        Weather {
            city: Some(City {
                name: "Springfield".into(),
                region: String::new(),
                latitude: 0.,
                longitude: 0.,
            }),
            report: Some(Report {
                read_at: NOW,
                temperature: 24.,
                feels: 26.,
                humidity: 86,
                wind: 22.,
                wind_from: 225.,
                code: 61,
                daylight: true,
                hours: vec![Hour {
                    at: NOW + 3600,
                    temperature: 22.,
                    rain: Some(80),
                }],
                days: vec![Day {
                    at: NOW - 3600,
                    low: 18.,
                    high: 27.,
                    rain: Some(80),
                    code: 61,
                }],
            }),
        }
    }

    fn with(change: impl Fn(&mut Report)) -> Weather {
        let mut weather = weather();
        change(weather.report.as_mut().unwrap());
        weather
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
            Theme::Estacao,
        )
        .unwrap();
        let data = frame.data().unwrap();
        let words = data.as_chunks::<4>().0.iter();
        words.map(|p| u32::from_ne_bytes(*p) & 0xffffff).collect()
    }

    fn image(weather: &Weather) -> Vec<u32> {
        image_at("14:20:10", weather, NOW)
    }

    fn amount(weather: &Weather, area: [usize; 4], color: u32) -> usize {
        count(&image(weather), 480, area, color)
    }

    /// The middle of the pixels of a color, which tells where a needle points.
    fn middle(image: &[u32], [x, y, w, h]: [usize; 4], color: u32) -> (f64, f64) {
        let (mut sum, mut total) = ((0., 0.), 0.);
        for y in y..y + h {
            for x in x..x + w {
                if image[y * 480 + x] == color {
                    sum = (sum.0 + x as f64, sum.1 + y as f64);
                    total += 1.;
                }
            }
        }
        assert!(total > 0., "no needle");
        (sum.0 / total, sum.1 / total)
    }

    #[test]
    fn instruments_follow_their_values() {
        let column = |t: f64| amount(&with(|r| r.temperature = t), COLUMN, RED);
        assert!(column(-5.) > 0);
        assert!(column(0.) > column(-5.) && column(24.) > column(0.) && column(40.) > column(24.));
        let water = |chance| amount(&with(|r| r.hours[0].rain = chance), RAIN, WATER);
        assert_eq!((water(Some(0)), water(None)), (0, 0));
        assert!(water(Some(10)) > 0);
        assert!(water(Some(80)) > water(Some(10)) && water(Some(100)) > water(Some(80)));
        // From the lower left, over the top, to the lower right.
        let needle = |value| middle(&image(&with(|r| r.humidity = value)), HUMIDITY, RED);
        let [dry, half, wet] = [0, 50, 100].map(needle);
        assert!(dry.0 < 190. && dry.1 > 100., "{dry:?}");
        assert!((half.0 - 196.).abs() < 2. && half.1 < 80., "{half:?}");
        assert!(wet.0 > 202. && wet.1 > 100., "{wet:?}");
    }

    #[test]
    fn wind_needle_points_to_where_it_comes_from() {
        for (from, x, y) in [
            (0., 0., -1.),
            (90., 1., 0.),
            (180., 0., 1.),
            (270., -1., 0.),
        ] {
            let tip = middle(&image(&with(|r| r.wind_from = from)), WIND, RED);
            let (dx, dy) = (tip.0 - 195.5, tip.1 - 241.5);
            assert!(
                (dx - x * 14.).abs() < 4. && (dy - y * 14.).abs() < 4.,
                "{from}: {tip:?}"
            );
        }
        assert_eq!([0., 44., 225., 359.].map(compass), ["N", "NE", "SO", "N"]);
    }

    #[test]
    fn old_reading_shows_its_time_and_expired_one_empties_the_instruments() {
        let at = |age| image_at("14:20:10", &weather(), NOW + age);
        assert!(at(1700) == at(0));
        assert!(at(1801) != at(0));
        let expired = at(3 * 3600 + 1);
        for (area, color) in [(COLUMN, RED), (HUMIDITY, RED), (WIND, RED), (RAIN, WATER)] {
            assert!(count(&at(1801), 480, area, color) > 0);
            assert_eq!(count(&expired, 480, area, color), 0);
        }
        // No number of the old reading is left.
        let other = with(|r| {
            (r.temperature, r.feels, r.humidity, r.wind) = (3., 1., 20, 90.);
            (r.wind_from, r.code) = (10., 0);
            r.hours[0].rain = Some(10);
            (r.days[0].low, r.days[0].high) = (-9., 9.);
        });
        assert!(image_at("14:20:10", &other, NOW + 3 * 3600 + 1) == expired);
    }

    #[test]
    fn without_a_city_it_asks_for_one() {
        let nowhere = image(&Weather::default());
        let waiting = image(&Weather {
            report: None,
            ..weather()
        });
        assert!(nowhere != waiting);
        // The sign covers the middle of the screen only when there is no city.
        let sign = [100, 140, 20, 30];
        assert!(count(&nowhere, 480, sign, SIGN) > 500);
        assert_eq!(count(&waiting, 480, sign, SIGN), 0);
        // Beside the sign there is no other message.
        assert_eq!(count(&nowhere, 480, [376, 124, 94, 5], IVORY), 0);
        assert_eq!(count(&nowhere, 480, [394, 124, 76, 18], IVORY), 0);
        assert!(count(&waiting, 480, [394, 124, 76, 18], IVORY) > 0);
        for image in [nowhere, waiting] {
            assert_eq!(count(&image, 480, COLUMN, RED), 0);
            assert_eq!(count(&image, 480, RAIN, WATER), 0);
        }
    }

    #[test]
    fn cold_and_heat_stay_inside_the_thermometer() {
        assert_eq!([-0.4, -10.5, 7.5].map(degrees), ["0°", "-11°", "8°"]);
        let whole = |t: f64| image(&with(|r| r.temperature = t));
        let column = |t: f64| count(&whole(t), 480, COLUMN, RED);
        assert_eq!(column(-30.), column(-10.));
        assert_eq!(column(55.), column(40.));
        // The number still tells them apart.
        assert!(whole(55.) != whole(40.) && whole(-30.) != whole(-10.));
        // Nothing red over the glass.
        assert_eq!(count(&whole(55.), 480, [22, 20, 72, 21], RED), 0);
    }

    #[test]
    fn seconds_do_not_change_the_drawing_and_the_widest_texts_fit() {
        let wide = with(|r| {
            (r.temperature, r.feels, r.humidity, r.wind) = (-28., -38., 100, 120.);
            (r.wind_from, r.code) = (225., 0);
            r.hours[0].rain = Some(100);
            (r.days[0].low, r.days[0].high) = (-38., -28.);
        });
        assert!(image_at("23:58:00", &wide, NOW) == image_at("23:58:59", &wide, NOW));
        assert!(image_at("23:58:00", &wide, NOW) != image_at("23:59:00", &wide, NOW));
        // The wood around the texts on the right and the frame of the gauge stay as they were.
        let (narrow, wide) = (image(&with(|r| r.temperature = 1.)), image(&wide));
        for (from, to) in [(300, 308), (364, 375), (470, 480)] {
            for y in 0..320 {
                let row = y * 480 + from..y * 480 + to;
                assert!(narrow[row.clone()] == wide[row], "{from} {y}");
            }
        }
    }
}
