use super::{
    canvas::{Align, Canvas, Sky, compass, degrees},
    percentage,
};
use crate::{
    usage,
    weather::{Hour, Report, Weather},
};
use cairo::{FontSlant, FontWeight, ImageSurface};

const PAPER: u32 = 0xf1ead9;
const INK: u32 = 0x1d1a16;
const SOFT: u32 = 0x5b5347;
const SHADE: u32 = 0xe2d8c1;
/// Where the engraving goes.
const PICTURE: [f64; 4] = [14., 152., 150., 122.];
const PRINT: Sky = Sky {
    light: INK,
    cloud: INK,
    water: INK,
    snow: INK,
};
/// On a dark sky the light is the paper itself.
const NIGHT: Sky = Sky {
    light: PAPER,
    cloud: PAPER,
    water: PAPER,
    snow: PAPER,
};

/// How the news calls this hour of the day.
fn period(hour: i32) -> &'static str {
    match hour {
        0..6 => "DE MADRUGADA",
        6..12 => "DE MANHÃ",
        12..18 => "À TARDE",
        _ => "À NOITE",
    }
}

/// The news of the day, by the first rule that fits.
fn headline(report: &Report, now: i64) -> [String; 2] {
    let temperatures = || {
        let next = report.next(now, 12).map(|hour| hour.temperature);
        next.chain([report.temperature])
    };
    let hottest = temperatures().fold(f64::MIN, f64::max);
    let coldest = temperatures().fold(f64::MAX, f64::min);
    let rain = report.rain_peak(now, 12);
    let (chance, start) = rain.unwrap_or((0, now));
    let [first, second] = match report.code {
        95..=99 => ["TEMPORAL AGORA,", "FIQUE EM CASA"],
        71..=77 | 85 | 86 => ["NEVE NA CIDADE,", "VISTA O CASACO"],
        51..=67 | 80..=82 => ["CHUVA AGORA,", "LEVE GUARDA-CHUVA"],
        _ if chance >= 50 => {
            let when = usage::time(start);
            let hour = when.get(..2).and_then(|hour| hour.parse().ok());
            let when = match hour {
                Some(hour) if start > now => period(hour),
                _ => "CHEGANDO",
            };
            return [format!("CHUVA {when},"), "LEVE GUARDA-CHUVA".into()];
        }
        _ if chance >= 30 => ["PODE CHOVER,", "OLHE PARA O CÉU"],
        _ if hottest >= 33. => ["CALOR FORTE,", "BEBA BASTANTE ÁGUA"],
        _ if coldest <= 12. => ["FRIO NA CIDADE,", "PEGUE UM CASACO"],
        45 | 48 => ["NEBLINA NA CIDADE,", "CUIDADO NA RUA"],
        0 | 1 if report.daylight => ["SOL NA CIDADE,", "PODE LAVAR ROUPA"],
        0 | 1 => ["NOITE ABERTA,", "OLHE AS ESTRELAS"],
        _ => ["CÉU COM NUVENS,", "SEM CHUVA À VISTA"],
    };
    [first.into(), second.into()]
}

/// Two sentences with the hours that matter in the next day.
fn story(report: &Report, now: i64) -> [String; 2] {
    let extreme = |name: &str, better: fn(f64, f64) -> bool| {
        let mut found: Option<&Hour> = None;
        for hour in report.next(now, 24) {
            if found.is_none_or(|best| better(hour.temperature, best.temperature)) {
                found = Some(hour);
            }
        }
        found.map_or_else(String::new, |hour| {
            let (at, degrees) = (usage::hour(hour.at), degrees(hour.temperature));
            format!("{name} às {at}, com {degrees}.")
        })
    };
    let first = match report.rain_peak(now, 24) {
        Some((30.., start)) if start <= now => "Chuva mais provável agora.".into(),
        Some((30.., start)) => format!("Chuva mais provável às {}.", usage::hour(start)),
        _ => extreme("Mais quente", |one, best| one > best),
    };
    let second = if report.is_old(now) {
        reading(report, now)
    } else {
        extreme("Mais frio", |one, best| one < best)
    };
    [first, second]
}

/// When the reading was made. The day matters if it was not today.
fn reading(report: &Report, now: i64) -> String {
    let at = report.read_at;
    if usage::date(at) == usage::date(now) {
        format!("Leitura feita às {}.", usage::time(at))
    } else {
        format!("Leitura feita {}.", usage::day_time(at))
    }
}

impl Canvas {
    fn weight(&self, weight: FontWeight) {
        self.ctx
            .select_font_face("Noto Serif", FontSlant::Normal, weight);
    }

