//! The weather in the city the user chose, from Open-Meteo.

use crate::{claude, usage};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    env, fs, io,
    path::{Path, PathBuf},
    sync::{Arc, Mutex, MutexGuard, PoisonError, mpsc},
    thread,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

const HOUR: i64 = 60 * 60;
const OLD: i64 = 30 * 60;
const EXPIRED: i64 = 3 * HOUR;
/// Time between two questions to the service, and the wait after a failed one.
const PAUSE: Duration = Duration::from_secs(15 * 60);
const RETRY: Duration = Duration::from_secs(60);
const TIMEOUT: Duration = Duration::from_secs(10);

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct City {
    pub name: String,
    /// State and country, to tell apart cities with the same name.
    pub region: String,
    pub latitude: f64,
    pub longitude: f64,
}

impl City {
    /// The city in the window's preferences.
    pub fn saved(config: &Path) -> Option<Self> {
        let mut saved: toml::Table = toml::from_str(&fs::read_to_string(config).ok()?).ok()?;
        let city: Self = saved.remove("city")?.try_into().ok()?;
        city.is_valid().then_some(city)
    }

    pub fn is_valid(&self) -> bool {
        self.latitude.abs() <= 90. && self.longitude.abs() <= 180.
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Hour {
    pub at: i64,
    pub temperature: f64,
    /// Chance of rain, in percent, during the hour that ends at `at`.
    pub rain: Option<u8>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Day {
    /// Midnight in the city.
    pub at: i64,
    pub low: f64,
    pub high: f64,
    pub rain: Option<u8>,
    pub code: u8,
}

/// One answer of the service. Times are in seconds since the Unix epoch.
#[derive(Clone, Debug, PartialEq)]
pub struct Report {
    pub read_at: i64,
    pub temperature: f64,
    pub feels: f64,
    pub humidity: u8,
    /// Speed in km/h and the direction it comes from, in degrees from north.
    pub wind: f64,
    pub wind_from: f64,
    pub code: u8,
    pub daylight: bool,
    pub hours: Vec<Hour>,
    pub days: Vec<Day>,
}

impl Report {
    /// Nothing when the text is not a complete forecast, like the page of a Wi-Fi login.
    pub fn parse(body: &str, read_at: i64) -> Option<Self> {
        Self::from_json(&serde_json::from_str(body).ok()?, read_at)
    }

    fn from_json(answer: &Value, read_at: i64) -> Option<Self> {
        let now = &answer["current"];
        let hourly = &answer["hourly"];
        let daily = &answer["daily"];
        let times = |list: &Value| Some(list["time"].as_array()?.len());
        let hours = (0..times(hourly)?).map(|n| {
            Some(Hour {
                at: hourly["time"][n].as_i64()?,
                temperature: hourly["temperature_2m"][n].as_f64()?,
                rain: small(&hourly["precipitation_probability"][n]),
            })
        });
        let days = (0..times(daily)?).map(|n| {
            Some(Day {
                at: daily["time"][n].as_i64()?,
                low: daily["temperature_2m_min"][n].as_f64()?,
                high: daily["temperature_2m_max"][n].as_f64()?,
                rain: small(&daily["precipitation_probability_max"][n]),
                code: small(&daily["weather_code"][n])?,
            })
        });
        Some(Self {
            read_at,
            temperature: now["temperature_2m"].as_f64()?,
            feels: now["apparent_temperature"].as_f64()?,
            humidity: small(&now["relative_humidity_2m"])?,
            wind: now["wind_speed_10m"].as_f64()?,
            wind_from: now["wind_direction_10m"].as_f64()?,
            code: small(&now["weather_code"])?,
            daylight: now["is_day"].as_u64()? == 1,
            // An hour or a day with gaps is left out, and the others stay.
            hours: hours.flatten().collect(),
            days: days.flatten().collect(),
        })
    }

    /// The highest chance of rain in the next twelve hours.
    pub fn rain(&self, now: i64) -> Option<u8> {
        self.rain_peak(now, 12).map(|(chance, _)| chance)
    }

    /// The hours still to come, up to this many from now.
    pub fn next(&self, now: i64, hours: i64) -> impl Iterator<Item = &Hour> {
        let next = now + 1..=now + hours * HOUR;
        self.hours
            .iter()
            .filter(move |hour| next.contains(&hour.at))
    }

    /// The highest chance of rain in the next hours, and when that hour starts.
    pub fn rain_peak(&self, now: i64, hours: i64) -> Option<(u8, i64)> {
        let mut peak: Option<(u8, i64)> = None;
        for hour in self.next(now, hours) {
            if let Some(chance) = hour.rain
                && peak.is_none_or(|(most, _)| chance > most)
            {
                // The chance is about the sixty minutes before this time.
                peak = Some((chance, hour.at - HOUR));
            }
        }
        peak
    }

    pub fn today(&self, now: i64) -> Option<&Day> {
        // The day on which daylight saving ends has 25 hours.
        let today = |day: &&Day| (day.at..day.at + 25 * HOUR).contains(&now);
        self.days.iter().rfind(today)
    }

    /// Whether some updates were missed, so the time of the reading should be shown.
    pub fn is_old(&self, now: i64) -> bool {
        now - self.read_at > OLD
    }

    /// Whether the reading says nothing about the weather now.
    pub fn is_expired(&self, now: i64) -> bool {
        now - self.read_at > EXPIRED
    }
}

fn small(value: &Value) -> Option<u8> {
    u8::try_from(value.as_u64()?).ok()
}

/// A short name for a WMO weather code, or nothing for an unknown one.
pub fn condition(code: u8, daylight: bool) -> &'static str {
    match code {
        0 | 1 if daylight => "Ensolarado",
        0 | 1 => "Céu limpo",
        2 => "Nuvens",
        3 => "Nublado",
        45 | 48 => "Neblina",
        51..=57 => "Garoa",
        61..=67 | 80..=82 => "Chuva",
        71..=77 | 85 | 86 => "Neve",
        95..=99 => "Temporal",
        _ => "",
    }
}

/// What the themes draw. The report is always about the city beside it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Weather {
    pub city: Option<City>,
    pub report: Option<Report>,
}

/// `$XDG_STATE_HOME/turing/weather.json`, where the last reading stays.
pub fn cache() -> Option<PathBuf> {
    let path = |name| {
        env::var_os(name)
            .map(PathBuf::from)
            .filter(|path| path.is_absolute())
    };
    path("XDG_STATE_HOME")
        .or_else(|| Some(path("HOME")?.join(".local/state")))
        .map(|folder| folder.join("turing/weather.json"))
}

/// The saved answer, if it is about this city.
fn load(cache: &Path, city: &City) -> Option<Report> {
    let saved: Value = serde_json::from_slice(&fs::read(cache).ok()?).ok()?;
    let owner = City::deserialize(&saved["city"]).ok()?;
    if owner != *city {
        return None;
    }
    Report::from_json(&saved["answer"], saved["read_at"].as_i64()?)
}

fn save(cache: &Path, city: &City, read_at: i64, answer: &Value) -> io::Result<()> {
    if let Some(folder) = cache.parent() {
        fs::create_dir_all(folder)?;
    }
    let saved = json!({ "city": city, "read_at": read_at, "answer": answer });
    claude::replace(cache, &saved.to_string())
}

/// Reads an answer and keeps it for the next start. Nothing if it is not a forecast.
fn accept(cache: &Path, city: &City, body: &str, now: i64) -> Option<Report> {
    let answer = serde_json::from_str(body).ok()?;
    let report = Report::from_json(&answer, now)?;
    // Without the file, only the next start is slower.
    let _ = save(cache, city, now, &answer);
    Some(report)
}

fn get(url: &str, query: &[(&str, &str)]) -> Result<String, String> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(TIMEOUT))
        // Says nothing about the user or this project.
        .user_agent("weather-client")
        .build()
        .into();
    agent
        .get(url)
        .query_pairs(query.iter().copied())
        .call()
        .and_then(|mut answer| answer.body_mut().read_to_string())
        .map_err(|error| format!("Sem resposta do Open-Meteo: {error}"))
}

