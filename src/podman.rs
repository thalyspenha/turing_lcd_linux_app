//! Reads the containers of the user's Podman. Only asks, never changes them.
use std::{
    collections::HashMap,
    io::{ErrorKind, Read},
    process::{Command, Stdio},
    sync::{Arc, Mutex, MutexGuard, PoisonError, mpsc},
    thread,
    time::{Duration, Instant},
};

use serde_json::Value;

/// Between two readings.
const PAUSE: Duration = Duration::from_secs(5);
/// How long one command may take.
const LIMIT: Duration = Duration::from_secs(5);
/// After this long without a good reading, the last one is no longer shown.
const EXPIRED: Duration = Duration::from_secs(30);

/// In the order of the screen: problems first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum State {
    /// Ended by itself, with this exit code.
    Crashed(i64),
    Unhealthy,
    Running,
    Stopped,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Container {
    pub id: String,
    pub name: String,
    pub state: State,
    /// Percentage of the whole computer. Needs two readings.
    pub cpu: Option<f64>,
    /// In bytes, only while running.
    pub memory: Option<u64>,
}

/// What a theme has to show.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Podman {
    /// The first reading has not ended yet.
    #[default]
    Waiting,
    /// There is no `podman` command.
    Missing,
    /// The command exists, but has not answered well for a while.
    Silent,
    Ready(Vec<Container>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Failure {
    Missing,
    Failed,
}

/// Remembers the CPU time of the last reading, because the percentage that Podman gives at once
/// is the average since the container started.
pub struct Reader {
    cores: usize,
    before: Option<(Instant, HashMap<String, u64>)>,
}

impl Reader {
    pub fn new(cores: usize) -> Self {
        Self {
            cores: cores.max(1),
            before: None,
        }
    }

    /// Normally `ask` runs `podman` with the arguments it gets.
    pub fn read(
        &mut self,
        ask: &mut dyn FnMut(&[&str]) -> Result<String, Failure>,
        now: Instant,
    ) -> Result<Vec<Container>, Failure> {
        let mut list = parse_list(&ask(&["ps", "--all", "--format", "json"])?)?;

        // The exit code alone does not tell a crash: `podman stop` may also end in 137.
        let ended: Vec<String> = list
            .iter()
            .filter(|c| matches!(c.state, State::Crashed(_)))
            .map(|c| c.id.clone())
            .collect();
        if !ended.is_empty() {
            let format = "{{.Id}} {{.State.StoppedByUser}} {{.State.OOMKilled}}";
            let mut args = vec!["inspect", "--type", "container", "--format", format];
            args.extend(ended.iter().map(String::as_str));
            let answer = ask(&args)?;
            for container in &mut list {
                let mut lines = answer.lines().map(|line| line.split_whitespace());
                let found = lines.find_map(|mut words| {
                    (words.next()? == container.id).then(|| (words.next(), words.next()))
                });
                if found == Some((Some("true"), Some("false"))) {
                    container.state = State::Stopped;
                }
            }
        }

        let mut times = HashMap::new();
        if list.iter().any(|c| is_running(c.state)) {
            let format = "{{.ContainerID}} {{.CPUNano}} {{.ContainerStats.MemUsage}}";
            let answer = ask(&["stats", "--no-stream", "--format", format])?;
            let mut memory = HashMap::new();
            for line in answer.lines() {
                let mut words = line.split_whitespace();
                if let (Some(id), Some(Ok(nanos)), Some(Ok(bytes))) = (
                    words.next(),
                    words.next().map(str::parse::<u64>),
                    words.next().map(str::parse::<u64>),
                ) {
                    times.insert(id.to_owned(), nanos);
                    memory.insert(id, bytes);
                }
            }
            for container in list.iter_mut().filter(|c| is_running(c.state)) {
                container.memory = memory.get(container.id.as_str()).copied();
                container.cpu = self.cpu(&container.id, &times, now);
            }
        }
        self.before = Some((now, times));

        list.sort_by(|a, b| (a.state, b.memory, &a.name).cmp(&(b.state, a.memory, &b.name)));
        Ok(list)
    }

    fn cpu(&self, id: &str, times: &HashMap<String, u64>, now: Instant) -> Option<f64> {
        let (at, before) = self.before.as_ref()?;
        let spent = now.duration_since(*at);
        if spent.is_zero() || spent > EXPIRED {
            return None;
        }
        // The count goes back when the container restarts.
        let nanos = times.get(id)?.checked_sub(*before.get(id)?)?;
        let share = nanos as f64 / spent.as_nanos() as f64 / self.cores as f64;
        Some((share * 100.0).min(100.0))
    }
}

fn is_running(state: State) -> bool {
    matches!(state, State::Running | State::Unhealthy)
}

/// Every exit with an error comes as a crash. Only `inspect` tells the ones the user stopped.
fn parse_list(answer: &str) -> Result<Vec<Container>, Failure> {
    let list: Vec<Value> = serde_json::from_str(answer).map_err(|_| Failure::Failed)?;
    list.iter()
        // They only hold the network of a pod.
        .filter(|item| item["IsInfra"] != true)
        .map(|item| {
            let id = item["Id"].as_str()?.to_owned();
            let code = item["ExitCode"].as_i64().unwrap_or(0);
            let status = item["Status"].as_str().unwrap_or("");
            let state = match item["State"].as_str()? {
                "running" if status.contains("(unhealthy)") => State::Unhealthy,
                "running" => State::Running,
                "exited" | "stopped" if code != 0 => State::Crashed(code),
                _ => State::Stopped,
            };
            let short = || id.chars().take(12).collect();
            Some(Container {
                name: item["Names"][0].as_str().map_or_else(short, str::to_owned),
                id,
                state,
                cpu: None,
                memory: None,
            })
        })
        .collect::<Option<_>>()
        .ok_or(Failure::Failed)
}

/// The last good reading and what may be said about it now.
struct Board {
    report: Option<(Instant, Vec<Container>)>,
    missing: bool,
    active: bool,
    since: Instant,
}

impl Board {
    fn new(now: Instant) -> Self {
        Self {
            report: None,
            missing: false,
            active: false,
            since: now,
        }
    }

    fn set(&mut self, active: bool, now: Instant) {
        if !active || self.active {
            self.active = active;
            return;
        }
        // Someone is looking again after a while without readings.
        self.active = true;
        self.since = now;
        self.report
            .take_if(|(at, _)| now.duration_since(*at) > EXPIRED);
    }

    fn publish(&mut self, read: Result<Vec<Container>, Failure>, now: Instant) {
        self.missing = read == Err(Failure::Missing);
        if let Ok(list) = read {
            self.report = Some((now, list));
        }
    }

    fn view(&self, now: Instant) -> Podman {
        let recent = |at: Instant| now.duration_since(at) <= EXPIRED;
        match &self.report {
            _ if self.missing => Podman::Missing,
            Some((at, list)) if recent(*at) => Podman::Ready(list.clone()),
            None if recent(self.since) => Podman::Waiting,
            _ => Podman::Silent,
        }
    }
}

/// Reads in its own thread, so drawing and sending never wait for Podman.
/// Dropping it does not wait either: the thread ends by itself after the current reading.
pub struct Watcher {
    board: Arc<Mutex<Board>>,
    wishes: mpsc::Sender<bool>,
}

impl Watcher {
    /// Nothing is read before `set`. Normally `ask` is the function of this module.
    pub fn start(ask: impl FnMut(&[&str]) -> Result<String, Failure> + Send + 'static) -> Self {
        Self::paced(PAUSE, ask)
    }

    fn paced(
        pause: Duration,
        mut ask: impl FnMut(&[&str]) -> Result<String, Failure> + Send + 'static,
    ) -> Self {
        let board = Arc::new(Mutex::new(Board::new(Instant::now())));
        let shared = board.clone();
        let (wishes, changes) = mpsc::channel();
        thread::spawn(move || {
            let mut reader = Reader::new(cores());
            let mut active = false;
            let mut next = Instant::now();
            loop {
                let change = if active {
                    changes.recv_timeout(next.saturating_duration_since(Instant::now()))
                } else {
                    changes
                        .recv()
                        .map_err(|_| mpsc::RecvTimeoutError::Disconnected)
                };
                match change {
                    Ok(wish) => active = wish,
                    Err(mpsc::RecvTimeoutError::Disconnected) => return,
                    Err(mpsc::RecvTimeoutError::Timeout) => {
                        let start = Instant::now();
                        let read = reader.read(&mut ask, start);
                        lock(&shared).publish(read, Instant::now());
                        next = start + pause;
                    }
                }
            }
        });
        Self { board, wishes }
    }

    /// Whether someone is looking at the containers.
    pub fn set(&self, active: bool) {
        lock(&self.board).set(active, Instant::now());
        let _ = self.wishes.send(active);
    }

    pub fn latest(&self) -> Podman {
        lock(&self.board).view(Instant::now())
    }
}

fn lock(board: &Mutex<Board>) -> MutexGuard<'_, Board> {
    board.lock().unwrap_or_else(PoisonError::into_inner)
}