    /// A town under the sky of now, like an old engraving.
    fn engraving(&self, report: Option<&Report>) -> Result<(), cairo::Error> {
        let [x, y, w, h] = PICTURE;
        let clear_night = report.is_some_and(|report| report.code <= 1 && !report.daylight);
        let (sky, line, town) = if clear_night {
            (INK, 0x6a6254, 0x8d8371)
        } else {
            (SHADE, 0xa79e8b, INK)
        };
        self.block(PICTURE, sky)?;
        self.ctx.save()?;
        self.ctx.rectangle(x, y, w, h);
        self.ctx.clip();
        if let Some(report) = report {
            for row in 0..11 {
                let y = y + 6. + f64::from(row) * 8.;
                self.line((x, y), (x + w, y), 1., line)?;
            }
            let colors = if clear_night { &NIGHT } else { &PRINT };
            // The rays of the sun need some empty sky around them.
            if report.code <= 1 && report.daylight {
                self.disc(x + 75., y + 46., 45., sky)?;
            }
            let place = (x + 75., y + 46.);
            self.sky(place, 1.75, report.code, report.daylight, colors)?;
        }
        self.ink(town, 1.);
        for (dx, dy) in [
            (0., 122.),
            (0., 104.),
            (20., 100.),
            (20., 90.),
            (30., 82.),
            (40., 90.),
            (40., 98.),
            (96., 94.),
            (150., 106.),
            (150., 122.),
        ] {
            self.ctx.line_to(x + dx, y + dy);
        }
        self.ctx.fill()?;
        self.ctx.restore()?;
        self.ink(INK, 1.);
        self.ctx.set_line_width(1.5);
        self.ctx.rectangle(x, y, w, h);
        self.ctx.stroke()
    }

    /// The next three days, side by side.
    fn days(&self, report: Option<&Report>, now: i64) -> Result<(), cairo::Error> {
        for x in [111., 209.] {
            self.line((x, 336.), (x, 436.), 1., INK)?;
        }
        let days = report.into_iter().flat_map(|report| &report.days);
        for (index, day) in days.filter(|day| day.at > now).take(3).enumerate() {
            let x = 62. + index as f64 * 98.;
            // Noon is on the right day even if the city is in another time zone.
            let name = usage::day_name(day.at + 12 * 60 * 60);
            self.weight(FontWeight::Bold);
            self.text((x, 350.), (17., 88.), INK, name, Align::Center)?;
            self.sky((x, 376.), 0.85, day.code, true, &PRINT)?;
            let range = format!("{} / {}", degrees(day.low), degrees(day.high));
            self.text((x, 416.), (16., 88.), INK, &range, Align::Center)?;
            self.weight(FontWeight::Normal);
            let rain = format!("chuva {}", percentage(day.rain.map(u64::from)));
            self.text((x, 434.), (13., 88.), SOFT, &rain, Align::Center)?;
        }
        Ok(())
    }
}