/// Asks for the forecast of a city. Only its coordinates are sent.
pub fn fetch(city: &City) -> Result<String, String> {
    let (latitude, longitude) = (city.latitude.to_string(), city.longitude.to_string());
    get(
        "https://api.open-meteo.com/v1/forecast",
        &[
            ("latitude", &latitude),
            ("longitude", &longitude),
            (
                "current",
                "temperature_2m,apparent_temperature,relative_humidity_2m,weather_code,is_day,\
                 wind_speed_10m,wind_direction_10m",
            ),
            ("hourly", "temperature_2m,precipitation_probability"),
            (
                "daily",
                "weather_code,temperature_2m_max,temperature_2m_min,precipitation_probability_max",
            ),
            ("timeformat", "unixtime"),
            ("timezone", "auto"),
            ("forecast_days", "4"),
            ("forecast_hours", "30"),
        ],
    )
}

/// Cities with this name, the best matches first. No match gives an empty list.
pub fn search(name: &str) -> Result<Vec<City>, String> {
    let body = get(
        "https://geocoding-api.open-meteo.com/v1/search",
        &[
            ("name", name.trim()),
            ("count", "8"),
            ("language", "pt"),
            ("format", "json"),
        ],
    )?;
    cities(&body).ok_or_else(|| "O Open-Meteo deu uma resposta inesperada.".into())
}

