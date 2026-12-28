//! How much of Claude and Codex was used, from the records both keep on this computer.

use nix::libc;
use serde_json::Value;
use std::{
    collections::{HashMap, HashSet},
    env, fs,
    io::{self, BufRead, BufReader, Seek, SeekFrom},
    path::{Path, PathBuf},
    sync::{Arc, Mutex, PoisonError, mpsc},
    thread,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

const DAY: i64 = 24 * 60 * 60;
const STALE: i64 = 60 * 60;
const PAUSE: Duration = Duration::from_secs(10);

/// One usage window, with times in seconds since the Unix epoch.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Limit {
    pub used: u64,
    pub resets_at: i64,
}

impl Limit {
    pub fn used_at(&self, now: i64) -> u64 {
        self.returns_at(now).map_or(0, |_| self.used)
    }

    /// When the window renews, unless that already happened.
    pub fn returns_at(&self, now: i64) -> Option<i64> {
        (now < self.resets_at).then_some(self.resets_at)
    }

    pub(crate) fn parse(window: &Value, used: &str) -> Option<Self> {
        Some(Self {
            used: window[used].as_f64()?.clamp(0., 100.).round() as u64,
            resets_at: window["resets_at"].as_f64()? as i64,
        })
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Account {
    pub five_hours: Option<Limit>,
    pub week: Option<Limit>,
    /// When the limits were recorded.
    pub read_at: Option<i64>,
    /// Input, output and cache writes since local midnight. Cache reads are left out.
    pub today: u64,
}

impl Account {
    pub fn is_stale(&self, now: i64) -> bool {
        self.read_at.is_some_and(|at| now - at > STALE)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Usage {
    pub claude: Account,
    pub codex: Account,
}

#[derive(Clone)]
pub struct Folders {
    /// Claude Code's folder, `~/.claude`.
    pub claude: PathBuf,
    /// Codex's folder, `~/.codex`.
    pub codex: PathBuf,
    /// Where Turing keeps the limits that Claude Code hands to its status line.
    pub limits: PathBuf,
}

impl Folders {
    pub fn from_env() -> Option<Self> {
        let path = |name: &str| {
            env::var_os(name)
                .map(PathBuf::from)
                .filter(|path| path.is_absolute())
        };
        let home = path("HOME")?;
        Some(Self {
            claude: path("CLAUDE_CONFIG_DIR").unwrap_or_else(|| home.join(".claude")),
            codex: path("CODEX_HOME").unwrap_or_else(|| home.join(".codex")),
            limits: path("XDG_STATE_HOME")
                .unwrap_or_else(|| home.join(".local/state"))
                .join("turing/claude.json"),
        })
    }
}

/// A record file that only grows. Each reading continues where the last one stopped.
#[derive(Default)]
struct Log {
    offset: u64,
    /// Codex only: the session's running total and how much of it is from today.
    total: u64,
    today: u64,
}

impl Log {
    /// Hands over the complete lines written since the last reading. A line still being
    /// written has no line break yet and stays for the next one.
    fn read(&mut self, path: &Path, mut line: impl FnMut(&mut Self, &str)) -> io::Result<()> {
        let mut file = fs::File::open(path)?;
        let size = file.metadata()?.len();
        if size < self.offset {
            *self = Self::default();
        }
        if size == self.offset {
            return Ok(());
        }
        file.seek(SeekFrom::Start(self.offset))?;
        let mut reader = BufReader::new(file);
        let mut bytes = Vec::new();
        loop {
            bytes.clear();
            let read = reader.read_until(b'\n', &mut bytes)?;
            if bytes.last() != Some(&b'\n') {
                return Ok(());
            }
            self.offset += read as u64;
            line(self, &String::from_utf8_lossy(&bytes));
        }
    }
}

/// Adds up the records. Keeps what it already read, so repeated readings are cheap.
pub struct Reader {
    folders: Folders,
    midnight: i64,
    logs: HashMap<PathBuf, Log>,
    /// Today's Claude answers by id, because one answer takes several lines.
    answers: HashMap<String, (i64, u64)>,
    codex: Account,
}

impl Reader {
    pub fn new(folders: Folders) -> Self {
        Self {
            folders,
            midnight: 0,
            logs: HashMap::new(),
            answers: HashMap::new(),
            codex: Account::default(),
        }
    }

    pub fn read(&mut self, now: i64) -> Usage {
        let midnight = midnight(now);
        if midnight != self.midnight {
            self.midnight = midnight;
            self.answers.retain(|_, (at, _)| *at >= midnight);
            self.logs.values_mut().for_each(|log| log.today = 0);
        }
        let mut seen = HashSet::new();
        self.read_claude(&mut seen);
        self.read_codex(now, &mut seen);
        self.logs.retain(|path, _| seen.contains(path));

        let mut claude = saved_limits(&self.folders.limits).unwrap_or_default();
        claude.today = self.answers.values().map(|(_, tokens)| tokens).sum();
        let mut codex = self.codex.clone();
        codex.today = self
            .logs
            .iter()
            .filter(|(path, _)| path.starts_with(&self.folders.codex))
            .map(|(_, log)| log.today)
            .sum();
        Usage { claude, codex }
    }

    fn read_claude(&mut self, seen: &mut HashSet<PathBuf>) {
        for path in records(&self.folders.claude.join("projects"), self.midnight) {
            let log = self.logs.entry(path.clone()).or_default();
            // A file that disappears or cannot be read now is tried again next time.
            let _ = log.read(&path, |_, line| {
                if !line.contains("\"usage\"") {
                    return;
                }
                let Some((at, id, tokens)) = claude_answer(line) else {
                    return;
                };
                if at >= self.midnight {
                    let answer = self.answers.entry(id).or_insert((at, 0));
                    answer.1 = answer.1.max(tokens);
                }
            });
            seen.insert(path);
        }
    }

    fn read_codex(&mut self, now: i64, seen: &mut HashSet<PathBuf>) {
        // Limits last up to a week, so older sessions have nothing left to say.
        for path in records(&self.folders.codex.join("sessions"), now - 8 * DAY) {
            let log = self.logs.entry(path.clone()).or_default();
            let _ = log.read(&path, |log, line| {
                if !line.contains("\"token_count\"") {
                    return;
                }
                let Ok(event) = serde_json::from_str::<Value>(line) else {
                    return;
                };
                let payload = &event["payload"];
                let Some(at) = event["timestamp"].as_str().and_then(epoch) else {
                    return;
                };
                if payload["type"] != "token_count" {
                    return;
                }
                if let Some(total) = codex_total(&payload["info"]["total_token_usage"]) {
                    if at >= self.midnight {
                        // A smaller total means that the session started counting again.
                        log.today += total.checked_sub(log.total).unwrap_or(total);
                    }
                    log.total = total;
                }
                let limits = &payload["rate_limits"];
                if limits["limit_id"] == "codex" && self.codex.read_at.is_none_or(|last| at >= last)
                {
                    let window = |minutes: u64| {
                        [&limits["primary"], &limits["secondary"]]
                            .into_iter()
                            .find(|window| window["window_minutes"] == minutes)
                            .and_then(|window| Limit::parse(window, "used_percent"))
                    };
                    let (five_hours, week) = (window(300), window(10080));
                    if five_hours.is_some() || week.is_some() {
                        self.codex.five_hours = five_hours;
                        self.codex.week = week;
                        self.codex.read_at = Some(at);
                    }
                }
            });
            seen.insert(path);
        }
    }
}

/// Reads the usage in its own thread, so drawing and sending never wait for the files.
pub struct Watcher {
    latest: Arc<Mutex<Option<Usage>>>,
    stop: Option<mpsc::Sender<()>>,
    thread: Option<thread::JoinHandle<()>>,
}

impl Watcher {
    pub fn start(folders: Folders) -> Self {
        let latest = Arc::new(Mutex::new(None));
        let shared = latest.clone();
        let (stop, stopped) = mpsc::channel();
        let thread = thread::spawn(move || {
            let mut reader = Reader::new(folders);
            loop {
                let usage = reader.read(now());
                *shared.lock().unwrap_or_else(PoisonError::into_inner) = Some(usage);
                if stopped.recv_timeout(PAUSE) != Err(mpsc::RecvTimeoutError::Timeout) {
                    return;
                }
            }
        });
        Self {
            latest,
            stop: Some(stop),
            thread: Some(thread),
        }
    }

    /// The last finished reading, or nothing until the first one ends.
    pub fn latest(&self) -> Option<Usage> {
        self.latest
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

impl Drop for Watcher {
    fn drop(&mut self) {
        self.stop.take();
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

pub fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |time| time.as_secs() as i64)
}

pub(crate) fn saved_limits(path: &Path) -> Option<Account> {
    let saved: Value = serde_json::from_slice(&fs::read(path).ok()?).ok()?;
    Some(Account {
        five_hours: Limit::parse(&saved["five_hour"], "used_percentage"),
        week: Limit::parse(&saved["seven_day"], "used_percentage"),
        read_at: saved["read_at"].as_i64(),
        today: 0,
    })
}

fn claude_answer(line: &str) -> Option<(i64, String, u64)> {
    let record: Value = serde_json::from_str(line).ok()?;
    let message = &record["message"];
    let usage = message["usage"].as_object()?;
    let count = |name: &str| usage.get(name).and_then(Value::as_u64).unwrap_or(0);
    Some((
        epoch(record["timestamp"].as_str()?)?,
        message["id"].as_str()?.to_owned(),
        count("input_tokens") + count("output_tokens") + count("cache_creation_input_tokens"),
    ))
}

/// Codex counts cached input inside the input.
fn codex_total(usage: &Value) -> Option<u64> {
    let cached = usage["cached_input_tokens"].as_u64().unwrap_or(0);
    let input = usage["input_tokens"].as_u64()?.saturating_sub(cached);
    Some(input + usage["output_tokens"].as_u64()?)
}

/// The `.jsonl` files under a folder that changed at or after `since`.
fn records(folder: &Path, since: i64) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let mut folders = vec![folder.to_owned()];
    while let Some(folder) = folders.pop() {
        for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
            let path = entry.path();
            // Links are not followed, so a loop of folders cannot trap the search.
            let Ok(data) = entry.metadata() else { continue };
            if data.is_dir() {
                folders.push(path);
            } else if data.is_file()
                && path.extension().is_some_and(|end| end == "jsonl")
                && data
                    .modified()
                    .ok()
                    .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
                    .is_some_and(|time| time.as_secs() as i64 >= since)
            {
                found.push(path);
            }
        }
    }
    found
}

/// Reads times like `2026-12-22T18:34:12.052Z`, the only format in both records.
fn epoch(text: &str) -> Option<i64> {
    let (date, time) = text.strip_suffix('Z')?.split_once('T')?;
    let numbers = |text: &str, separator| {
        let parts = text.split(separator).map(str::parse);
        <[i64; 3]>::try_from(parts.collect::<Result<Vec<i64>, _>>().ok()?).ok()
    };
    let [year, month, day] = numbers(date, '-')?;
    let [hour, minute, second] = numbers(time.split('.').next()?, ':')?;
    // Days since 1970, counting years from March so that the leap day comes last.
    let (year, month) = if month > 2 {
        (year, month - 3)
    } else {
        (year - 1, month + 9)
    };
    let days = year * 365 + year.div_euclid(4) - year.div_euclid(100)
        + year.div_euclid(400)
        + (month * 153 + 2) / 5
        + day
        - 719_469;
    Some(days * DAY + hour * 3600 + minute * 60 + second)
}

fn local(at: i64) -> Option<libc::tm> {
    let mut local = std::mem::MaybeUninit::uninit();
    // localtime_r writes a complete tm to our buffer on success.
    unsafe { (!libc::localtime_r(&at, local.as_mut_ptr()).is_null()).then(|| local.assume_init()) }
}

/// The start of the local day.
fn midnight(now: i64) -> i64 {
    let Some(mut day) = local(now) else {
        return now - now.rem_euclid(DAY);
    };
    (day.tm_hour, day.tm_min, day.tm_sec) = (0, 0, 0);
    // Daylight saving can differ between midnight and now.
    day.tm_isdst = -1;
    unsafe { libc::mktime(&mut day) }
}

/// The local date, like `22 dez`.
pub fn date(at: i64) -> String {
    const MONTHS: [&str; 12] = [
        "jan", "fev", "mar", "abr", "mai", "jun", "jul", "ago", "set", "out", "nov", "dez",
    ];
    local(at).map_or_else(String::new, |day| {
        format!("{} {}", day.tm_mday, MONTHS[day.tm_mon as usize])
    })
}

/// The local date in full, like `22/12/2026`.
pub fn full_date(at: i64) -> String {
    local(at).map_or_else(String::new, |day| {
        let (month, year) = (day.tm_mon + 1, day.tm_year + 1900);
        format!("{:02}/{month:02}/{year}", day.tm_mday)
    })
}

/// The local day of the week and time, like `sex 09:00`.
pub fn day_time(at: i64) -> String {
    const DAYS: [&str; 7] = ["dom", "seg", "ter", "qua", "qui", "sex", "sáb"];
    local(at).map_or_else(String::new, |t| {
        format!("{} {}", DAYS[t.tm_wday as usize], time(at))
    })
}

/// The local time, like `18:00`.
pub fn time(at: i64) -> String {
    local(at).map_or_else(String::new, |t| format!("{:02}:{:02}", t.tm_hour, t.tm_min))
}

/// The local day of the week, like `Seg`.
pub fn day_name(at: i64) -> &'static str {
    const DAYS: [&str; 7] = ["Dom", "Seg", "Ter", "Qua", "Qui", "Sex", "Sáb"];
    local(at).map_or("", |day| DAYS[day.tm_wday as usize])
}

/// The local date in words, like `Segunda, 28 de dezembro`.
pub fn long_date(at: i64) -> String {
    const DAYS: [&str; 7] = [
        "Domingo", "Segunda", "Terça", "Quarta", "Quinta", "Sexta", "Sábado",
    ];
    const MONTHS: [&str; 12] = [
        "janeiro",
        "fevereiro",
        "março",
        "abril",
        "maio",
        "junho",
        "julho",
        "agosto",
        "setembro",
        "outubro",
        "novembro",
        "dezembro",
    ];
    local(at).map_or_else(String::new, |day| {
        let (name, month) = (DAYS[day.tm_wday as usize], MONTHS[day.tm_mon as usize]);
        format!("{name}, {} de {month}", day.tm_mday)
    })
}

/// The local hour, like `18h`.
pub fn hour(at: i64) -> String {
    local(at).map_or_else(String::new, |t| format!("{:02}h", t.tm_hour))
}

/// Tokens in few characters: `999`, `312 mil`, `2,2 mi`.
pub fn short_tokens(tokens: u64) -> String {
    match tokens {
        0..1000 => tokens.to_string(),
        // Half a thousand rounds up, and a full million must not read as 1000 mil.
        1000..999_500 => format!("{} mil", (tokens + 500) / 1000),
        _ => format!("{:.1} mi", tokens as f64 / 1e6).replace('.', ","),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    // 2026-12-22 12:00 UTC. The offsets below stay on the right local day from UTC-10 to UTC+10.
    const NOON: i64 = 1_797_940_800;

    struct Home {
        _root: tempfile::TempDir,
        folders: Folders,
    }

    impl Home {
        fn new() -> Self {
            let root = tempfile::tempdir().unwrap();
            let folders = Folders {
                claude: root.path().join("claude"),
                codex: root.path().join("codex"),
                limits: root.path().join("claude.json"),
            };
            Self {
                _root: root,
                folders,
            }
        }

        fn claude(&self, text: &str) {
            append(&self.folders.claude.join("projects/p/a.jsonl"), text);
        }

        fn codex(&self, name: &str, text: &str) {
            append(
                &self.folders.codex.join("sessions/2026/12/22").join(name),
                text,
            );
        }

        fn read(&self, now: i64) -> Usage {
            Reader::new(self.folders.clone()).read(now)
        }
    }

    fn append(path: &Path, text: &str) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        let mut file = fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(path)
            .unwrap();
        file.write_all(text.as_bytes()).unwrap();
        // The records are dated 2026, so the file must not look older than them.
        file.set_modified(UNIX_EPOCH + Duration::from_secs(NOON as u64))
            .unwrap();
    }

    fn answer(at: &str, id: &str, output: u64) -> String {
        format!(
            r#"{{"type":"assistant","timestamp":"{at}","message":{{"id":"{id}","usage":{{"input_tokens":2,"cache_creation_input_tokens":100,"cache_read_input_tokens":50000,"output_tokens":{output}}}}}}}"#
        ) + "\n"
    }

    fn count(at: &str, input: u64, cached: u64, output: u64, five_hours: u64) -> String {
        let (soon, later) = (NOON + 3600, NOON + 3 * DAY);
        format!(
            r#"{{"timestamp":"{at}","type":"event_msg","payload":{{"type":"token_count","info":{{"total_token_usage":{{"input_tokens":{input},"cached_input_tokens":{cached},"output_tokens":{output}}}}},"rate_limits":{{"limit_id":"codex","primary":{{"used_percent":{five_hours}.0,"window_minutes":300,"resets_at":{soon}}},"secondary":{{"used_percent":38.0,"window_minutes":10080,"resets_at":{later}}}}}}}}}"#
        ) + "\n"
    }

    #[test]
    fn dates_are_written_for_a_newspaper() {
        // Noon in UTC is the same day from UTC-10 to UTC+10.
        assert_eq!(long_date(NOON), "Terça, 22 de dezembro");
        assert_eq!(day_name(NOON + 5 * DAY), "Dom");
        assert_eq!(hour(NOON), format!("{}h", &time(NOON)[..2]));
    }

    #[test]
    fn timestamps_are_read_as_utc() {
        assert_eq!(epoch("2026-12-22T12:00:00.052Z"), Some(NOON));
        assert_eq!(epoch("2024-02-29T00:00:01Z"), Some(1_709_164_801));
        assert_eq!(epoch("ontem"), None);
        assert_eq!(epoch("2026-12-22T12:00:00-03:00"), None);
    }

    #[test]
    fn claude_counts_each_answer_once() {
        let home = Home::new();
        home.claude(&answer("2026-12-20T12:00:00Z", "old", 9999));
        home.claude(&answer("2026-12-22T11:00:00Z", "a", 1));
        home.claude(&answer("2026-12-22T11:00:01Z", "a", 40));
        home.claude("isto não é JSON \"usage\"\n");
        home.claude(&answer("2026-12-22T11:30:00Z", "b", 7));
        // The same answer can also be copied to another session.
        append(
            &home.folders.claude.join("projects/p/s/subagents/b.jsonl"),
            &answer("2026-12-22T11:30:00Z", "b", 7),
        );
        assert_eq!(home.read(NOON).claude.today, (102 + 40) + (102 + 7));
    }

    #[test]
    fn codex_adds_what_grew_today() {
        let home = Home::new();
        home.codex("a.jsonl", &count("2026-12-20T12:00:00Z", 1000, 800, 50, 10));
        home.codex("a.jsonl", &count("2026-12-22T11:00:00Z", 1500, 900, 80, 20));
        home.codex("a.jsonl", &count("2026-12-22T11:00:00Z", 1500, 900, 80, 20));
        home.codex("b.jsonl", &count("2026-12-22T11:10:00Z", 30, 10, 5, 21));
        assert_eq!(home.read(NOON).codex.today, (680 - 250) + 25);
    }

    #[test]
    fn codex_uses_the_newest_limits() {
        let home = Home::new();
        home.codex("b.jsonl", &count("2026-12-22T11:00:00Z", 1, 0, 1, 57));
        home.codex("a.jsonl", &count("2026-12-22T10:00:00Z", 1, 0, 1, 12));
        let other = count("2026-12-22T11:30:00Z", 1, 0, 1, 99)
            .replace(r#""limit_id":"codex""#, r#""limit_id":"outro""#);
        home.codex("c.jsonl", &other);
        let codex = home.read(NOON).codex;
        assert_eq!(codex.five_hours.unwrap().used, 57);
        assert_eq!(codex.week.unwrap().used, 38);
        assert_eq!(codex.read_at, Some(NOON - 3600));
    }

    #[test]
    fn claude_limits_come_from_the_status_file() {
        let home = Home::new();
        let text = format!(
            r#"{{"read_at":{NOON},"five_hour":{{"used_percentage":67.6,"resets_at":{}}}}}"#,
            NOON + 60
        );
        fs::write(&home.folders.limits, text).unwrap();
        let claude = home.read(NOON).claude;
        assert_eq!(claude.five_hours.as_ref().unwrap().used, 68);
        assert_eq!(claude.week, None);
        assert!(!claude.is_stale(NOON + 3600));
        assert!(claude.is_stale(NOON + 3601));
    }

    #[test]
    fn half_written_line_waits_for_its_end() {
        let home = Home::new();
        let mut reader = Reader::new(home.folders.clone());
        let line = answer("2026-12-22T11:00:00Z", "a", 40);
        let (start, end) = line.split_at(120);
        home.claude(start);
        assert_eq!(reader.read(NOON).claude.today, 0);
        home.claude(end);
        assert_eq!(reader.read(NOON).claude.today, 142);
        assert_eq!(reader.read(NOON).claude.today, 142);
        let next = count("2026-12-22T11:00:00Z", 10, 0, 5, 20);
        home.codex("a.jsonl", &next[..60]);
        assert_eq!(reader.read(NOON).codex.today, 0);
        home.codex("a.jsonl", &next[60..]);
        assert_eq!(reader.read(NOON).codex.today, 15);
        assert_eq!(reader.read(NOON).codex.today, 15);
    }

    #[test]
    fn midnight_restarts_the_day() {
        let home = Home::new();
        let mut reader = Reader::new(home.folders.clone());
        home.claude(&answer("2026-12-22T11:00:00Z", "a", 40));
        home.codex("a.jsonl", &count("2026-12-22T11:00:00Z", 10, 0, 5, 20));
        let today = reader.read(NOON);
        assert_eq!((today.claude.today, today.codex.today), (142, 15));
        let tomorrow = reader.read(NOON + DAY);
        assert_eq!((tomorrow.claude.today, tomorrow.codex.today), (0, 0));
        home.codex("a.jsonl", &count("2026-12-23T11:00:00Z", 30, 0, 5, 20));
        assert_eq!(reader.read(NOON + DAY).codex.today, 20);
    }

    #[test]
    fn missing_folders_give_empty_accounts() {
        assert_eq!(Home::new().read(NOON), Usage::default());
    }

    #[test]
    fn limit_resets_when_its_time_passes() {
        let limit = Limit {
            used: 94,
            resets_at: NOON,
        };
        assert_eq!(limit.used_at(NOON - 1), 94);
        assert_eq!(limit.returns_at(NOON - 1), Some(NOON));
        assert_eq!(limit.used_at(NOON), 0);
        assert_eq!(limit.returns_at(NOON), None);
    }

    #[test]
    fn numbers_and_dates_are_short() {
        for (tokens, text) in [
            (0, "0"),
            (999, "999"),
            (1000, "1 mil"),
            (312_480, "312 mil"),
            (999_499, "999 mil"),
            (999_999, "1,0 mi"),
            (2_220_187, "2,2 mi"),
            (12_340_000, "12,3 mi"),
        ] {
            assert_eq!(short_tokens(tokens), text);
        }
        assert_eq!(date(NOON), "22 dez");
        assert_eq!(full_date(NOON), "22/12/2026");
        assert_eq!(day_time(midnight(NOON)), "ter 00:00");
        // The hour depends on the time zone, but the clock always moves with the time.
        let (start, later) = (
            time(midnight(NOON)),
            time(midnight(NOON) + 14 * 3600 + 5 * 60),
        );
        assert_eq!((start.as_str(), later.as_str()), ("00:00", "14:05"));
    }

    #[test]
    fn watcher_reads_by_itself_and_stops_when_dropped() {
        let home = Home::new();
        let text = r#"{"read_at":5,"seven_day":{"used_percentage":41,"resets_at":9}}"#;
        fs::write(&home.folders.limits, text).unwrap();
        let watcher = Watcher::start(home.folders.clone());
        let start = std::time::Instant::now();
        while watcher
            .latest()
            .is_none_or(|usage| usage.claude.week.is_none())
        {
            assert!(start.elapsed() < Duration::from_secs(5));
            thread::sleep(Duration::from_millis(10));
        }
        let latest = Arc::downgrade(&watcher.latest);
        drop(watcher);
        assert!(latest.upgrade().is_none());
    }
}