fn cores() -> usize {
    thread::available_parallelism().map_or(1, usize::from)
}

/// Two readings one second apart, for the commands that draw a single image.
pub fn read() -> Podman {
    let mut reader = Reader::new(cores());
    let mut last = reader.read(&mut ask, Instant::now());
    if last
        .as_ref()
        .is_ok_and(|list| list.iter().any(|c| is_running(c.state)))
    {
        thread::sleep(Duration::from_secs(1));
        last = reader.read(&mut ask, Instant::now());
    }
    match last {
        Ok(list) => Podman::Ready(list),
        Err(Failure::Missing) => Podman::Missing,
        Err(Failure::Failed) => Podman::Silent,
    }
}

/// Runs `podman` with these arguments.
pub fn ask(args: &[&str]) -> Result<String, Failure> {
    run("podman", args, LIMIT)
}

/// Runs a command and returns what it printed, or kills it when the time is over.
fn run(program: &str, args: &[&str], limit: Duration) -> Result<String, Failure> {
    let deadline = Instant::now() + limit;
    let mut child = Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|error| match error.kind() {
            ErrorKind::NotFound => Failure::Missing,
            _ => Failure::Failed,
        })?;
    // Another thread empties the pipe, because reading has no time limit.
    let (sender, output) = mpsc::channel();
    if let Some(mut pipe) = child.stdout.take() {
        thread::spawn(move || {
            let mut text = String::new();
            if pipe.read_to_string(&mut text).is_ok() {
                let _ = sender.send(text);
            }
        });
    }
    let text = output.recv_timeout(limit);
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break Some(status),
            Ok(None) if Instant::now() < deadline => thread::sleep(Duration::from_millis(5)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                break None;
            }
        }
    };
    match (text, status) {
        (Ok(text), Some(status)) if status.success() => Ok(text),
        _ => Err(Failure::Failed),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    // Fields and values as Podman 6.2.1 answers.
    const LIST: &str = r#"[
        {"Id":"c1","Names":["criado"],"State":"created","Status":"Created","ExitCode":0,"IsInfra":false},
        {"Id":"p1","Names":["pausado"],"State":"paused","Status":"Paused (healthy)","ExitCode":0,"IsInfra":false},
        {"Id":"r1","Names":["leve"],"State":"running","Status":"Up 2 seconds","ExitCode":0,"IsInfra":false},
        {"Id":"r2","Names":["pesado"],"State":"running","Status":"Up 2 seconds (healthy)","ExitCode":0,"IsInfra":false},
        {"Id":"u1","Names":["doente"],"State":"running","Status":"Up 2 seconds (unhealthy)","ExitCode":0,"IsInfra":false},
        {"Id":"i1","Names":["abc-infra"],"State":"running","Status":"Up 2 seconds","ExitCode":0,"IsInfra":true},
        {"Id":"e0","Names":["terminou"],"State":"exited","Status":"Exited (0) 2 seconds ago","ExitCode":0,"IsInfra":false},
        {"Id":"e1","Names":["caiu"],"State":"exited","Status":"Exited (3) 2 seconds ago","ExitCode":3,"IsInfra":false},
        {"Id":"e2","Names":["parei"],"State":"exited","Status":"Exited (137) 2 seconds ago","ExitCode":137,"IsInfra":false},
        {"Id":"e3","Names":["sem-memoria"],"State":"exited","Status":"Exited (137) 2 seconds ago","ExitCode":137,"IsInfra":false}
    ]"#;
    const STATS: &str = "r1 1000000000 286720\nr2 5000000000 90000000\nu1 0 1000\ni1 0 1000\n";
    const ENDS: &str = "e1 false false\ne2 true false\ne3 false true\n";

    fn answer(args: &[&str]) -> Result<String, Failure> {
        Ok(match args[0] {
            "ps" => LIST,
            "stats" => STATS,
            "inspect" => {
                assert!(args.ends_with(&["e1", "e2", "e3"]), "{args:?}");
                ENDS
            }
            _ => panic!("comando inesperado: {args:?}"),
        }
        .to_owned())
    }

    /// One running container, with this CPU time in nanoseconds.
    fn single(nanos: u64) -> impl FnMut(&[&str]) -> Result<String, Failure> {
        move |args| {
            Ok(match args[0] {
                "ps" => r#"[{"Id":"a","Names":["a"],"State":"running","Status":"Up"}]"#.to_owned(),
                _ => format!("a {nanos} 1024\n"),
            })
        }
    }

    #[test]
    fn containers_come_with_problems_first() {
        let list = Reader::new(4).read(&mut answer, Instant::now()).unwrap();
        let seen: Vec<_> = list.iter().map(|c| (c.name.as_str(), c.state)).collect();
        assert_eq!(
            seen,
            [
                ("caiu", State::Crashed(3)),
                ("sem-memoria", State::Crashed(137)),
                ("doente", State::Unhealthy),
                ("pesado", State::Running),
                ("leve", State::Running),
                ("criado", State::Stopped),
                ("parei", State::Stopped),
                ("pausado", State::Stopped),
                ("terminou", State::Stopped),
            ]
        );
        assert_eq!(list[3].memory, Some(90_000_000));
        assert_eq!(list[0].memory, None);
    }

    #[test]
    fn cpu_is_the_difference_between_two_readings() {
        let (mut reader, start) = (Reader::new(4), Instant::now());
        let mut cpu = |nanos, seconds| {
            let at = start + Duration::from_secs(seconds);
            reader.read(&mut single(nanos), at).unwrap()[0].cpu
        };
        assert_eq!(cpu(100_000_000_000, 0), None);
        // Two of the four cores for five seconds.
        assert_eq!(cpu(110_000_000_000, 5), Some(50.0));
        // Restarted: the count began again.
        assert_eq!(cpu(1_000_000_000, 10), None);
        assert_eq!(cpu(1_000_000_000, 15), Some(0.0));
        // Too long ago to say anything about now.
        assert_eq!(cpu(9_000_000_000, 100), None);
    }

    #[test]
    fn nothing_running_asks_only_for_the_list() {
        let mut ask = |args: &[&str]| {
            assert_eq!(args[0], "ps");
            Ok("[]".to_owned())
        };
        assert_eq!(Reader::new(4).read(&mut ask, Instant::now()), Ok(vec![]));
    }

    #[test]
    fn bad_answers_are_failures() {
        for bad in ["", "Error: x", "{}", "[{}]"] {
            let mut ask = |_: &[&str]| Ok(bad.to_owned());
            let read = Reader::new(4).read(&mut ask, Instant::now());
            assert_eq!(read, Err(Failure::Failed), "{bad}");
        }
    }

    #[test]
    fn old_readings_are_not_shown_as_current() {
        let start = Instant::now();
        let after = |seconds| start + Duration::from_secs(seconds);
        let mut board = Board::new(start);
        assert_eq!(board.view(after(30)), Podman::Waiting);
        assert_eq!(board.view(after(31)), Podman::Silent);
        board.publish(Ok(vec![]), after(40));
        board.publish(Err(Failure::Failed), after(45));
        assert_eq!(board.view(after(70)), Podman::Ready(vec![]));
        assert_eq!(board.view(after(71)), Podman::Silent);
        // Someone is looking again: wait for the reading before complaining.
        board.set(true, after(100));
        assert_eq!(board.view(after(101)), Podman::Waiting);
        // Saying it again does not start the wait again.
        board.set(true, after(125));
        assert_eq!(board.view(after(131)), Podman::Silent);
        board.publish(Err(Failure::Missing), after(132));
        assert_eq!(board.view(after(132)), Podman::Missing);
        board.publish(Ok(vec![]), after(137));
        assert_eq!(board.view(after(137)), Podman::Ready(vec![]));
    }

    fn until(done: impl Fn() -> bool) {
        let start = Instant::now();
        while !done() {
            assert!(start.elapsed() < Duration::from_secs(5), "demorou demais");
            thread::sleep(Duration::from_millis(2));
        }
    }

    #[test]
    fn watcher_asks_only_while_active() {
        let count = Arc::new(AtomicUsize::new(0));
        let (asked, mut one) = (count.clone(), single(0));
        let watcher = Watcher::paced(Duration::from_millis(5), move |args: &[&str]| {
            asked.fetch_add(1, Ordering::SeqCst);
            one(args)
        });
        thread::sleep(Duration::from_millis(40));
        assert_eq!(count.load(Ordering::SeqCst), 0);
        watcher.set(true);
        until(|| matches!(watcher.latest(), Podman::Ready(list) if list.len() == 1));
        until(|| count.load(Ordering::SeqCst) > 6);
        watcher.set(false);
        // A reading may be under way, so wait for it before counting.
        thread::sleep(Duration::from_millis(60));
        let stopped = count.load(Ordering::SeqCst);
        thread::sleep(Duration::from_millis(60));
        assert_eq!(count.load(Ordering::SeqCst), stopped);
    }

    #[test]
    fn dropping_the_watcher_does_not_wait_for_podman() {
        let (started, begun) = mpsc::channel();
        let watcher = Watcher::paced(PAUSE, move |_: &[&str]| {
            let _ = started.send(());
            thread::sleep(Duration::from_secs(3));
            Err(Failure::Failed)
        });
        watcher.set(true);
        begun.recv_timeout(Duration::from_secs(2)).unwrap();
        let start = Instant::now();
        drop(watcher);
        assert!(start.elapsed() < Duration::from_secs(1));
    }

    #[test]
    fn slow_missing_and_failing_commands_are_told_apart() {
        let start = Instant::now();
        let limit = Duration::from_millis(100);
        assert_eq!(run("sleep", &["20"], limit), Err(Failure::Failed));
        // Closes the output but keeps running.
        let closed = ["-c", "exec >&-; exec sleep 20"];
        assert_eq!(run("sh", &closed, limit), Err(Failure::Failed));
        assert!(start.elapsed() < Duration::from_secs(3));
        assert_eq!(run("turing-nao-existe", &[], LIMIT), Err(Failure::Missing));
        assert_eq!(run("false", &[], LIMIT), Err(Failure::Failed));
        // More than fits in a pipe.
        let long = run(
            "sh",
            &["-c", "head -c 300000 /dev/zero | tr '\\0' a"],
            LIMIT,
        );
        assert_eq!(long.map(|text| text.len()), Ok(300_000));
    }

    #[test]
    #[ignore = "usa o Podman do computador, só para leitura"]
    fn real_podman_answers() {
        let podman = read();
        println!("{podman:#?}");
        assert!(matches!(podman, Podman::Ready(_)));
    }
}