fn cities(body: &str) -> Option<Vec<City>> {
    let answer: Value = serde_json::from_str(body).ok()?;
    // The service leaves the list out when it finds nothing.
    let results = answer.as_object()?.get("results");
    let found = results.and_then(Value::as_array).into_iter().flatten();
    let city = |result: &Value| {
        let region: Vec<_> = ["admin1", "country"]
            .iter()
            .filter_map(|part| result[part].as_str())
            .collect();
        Some(City {
            name: result["name"].as_str()?.into(),
            region: region.join(", "),
            latitude: result["latitude"].as_f64()?,
            longitude: result["longitude"].as_f64()?,
        })
    };
    Some(found.filter_map(city).filter(City::is_valid).collect())
}

/// One reading, for a single drawing. A recent one saved on disk is used again.
pub fn read(city: Option<City>, cache: &Path, now: i64) -> Weather {
    read_with(city, cache, now, fetch)
}

fn read_with(
    city: Option<City>,
    cache: &Path,
    now: i64,
    fetch: impl FnOnce(&City) -> Result<String, String>,
) -> Weather {
    let Some(city) = city else {
        return Weather::default();
    };
    let saved = load(cache, &city);
    let recent = 0..PAUSE.as_secs() as i64;
    let report = match saved {
        Some(saved) if recent.contains(&(now - saved.read_at)) => Some(saved),
        saved => fetch(&city)
            .ok()
            .and_then(|body| accept(cache, &city, &body, now))
            .or(saved),
    };
    Weather {
        city: Some(city),
        report,
    }
}

struct Wish {
    city: Option<City>,
    active: bool,
}

/// Asks for the weather in its own thread, so drawing and sending never wait for the network.
/// Dropping it does not wait either: the thread ends by itself after the current question.
pub struct Watcher {
    latest: Arc<Mutex<Weather>>,
    wishes: mpsc::Sender<Wish>,
}

impl Watcher {
    /// Nothing is asked before `set`. Normally `fetch` is the function of this module.
    pub fn start(
        cache: PathBuf,
        fetch: impl FnMut(&City) -> Result<String, String> + Send + 'static,
    ) -> Self {
        Self::paced(cache, [PAUSE, RETRY], fetch)
    }