pub(super) fn draw(clock: &str, weather: &Weather, now: i64) -> Result<ImageSurface, cairo::Error> {
    let (surface, canvas) = Canvas::new(super::WIDTH, super::HEIGHT)?;
    canvas.block([0., 0., 320., 480.], PAPER)?;
    let rule = |y: f64, width: f64| canvas.line((14., y), (306., y), width, INK);
    let left = |y: f64, size: f64, room: f64, rgb, text: &str| {
        canvas.text((14., y), (size, room), rgb, text, Align::Left)
    };
    let right = |y: f64, size: f64, room: f64, rgb, text: &str| {
        canvas.text((306., y), (size, room), rgb, text, Align::Right)
    };
    let report = weather.report.as_ref();
    // An expired reading is not news, so only its time stays.
    let current = report.filter(|report| !report.is_expired(now));
    let or_dashes = |text: Option<String>| text.unwrap_or_else(|| "--".into());

    canvas.weight(FontWeight::Bold);
    canvas.text((160., 40.), (36., 290.), INK, "O Boletim", Align::Center)?;
    rule(50., 3.)?;
    rule(55., 1.)?;
    // Seconds would only send more pixels.
    right(73., 16., 60., INK, clock.get(..5).unwrap_or(clock))?;
    canvas.weight(FontWeight::Normal);
    left(72., 13., 220., SOFT, &usage::long_date(now))?;
    rule(80., 1.)?;

    canvas.weight(FontWeight::Bold);
    let news = current.map_or_else(
        || ["SEM NOTÍCIAS".into(), "DO TEMPO".into()],
        |report| headline(report, now),
    );
    left(110., 28., 292., INK, &news[0])?;
    left(141., 28., 292., INK, &news[1])?;

    canvas.engraving(current)?;
    let temperature = or_dashes(current.map(|report| degrees(report.temperature)));
    right(206., 60., 132., INK, &temperature)?;
    let rain = percentage(current.and_then(|report| report.rain(now)).map(u64::from));
    right(274., 19., 132., INK, &format!("Chuva {rain}"))?;
    canvas.weight(FontWeight::Normal);
    let feels = or_dashes(current.map(|report| degrees(report.feels)));
    right(230., 16., 132., SOFT, &format!("Sensação {feels}"))?;
    let today = current
        .and_then(|report| report.today(now))
        .map(|day| format!("{} a {}", degrees(day.low), degrees(day.high)));
    right(252., 16., 132., SOFT, &or_dashes(today))?;

    let [first, second] = match (current, report) {
        (Some(report), _) => story(report, now),
        (None, Some(report)) => ["A previsão está atrasada.".into(), reading(report, now)],
        (None, None) if weather.city.is_none() => Default::default(),
        (None, None) => ["Aguardando a previsão.".into(), String::new()],
    };
    left(297., 15., 292., INK, &first)?;
    left(317., 15., 292., INK, &second)?;
    rule(328., 1.)?;
    canvas.days(current, now)?;
    rule(444., 3.)?;
    canvas.weight(FontWeight::Bold);
    let humidity = percentage(current.map(|report| u64::from(report.humidity)));
    left(466., 15., 130., INK, &format!("Umidade {humidity}"))?;
    let wind = or_dashes(current.map(|report| {
        let speed = report.wind.round() as i64;
        format!("{speed} km/h {}", compass(report.wind_from))
    }));
    right(466., 15., 156., INK, &format!("Vento {wind}"))?;
    if weather.city.is_none() {
        canvas.sign((160., 220.))?;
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
    const START: i64 = 1_798_480_800;
    const NOW: i64 = START + 20 * 60;
    const PICTURE: [usize; 4] = [16, 154, 146, 118];

    fn report() -> Report {
        let hour = |n| Hour {
            at: START + n * HOUR,
            temperature: 20.,
            rain: Some(5),
        };
        let day = |n: i64| Day {
            at: START - HOUR + n * 24 * HOUR,
            low: 17.,
            high: 26.,
            rain: Some(65),
            code: 61,
        };
        Report {
            read_at: NOW,
            temperature: 20.,
            feels: 21.,
            humidity: 58,
            wind: 9.,
            wind_from: 45.,
            code: 3,
            daylight: true,
            hours: (0..30).map(hour).collect(),
            days: (0..4).map(day).collect(),
        }
    }

    fn with(change: impl Fn(&mut Report)) -> Report {
        let mut report = report();
        change(&mut report);
        report
    }

    fn image_at(clock: &str, report: Option<Report>, city: bool, now: i64) -> Vec<u32> {
        let city = city.then(|| City {
            name: "Springfield".into(),
            region: String::new(),
            latitude: 0.,
            longitude: 0.,
        });
        let weather = Weather { city, report };
        let stats = stats(clock, None, None, 0);
        let usage = Usage::default();
        let mut frame = panel::draw_theme(
            &stats,
            &usage,
            &weather,
            &Default::default(),
            now,
            Theme::Boletim,
        )
        .unwrap();
        let data = frame.data().unwrap();
        let words = data.as_chunks::<4>().0.iter();
        words.map(|p| u32::from_ne_bytes(*p) & 0xffffff).collect()
    }

    fn image(report: Report) -> Vec<u32> {
        image_at("14:20:10", Some(report), true, NOW)
    }

    #[test]
    fn headline_follows_the_first_rule_that_fits() {
        let says = |change: &dyn Fn(&mut Report)| headline(&with(change), NOW)[0].clone();
        assert_eq!(says(&|r| r.code = 95), "TEMPORAL AGORA,");
        assert_eq!(says(&|r| r.code = 75), "NEVE NA CIDADE,");
        for code in [51, 65, 80] {
            assert_eq!(says(&|r| r.code = code), "CHUVA AGORA,");
        }
        assert_eq!(says(&|r| r.hours[1].rain = Some(50)), "CHUVA CHEGANDO,");
        assert_eq!(says(&|r| r.hours[5].rain = Some(49)), "PODE CHOVER,");
        assert_eq!(says(&|r| r.hours[5].rain = Some(29)), "CÉU COM NUVENS,");
        assert_eq!(says(&|r| r.hours[5].temperature = 33.), "CALOR FORTE,");
        assert_eq!(says(&|r| r.hours[5].temperature = 12.), "FRIO NA CIDADE,");
        // Beyond twelve hours it is not news yet.
        assert_eq!(says(&|r| r.hours[14].temperature = 12.), "CÉU COM NUVENS,");
        assert_eq!(says(&|r| r.hours[14].rain = Some(90)), "CÉU COM NUVENS,");
        assert_eq!(says(&|r| r.code = 45), "NEBLINA NA CIDADE,");
        assert_eq!(says(&|r| r.code = 0), "SOL NA CIDADE,");
        assert_eq!(
            says(&|r| (r.code, r.daylight) = (1, false)),
            "NOITE ABERTA,"
        );
        // Rain matters more than heat, and a storm more than both.
        let all = |r: &mut Report| {
            r.hours[5].rain = Some(80);
            r.hours[5].temperature = 35.;
        };
        assert!(says(&all).starts_with("CHUVA"));
        assert_eq!(headline(&with(all), NOW)[1], "LEVE GUARDA-CHUVA");
    }

    #[test]
    fn rain_is_announced_by_the_time_of_day() {
        for (hour, name) in [
            (0, "DE MADRUGADA"),
            (5, "DE MADRUGADA"),
            (6, "DE MANHÃ"),
            (12, "À TARDE"),
            (17, "À TARDE"),
            (18, "À NOITE"),
            (23, "À NOITE"),
        ] {
            assert_eq!(period(hour), name);
        }
    }

    #[test]
    fn story_gives_the_hours_that_matter() {
        let at = |n: i64| usage::hour(START + n * HOUR);
        let day = with(|r| {
            r.hours[3].temperature = 27.4;
            r.hours[15].temperature = 11.;
        });
        assert_eq!(
            story(&day, NOW),
            [
                format!("Mais quente às {}, com 27°.", at(3)),
                format!("Mais frio às {}, com 11°.", at(15))
            ]
        );
        let wet = with(|r| r.hours[4].rain = Some(80));
        assert_eq!(
            story(&wet, NOW)[0],
            format!("Chuva mais provável às {}.", at(3))
        );
        let now = with(|r| r.hours[1].rain = Some(80));
        assert_eq!(story(&now, NOW)[0], "Chuva mais provável agora.");
        // An old reading tells its time.
        let old = story(&day, NOW + 1801);
        assert_eq!(old[1], format!("Leitura feita às {}.", usage::time(NOW)));
        story(&with(|r| r.hours.clear()), NOW);
    }

    #[test]
    fn each_condition_has_its_own_picture() {
        let picture = |code, daylight| {
            let image = image(with(|r| (r.code, r.daylight) = (code, daylight)));
            let [x, y, w, h] = PICTURE;
            (y..y + h)
                .flat_map(|y| image[y * 320 + x..][..w].to_vec())
                .collect::<Vec<_>>()
        };
        let all = [
            (0, true),
            (0, false),
            (3, true),
            (45, true),
            (61, true),
            (75, true),
            (95, true),
        ]
        .map(|(code, daylight)| picture(code, daylight));
        for (index, one) in all.iter().enumerate() {
            assert!(all[..index].iter().all(|other| other != one), "{index}");
        }
    }

    #[test]
    fn expired_reading_leaves_no_old_news() {
        let at = |report, age| image_at("14:20:10", Some(report), true, NOW + age);
        let late = 3 * HOUR + 1;
        let other = with(|r| {
            (r.temperature, r.feels, r.humidity, r.wind, r.code) = (3., 1., 20, 90., 95);
            r.days.iter_mut().for_each(|day| day.high = 9.);
        });
        assert!(at(report(), late) == at(other, late));
        assert!(at(report(), 0) != at(report(), late));
    }

    #[test]
    fn missing_city_and_missing_data_are_told_apart() {
        let sign = [30, 214, 20, 12];
        let nowhere = image_at("14:20:10", None, false, NOW);
        let waiting = image_at("14:20:10", None, true, NOW);
        assert_eq!(count(&nowhere, 320, sign, SIGN), 20 * 12);
        assert_eq!(count(&waiting, 320, sign, SIGN), 0);
        image(with(|r| (r.hours.clear(), r.days.clear()).0));
        image(with(|r| r.days.truncate(2)));
    }

    #[test]
    fn seconds_do_not_change_the_drawing_and_the_widest_texts_fit() {
        let wide = with(|r| {
            (r.temperature, r.feels, r.humidity, r.wind) = (-28., -38., 100, 120.);
            (r.wind_from, r.code) = (225., 45);
            for day in &mut r.days {
                (day.low, day.high, day.rain) = (-38., -28., Some(100));
            }
        });
        let at = |clock| image_at(clock, Some(wide.clone()), true, NOW);
        assert!(at("23:58:00") == at("23:58:59"));
        assert!(at("23:58:00") != at("23:59:00"));
        // The margins and the space between the picture and the numbers.
        for area in [[0, 0, 12, 480], [308, 0, 12, 480], [166, 150, 5, 126]] {
            assert_eq!(
                count(&at("23:58:00"), 320, area, PAPER),
                area[2] * area[3],
                "{area:?}"
            );
        }
    }
}
