use nix::libc;
use std::{fs, io, path::Path};

#[derive(Clone)]
pub struct Stats {
    pub clock: String,
    pub uptime: String,
    pub cpu: Option<u64>,
    pub gpu: Option<u64>,
    pub ram: u64,
    pub memory: String,
    pub cpu_temp: String,
    pub gpu_temp: String,
    /// All the memory of the computer, in bytes.
    pub memory_total: u64,
}

pub struct Cpu {
    total: u64,
    idle: u64,
}

impl Cpu {
    fn parse(line: &str) -> Option<Self> {
        // Guest and guest_nice are already counted in user and nice.
        let ticks = line
            .split_whitespace()
            .skip(1)
            .take(8)
            .map(str::parse::<u64>)
            .collect::<Result<Vec<_>, _>>()
            .ok()?;
        Some(Self {
            total: ticks.iter().sum(),
            idle: ticks.get(3)? + ticks.get(4)?,
        })
    }

    pub fn read() -> io::Result<Self> {
        Self::parse(&fs::read_to_string("/proc/stat")?)
            .ok_or_else(|| io::Error::other("CPU indisponível"))
    }

    fn usage(&self, prev: &Self) -> Option<u64> {
        let total = self.total.checked_sub(prev.total)?;
        let idle = self.idle.saturating_sub(prev.idle);
        (total.saturating_sub(idle) * 100).checked_div(total)
    }
}

fn sensor(hwmon: &Path, name: &str) -> Option<std::path::PathBuf> {
    fs::read_dir(hwmon)
        .ok()?
        .flatten()
        .map(|d| d.path())
        .find(|p| fs::read_to_string(p.join("name")).is_ok_and(|s| s.trim() == name))
}

fn number(path: &Path) -> Option<u64> {
    fs::read_to_string(path).ok()?.trim().parse().ok()
}

fn temperature(path: Option<&Path>) -> String {
    path.and_then(|p| number(&p.join("temp1_input")))
        .map_or_else(|| "".into(), |t| format!("{}°C", t / 1000))
}

fn clock() -> io::Result<String> {
    let mut local = std::mem::MaybeUninit::uninit();
    // localtime_r writes a complete tm to our buffer on success.
    let tm = unsafe {
        let now = libc::time(std::ptr::null_mut());
        if libc::localtime_r(&now, local.as_mut_ptr()).is_null() {
            return Err(io::Error::last_os_error());
        }
        local.assume_init()
    };
    Ok(format!(
        "{:02}:{:02}:{:02}",
        tm.tm_hour, tm.tm_min, tm.tm_sec
    ))
}

pub fn sample(prev: &mut Cpu) -> io::Result<Stats> {
    sample_with_hwmon(prev, Path::new("/sys/class/hwmon"))
}

fn sample_with_hwmon(prev: &mut Cpu, hwmon: &Path) -> io::Result<Stats> {
    let current = Cpu::read()?;
    let cpu = current.usage(prev);
    *prev = current;
    let mem = fs::read_to_string("/proc/meminfo")?;
    let field = |name: &str| {
        mem.lines()
            .find_map(|l| l.strip_prefix(name))
            .and_then(|s| s.split_whitespace().next()?.parse::<u64>().ok())
            .ok_or_else(|| io::Error::other("RAM indisponível"))
    };
    let total = field("MemTotal:")?;
    let used = total.saturating_sub(field("MemAvailable:")?);
    let minutes = fs::read_to_string("/proc/uptime")?
        .split('.')
        .next()
        .and_then(|s| s.parse::<u64>().ok())
        .ok_or_else(|| io::Error::other("Uptime indisponível"))?
        / 60;
    let gpu = sensor(hwmon, "amdgpu");
    Ok(Stats {
        clock: clock()?,
        uptime: format!("UP {:02}h {:02}m", minutes / 60, minutes % 60),
        cpu,
        gpu: gpu
            .as_ref()
            .and_then(|p| number(&p.join("device/gpu_busy_percent"))),
        ram: used * 100 / total,
        memory: format!("{:.1} GiB", used as f64 / 1048576.0),
        cpu_temp: temperature(sensor(hwmon, "k10temp").as_deref()),
        gpu_temp: temperature(gpu.as_deref()),
        memory_total: total * 1024,
    })
}

#[test]
fn cpu_delta() {
    let a = Cpu::parse("cpu 10 0 0 50 0 0 0 0 1 0").unwrap();
    let b = Cpu::parse("cpu 35 0 0 120 5 0 0 0 9 0").unwrap();
    assert_eq!(b.usage(&a), Some(25));
    assert_eq!(a.usage(&a), None);
}

#[test]
fn missing_amd_sensors() -> Result<(), Box<dyn std::error::Error>> {
    let hwmon = tempfile::tempdir()?;
    let stats = sample_with_hwmon(&mut Cpu::read()?, hwmon.path())?;
    assert_eq!(stats.gpu, None);
    assert!(stats.memory_total > 1 << 26);
    assert!(stats.cpu_temp.is_empty());
    assert!(stats.gpu_temp.is_empty());
    Ok(())
}