    fn paced(
        cache: PathBuf,
        [pause, retry]: [Duration; 2],
        mut fetch: impl FnMut(&City) -> Result<String, String> + Send + 'static,
    ) -> Self {
        let latest = Arc::new(Mutex::new(Weather::default()));
        let shared = latest.clone();
        let (wishes, changes) = mpsc::channel::<Wish>();
        // A new city may have been chosen while the answer was on its way.
        let publish = move |city: &City, report| {
            let mut latest = lock(&shared);
            if latest.city.as_ref() == Some(city) {
                latest.report = Some(report);
            }
        };
        thread::spawn(move || {
            let mut wish = Wish {
                city: None,
                active: false,
            };
            // The last question and how long to wait after it.
            let mut asked = (UNIX_EPOCH, Duration::ZERO);
            loop {
                let wait = wish.active.then(|| remaining(asked));
                let change = match (&wish.city, wait) {
                    (Some(_), Some(wait)) => changes.recv_timeout(wait.min(RETRY)),
                    _ => changes
                        .recv()
                        .map_err(|_| mpsc::RecvTimeoutError::Disconnected),
                };
                match change {
                    Ok(new) => {
                        if new.city != wish.city {
                            asked = (UNIX_EPOCH, Duration::ZERO);
                            if let Some(city) = &new.city
                                && let Some(saved) = load(&cache, city)
                            {
                                let age = Duration::from_secs(saved.read_at.max(0) as u64);
                                asked = (UNIX_EPOCH + age, pause);
                                publish(city, saved);
                            }
                        }
                        wish = new;
                    }
                    Err(mpsc::RecvTimeoutError::Disconnected) => return,
                    Err(mpsc::RecvTimeoutError::Timeout) => {
                        let Some(city) = &wish.city else { continue };
                        if remaining(asked) > Duration::ZERO {
                            continue;
                        }
                        let report = fetch(city)
                            .ok()
                            .and_then(|body| accept(&cache, city, &body, usage::now()));
                        let wait = if report.is_some() { pause } else { retry };
                        asked = (SystemTime::now(), wait);
                        if let Some(report) = report {
                            publish(city, report);
                        }
                    }
                }
            }
        });
        Self { latest, wishes }
    }

    /// Chooses the city, and whether someone is looking at it.
    pub fn set(&self, city: Option<City>, active: bool) {
        {
            let mut latest = lock(&self.latest);
            if latest.city != city {
                *latest = Weather {
                    city: city.clone(),
                    report: None,
                };
            }
        }
        let _ = self.wishes.send(Wish { city, active });
    }

    pub fn latest(&self) -> Weather {
        lock(&self.latest).clone()
    }
}

fn lock(weather: &Mutex<Weather>) -> MutexGuard<'_, Weather> {
    weather.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Uses the wall clock, because the other one stops while the computer sleeps.
fn remaining((at, wait): (SystemTime, Duration)) -> Duration {
    // A clock set back would make the wait endless, so the question is asked at once.
    at.elapsed()
        .map_or(Duration::ZERO, |spent| wait.saturating_sub(spent))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Instant;

    // The top of an hour, two hours into the city's day.
    const NOW: i64 = 1_798_480_800;

    /// An answer like the real ones, with `rain` for each hour from `NOW`.
    fn answer(temperature: f64, rain: &[u8]) -> String {
        let hours: Vec<_> = (0..rain.len() as i64).map(|n| NOW + n * HOUR).collect();
        json!({
            "current": {
                "time": NOW, "interval": 900, "temperature_2m": temperature,
                "apparent_temperature": 2.2, "relative_humidity_2m": 61, "weather_code": 3,
                "is_day": 1, "wind_speed_10m": 4.7, "wind_direction_10m": 298
            },
            "hourly": {
                "time": hours,
                "temperature_2m": vec![temperature; rain.len()],
                "precipitation_probability": rain
            },
            "daily": {
                "time": [NOW - 2 * HOUR, NOW + 22 * HOUR],
                "weather_code": [3, 61],
                "temperature_2m_max": [7.6, 3.6],
                "temperature_2m_min": [-5.2, -3.6],
                "precipitation_probability_max": [1, 80]
            }
        })
        .to_string()
    }

    fn city(name: &str) -> City {
        City {
            name: name.into(),
            region: "Ilinóis, EUA".into(),
            latitude: 39.80172,
            longitude: -89.64371,
        }
    }

    fn until(what: &str, done: impl Fn() -> bool) {
        let limit = Instant::now() + Duration::from_secs(5);
        while !done() {
            assert!(Instant::now() < limit, "{what}");
            thread::sleep(Duration::from_millis(5));
        }
    }

    fn temperature(watcher: &Watcher) -> Option<f64> {
        watcher.latest().report.map(|report| report.temperature)
    }

    #[test]
    fn answer_becomes_a_report() {
        let report = Report::parse(&answer(5.3, &[0, 10]), NOW).unwrap();
        assert_eq!((report.temperature, report.feels), (5.3, 2.2));
        assert_eq!((report.humidity, report.code), (61, 3));
        assert_eq!((report.wind, report.wind_from), (4.7, 298.));
        assert!(report.daylight);
        assert_eq!(report.hours.len(), 2);
        assert_eq!(report.hours[1].rain, Some(10));
        assert_eq!((report.days[1].low, report.days[1].high), (-3.6, 3.6));
        assert_eq!((report.days[1].rain, report.days[1].code), (Some(80), 61));
        // The service leaves gaps as null. The rest of that hour is still good.
        let gap = answer(5.3, &[0, 10]).replace("[0,10]", "[null,10]");
        let hours = Report::parse(&gap, NOW).unwrap().hours;
        assert_eq!((hours.len(), hours[0].rain), (2, None));
        for bad in ["", "<html>Entre no Wi-Fi</html>", "{}", "[]"] {
            assert_eq!(Report::parse(bad, NOW), None, "{bad}");
        }
    }

    #[test]
    fn rain_is_the_highest_of_the_next_twelve_hours() {
        let mut rain = [5; 25];
        rain[12] = 40;
        rain[13] = 90;
        let report = Report::parse(&answer(5., &rain), NOW).unwrap();
        assert_eq!(report.rain(NOW), Some(40));
        assert_eq!(report.rain(NOW + HOUR), Some(90));
        // Each value is about the hour that ends at its time, so a past one does not count.
        assert_eq!(report.rain(NOW + 13 * HOUR), Some(5));
        assert_eq!(report.rain(NOW + 30 * HOUR), None);
    }

    #[test]
    fn today_follows_midnight() {
        let report = Report::parse(&answer(5., &[0]), NOW).unwrap();
        let low = |now| report.today(now).map(|day| day.low);
        assert_eq!(low(NOW), Some(-5.2));
        assert_eq!(low(NOW + 22 * HOUR - 1), Some(-5.2));
        assert_eq!(low(NOW + 22 * HOUR), Some(-3.6));
        assert_eq!(low(NOW + 72 * HOUR), None);
    }

    #[test]
    fn readings_get_old_and_then_expire() {
        let report = Report::parse(&answer(5., &[0]), NOW).unwrap();
        let state = |age| (report.is_old(NOW + age), report.is_expired(NOW + age));
        assert_eq!(state(1800), (false, false));
        assert_eq!(state(1801), (true, false));
        assert_eq!(state(10800), (true, false));
        assert_eq!(state(10801), (true, true));
    }

    #[test]
    fn conditions_have_short_names() {
        for (code, name) in [
            (0, "Ensolarado"),
            (2, "Nuvens"),
            (3, "Nublado"),
            (48, "Neblina"),
            (55, "Garoa"),
            (65, "Chuva"),
            (81, "Chuva"),
            (75, "Neve"),
            (86, "Neve"),
            (96, "Temporal"),
            (42, ""),
        ] {
            assert_eq!(condition(code, true), name, "{code}");
        }
        assert_eq!(condition(1, false), "Céu limpo");
    }

    #[test]
    fn search_lists_state_and_country() {
        let body = json!({"results": [
            {"name": "Springfield", "latitude": 39.80172, "longitude": -89.64371,
             "admin1": "Ilinóis", "country": "EUA"},
            {"name": "Mônaco", "latitude": 43.7, "longitude": 7.4, "country": "Mônaco"},
            {"name": "Sem lugar"}
        ]});
        let found = cities(&body.to_string()).unwrap();
        assert_eq!(found.len(), 2);
        assert_eq!(found[0], city("Springfield"));
        assert_eq!(found[1].region, "Mônaco");
        // This is how the service says that nothing was found.
        assert_eq!(cities("{\"generationtime_ms\":0.5}"), Some(vec![]));
        assert_eq!(cities("<html>"), None);
    }

    #[test]
    fn chosen_city_comes_from_the_preferences() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.toml");
        assert_eq!(City::saved(&path), None);
        for bad in ["theme = \"terminal\"", "[city]\nname = \"X\"", "[[["] {
            fs::write(&path, bad).unwrap();
            assert_eq!(City::saved(&path), None, "{bad}");
        }
        let place = "[city]\nname = \"Springfield\"\nregion = \"Ilinóis, EUA\"\n";
        let write = |latitude: &str| {
            let text = format!("{place}latitude = {latitude}\nlongitude = -89.64371\n");
            fs::write(&path, text).unwrap();
        };
        write("39.80172");
        assert_eq!(City::saved(&path), Some(city("Springfield")));
        write("139.8");
        assert_eq!(City::saved(&path), None);
    }

    #[test]
    fn saved_reading_comes_back_only_for_the_same_city() {
        let dir = tempfile::tempdir().unwrap();
        // The folder does not exist yet, as on a first run.
        let cache = dir.path().join("turing/weather.json");
        let offline = |_: &City| Err("sem rede".to_string());
        let online = |_: &City| Ok(answer(5.3, &[0]));
        let get = |name, now, fetch: &dyn Fn(&City) -> Result<String, String>| {
            let weather = read_with(Some(city(name)), &cache, now, fetch);
            assert_eq!(weather.city, Some(city(name)));
            weather.report.map(|r| (r.temperature, r.read_at))
        };
        assert_eq!(get("A", NOW, &offline), None);
        assert_eq!(get("A", NOW, &online), Some((5.3, NOW)));
        // Fresh enough, so the service is left alone.
        let forbidden = |_: &City| -> Result<String, String> { panic!("consulta sem motivo") };
        assert_eq!(get("A", NOW + 899, &forbidden), Some((5.3, NOW)));
        // Later it asks again, and without an answer the old reading stays.
        assert_eq!(get("A", NOW + 901, &offline), Some((5.3, NOW)));
        assert_eq!(get("B", NOW, &offline), None);
        assert_eq!(read_with(None, &cache, NOW, forbidden), Weather::default());
    }

    #[test]
    fn inactive_watcher_does_not_ask() {
        let dir = tempfile::tempdir().unwrap();
        let (asked, questions) = mpsc::channel();
        let watcher = Watcher::start(dir.path().join("w.json"), move |city| {
            asked.send(city.name.clone()).unwrap();
            Ok(answer(5.3, &[0]))
        });
        let quiet = || questions.recv_timeout(Duration::from_millis(100)).is_err();
        assert!(quiet());
        watcher.set(None, true);
        assert!(quiet());
        watcher.set(Some(city("A")), false);
        assert!(quiet());
        assert_eq!(watcher.latest().city, Some(city("A")));
        watcher.set(Some(city("A")), true);
        assert_eq!(
            questions.recv_timeout(Duration::from_secs(5)),
            Ok("A".into())
        );
        until("no reading", || temperature(&watcher) == Some(5.3));
        // Leaving and coming back must not ask again before its time.
        watcher.set(Some(city("A")), false);
        watcher.set(Some(city("A")), true);
        assert!(quiet());
    }

    #[test]
    fn failure_is_tried_again_sooner() {
        assert!(RETRY < PAUSE);
        let dir = tempfile::tempdir().unwrap();
        let (asked, questions) = mpsc::channel();
        let mut answers = vec![Ok(answer(5.3, &[0])), Err("sem rede".to_string())];
        let pauses = [Duration::from_secs(3600), Duration::from_millis(20)];
        let watcher = Watcher::paced(dir.path().join("w.json"), pauses, move |_| {
            asked.send(()).unwrap();
            answers.pop().expect("consulta a mais")
        });
        watcher.set(Some(city("A")), true);
        for _ in 0..2 {
            questions.recv_timeout(Duration::from_secs(5)).unwrap();
        }
        until("no reading", || temperature(&watcher) == Some(5.3));
        assert!(questions.recv_timeout(Duration::from_millis(100)).is_err());
    }

    #[test]
    fn bad_answers_keep_the_last_reading() {
        let dir = tempfile::tempdir().unwrap();
        let (asked, questions) = mpsc::channel();
        let mut first = true;
        let pauses = [Duration::from_millis(10); 2];
        let watcher = Watcher::paced(dir.path().join("w.json"), pauses, move |_| {
            let _ = asked.send(());
            if std::mem::take(&mut first) {
                Ok(answer(5.3, &[0]))
            } else {
                Ok("<html>Entre no Wi-Fi</html>".into())
            }
        });
        watcher.set(Some(city("A")), true);
        for _ in 0..4 {
            questions.recv_timeout(Duration::from_secs(5)).unwrap();
        }
        assert_eq!(temperature(&watcher), Some(5.3));
    }

    #[test]
    fn late_answer_for_another_city_is_dropped() {
        let dir = tempfile::tempdir().unwrap();
        let cache = dir.path().join("w.json");
        let (asked, questions) = mpsc::channel();
        let (reply, replies) = mpsc::channel();
        let watcher = Watcher::start(cache, move |city| {
            asked.send(city.name.clone()).unwrap();
            replies.recv().unwrap()
        });
        let question = || questions.recv_timeout(Duration::from_secs(5)).unwrap();
        watcher.set(Some(city("A")), true);
        assert_eq!(question(), "A");
        watcher.set(Some(city("B")), true);
        reply.send(Ok(answer(30., &[0]))).unwrap();
        assert_eq!(question(), "B");
        assert_eq!(watcher.latest().city, Some(city("B")));
        assert_eq!(temperature(&watcher), None);
        reply.send(Ok(answer(12., &[0]))).unwrap();
        until("no reading", || temperature(&watcher) == Some(12.));
    }

    #[test]
    fn dropping_the_watcher_does_not_wait_for_the_network() {
        let dir = tempfile::tempdir().unwrap();
        let (asked, questions) = mpsc::channel();
        let (release, blocked) = mpsc::channel::<()>();
        let watcher = Watcher::start(dir.path().join("w.json"), move |_| {
            asked.send(()).unwrap();
            let _ = blocked.recv();
            Err("sem rede".into())
        });
        watcher.set(Some(city("A")), true);
        questions.recv_timeout(Duration::from_secs(5)).unwrap();
        let started = Instant::now();
        drop(watcher);
        assert!(started.elapsed() < Duration::from_secs(1));
        drop(release);
    }

    /// Uses the internet: `cargo test --lib real_service -- --ignored --nocapture`.
    #[test]
    #[ignore = "usa a internet"]
    fn real_service_answers() {
        let found = search("São Francisco").unwrap();
        assert!(!found.is_empty());
        let springfield = search("Springfield").unwrap();
        let city = springfield.iter().find(|c| c.region == "Ilinóis, EUA");
        let now = usage::now();
        let report = Report::parse(&fetch(city.unwrap()).unwrap(), now).unwrap();
        println!("{report:#?}");
        assert_eq!((report.hours.len(), report.days.len()), (30, 4));
        assert!(report.rain(now).is_some() && report.today(now).is_some());
        assert_eq!(search("xqzwvkjh").unwrap(), []);
    }
}
