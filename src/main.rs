use nix::sys::signal::{SigSet, Signal};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::{
    env,
    fs::File,
    path::PathBuf,
    thread,
    time::{Duration, Instant},
};
use turing::{
    claude, display, metrics, pace,
    palette::Theme,
    panel,
    partial::Painter,
    picture,
    podman::{self, Podman},
    preferences, scene,
    show::{self, Show},
    sprite::{self, Mood, Sprites},
    usage::{self, Folders, Reader, Usage, Watcher},
    weather::{self, City, Weather},
};
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

struct DisplayOptions {
    theme: Theme,
    /// A picture shown alone in place of the panel.
    image: Option<PathBuf>,
    brightness: u8,
    interval: Duration,
}

fn parse_options(command: &str, options: &[String]) -> Result<DisplayOptions> {
    let mut theme = None;
    let mut brightness = None;
    let mut interval = None;
    let mut image = None;
    for pair in options.chunks(2) {
        let [flag, value] = pair else {
            return Err(format!("Falta um valor para {}.", pair[0]).into());
        };
        match flag.as_str() {
            "--theme" if theme.is_none() => theme = Some(value.parse::<Theme>()?),
            "--image" if command == "run" => {
                return Err("A imagem não muda entre quadros. Use once --image.".into());
            }
            "--image" if image.is_none() => image = Some(PathBuf::from(value)),
            "--brightness" if brightness.is_none() => {
                brightness = Some(
                    value
                        .parse::<u8>()
                        .ok()
                        .filter(|n| *n <= 100)
                        .ok_or("O brilho deve ser um número inteiro de 0 a 100.")?,
                );
            }
            "--interval" if command == "run" && interval.is_none() => {
                let seconds = value
                    .parse::<u64>()
                    .ok()
                    .filter(|n| *n > 0)
                    .ok_or("O intervalo deve ser um número inteiro positivo em segundos.")?;
                interval = Some(Duration::from_secs(seconds));
            }
            _ => return Err(format!("Opção inválida ou repetida para {command}: {flag}.").into()),
        }
    }
    if theme.is_some() && image.is_some() {
        return Err("Escolha --image ou --theme, não os dois.".into());
    }
    Ok(DisplayOptions {
        theme: theme.unwrap_or_default(),
        image,
        brightness: brightness.unwrap_or(display::DEFAULT_BRIGHTNESS),
        interval: interval.unwrap_or(Duration::from_secs(1)),
    })
}

fn load_sprites(theme: Theme) -> Result<Option<Sprites>> {
    if theme != Theme::Sprite {
        return Ok(None);
    }
    let folder = sprite::folder().ok_or("Pasta de sprites indisponível: defina HOME.")?;
    Ok(Some(Sprites::load(&folder)?))
}

/// One reading of the Claude and Codex records, only for the themes that show them.
fn read_usage(theme: Theme) -> Usage {
    Folders::from_env()
        .filter(|_| theme.shows_usage())
        .map(|folders| Reader::new(folders).read(usage::now()))
        .unwrap_or_default()
}

/// The city chosen in the window, only for the themes that show the weather.
fn chosen_city(theme: Theme) -> Option<City> {
    let config = preferences::path().filter(|_| theme.shows_weather())?;
    let city = City::saved(&config);
    if city.is_none() {
        eprintln!("Nenhuma cidade escolhida em {}.", config.display());
    }
    city
}

/// One reading of the weather. It can wait for the network.
fn read_weather(theme: Theme) -> Weather {
    let city = chosen_city(theme);
    let Some(cache) = weather::cache().filter(|_| city.is_some()) else {
        return Weather { city, report: None };
    };
    let weather = weather::read(city, &cache, usage::now());
    if weather.report.is_none() {
        eprintln!("O Open-Meteo não respondeu, e não há leitura anterior desta cidade.");
    }
    weather
}

/// One reading of the containers, only for the themes that show them.
fn read_containers(theme: Theme) -> Podman {
    if theme.shows_containers() {
        podman::read()
    } else {
        Podman::default()
    }
}

fn draw(
    stats: &metrics::Stats,
    usage: &Usage,
    weather: &Weather,
    containers: &Podman,
    theme: Theme,
    sprites: Option<&Sprites>,
) -> Result<cairo::ImageSurface> {
    Ok(match sprites {
        Some(sprites) => scene::draw(stats, &sprites.frames(Mood::Calm)[0])?,
        None => panel::draw_theme(stats, usage, weather, containers, usage::now(), theme)?,
    })
}

fn preview(args: &[String]) -> Result<()> {
    let mut theme = None;
    let mut image = None;
    let mut rest = args;
    loop {
        match rest {
            [flag, name, tail @ ..] if flag == "--theme" && theme.is_none() => {
                theme = Some(name.parse::<Theme>()?);
                rest = tail;
            }
            [flag, file, tail @ ..] if flag == "--image" && image.is_none() => {
                image = Some(PathBuf::from(file));
                rest = tail;
            }
            _ => break,
        }
    }
    let usage = "Use turing preview [--theme sistema|terminal|sprite|batman|ampulhetas|cupom|cassete|planta|estacao|linha|boletim|focas|quadro | --image foto.jpg] [arquivo.png]";
    let path = match rest {
        _ if theme.is_some() && image.is_some() => {
            return Err(format!("Escolha --image ou --theme, não os dois. {usage}").into());
        }
        [] => "preview.png",
        [path] if !path.starts_with("--") => path,
        _ => return Err(usage.into()),
    };
    let frame = match image {
        Some(image) => picture::load(&image)?,
        None => {
            let theme = theme.unwrap_or_default();
            let sprites = load_sprites(theme)?;
            let mut cpu = metrics::Cpu::read()?;
            thread::sleep(Duration::from_millis(300));
            draw(
                &metrics::sample(&mut cpu)?,
                &read_usage(theme),
                &read_weather(theme),
                &read_containers(theme),
                theme,
                sprites.as_ref(),
            )?
        }
    };
    let mut file = File::create_new(path).map_err(|e| {
        format!(
            "Não foi possível criar {path} ({e}). Escolha outro nome com turing preview novo.png"
        )
    })?;
    frame.write_to_png(&mut file)?;
    println!("Prévia salva em {path}");
    Ok(())
}

fn send_frame(port: &mut impl std::io::Write, frame: &mut cairo::ImageSurface) -> Result<()> {
    display::send(port, frame)
}

/// The LCD consumes a fixed number of pixel bytes after each bitmap header.
/// Handle shutdown between frames so the next command cannot become pixel data.
fn shutdown_requests() -> Result<Receiver<nix::Result<Signal>>> {
    let mut signals = SigSet::empty();
    signals.add(Signal::SIGINT);
    signals.add(Signal::SIGTERM);
    signals.thread_block()?;
    let (stop, shutdown) = mpsc::channel();
    thread::spawn(move || {
        let _ = stop.send(signals.wait());
        // Allow a second interrupt to stop a stalled USB write.
        if signals.wait().is_ok() {
            std::process::exit(130);
        }
    });
    Ok(shutdown)
}

/// Keeps the character moving until a signal arrives, then reports the speed reached.
fn animate(
    settings: &DisplayOptions,
    sprites: Sprites,
    shutdown: &Receiver<nix::Result<Signal>>,
) -> Result<()> {
    let mut cpu = metrics::Cpu::read()?;
    let mut port = display::open(settings.brightness)?;
    eprintln!(
        "Tema Sprite, brilho {}%. Use Ctrl+C para encerrar.",
        settings.brightness
    );
    let mut show = Show::new(sprites, settings.interval);
    let mut delay = Duration::from_millis(300);
    // Frames and time spent in each mood, without the first frame, which fills the whole screen.
    let mut speed = [(0u32, Duration::ZERO); Mood::ALL.len()];
    let mut slowest = Duration::ZERO;
    let mut previous = None;
    loop {
        match shutdown.recv_timeout(delay) {
            Ok(signal) => {
                signal?;
                break;
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(e) => return Err(e.into()),
        }
        let started = Instant::now();
        let mut frame = show.step(started, &mut || {
            metrics::sample(&mut cpu).map_err(|e| e.to_string())
        })?;
        show.transmit(&mut port, &mut frame)?;
        display::drain(&port)?;
        let finished = Instant::now();
        if let Some(previous) = previous.replace(finished) {
            let spent = finished - previous;
            let (frames, time) = &mut speed[show.mood() as usize];
            *frames += 1;
            *time += spent;
            slowest = slowest.max(spent);
        }
        delay = show::FRAME.saturating_sub(started.elapsed());
    }
    drop(port);
    eprintln!("Envio encerrado.");
    for (mood, (frames, time)) in Mood::ALL.iter().zip(speed) {
        if frames > 0 {
            eprintln!(
                "{}: {:.1} quadros por segundo em {:.0} s",
                mood.name(),
                f64::from(frames) / time.as_secs_f64(),
                time.as_secs_f64()
            );
        }
    }
    eprintln!("Maior intervalo entre quadros: {} ms", slowest.as_millis());
    Ok(())
}

fn monitor(settings: DisplayOptions, continuous: bool) -> Result<()> {
    // Bad files must fail before the port is opened, so the LCD is left untouched.
    let mut picture = settings.image.as_deref().map(picture::load).transpose()?;
    let sprites = load_sprites(settings.theme)?;
    let shutdown = shutdown_requests()?;
    if continuous && let Some(sprites) = sprites {
        return animate(&settings, sprites, &shutdown);
    }
    let mut cpu = match picture {
        Some(_) => None,
        None => Some(metrics::Cpu::read()?),
    };
    // The first drawing already has the numbers. Later ones come from a thread of their own.
    let mut usage = read_usage(settings.theme);
    let watcher = Folders::from_env()
        .filter(|_| continuous && settings.theme.shows_usage())
        .map(Watcher::start);
    // With run, the first drawing may still have no numbers, but nothing waits for the network.
    let forecast = weather::cache()
        .filter(|_| continuous && settings.theme.shows_weather())
        .map(|cache| weather::Watcher::start(cache, weather::fetch));
    let mut weather = Weather::default();
    match &forecast {
        Some(forecast) => forecast.set(chosen_city(settings.theme), true),
        None => weather = read_weather(settings.theme),
    }
    let watched = (continuous && settings.theme.shows_containers())
        .then(|| podman::Watcher::start(podman::ask));
    let mut containers = Podman::default();
    match &watched {
        Some(watched) => watched.set(true),
        None => containers = read_containers(settings.theme),
    }
    let mut port = display::open(settings.brightness)?;
    let mut delay = match &settings.image {
        Some(image) => {
            eprintln!(
                "Imagem {}, brilho {}%.",
                image.display(),
                settings.brightness
            );
            Duration::ZERO
        }
        None => {
            eprintln!(
                "Tema {:?}, brilho {}%. Aguardando a primeira leitura.",
                settings.theme, settings.brightness
            );
            Duration::from_millis(300)
        }
    };
    let mut frames = 0u64;
    let mut painter = Painter::new();
    loop {
        match shutdown.recv_timeout(delay) {
            Ok(signal) => {
                signal?;
                break;
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(e) => return Err(e.into()),
        }
        let started = Instant::now();
        match (&mut picture, &mut cpu) {
            (Some(frame), _) => send_frame(&mut port, frame)?,
            (None, Some(cpu)) => {
                if let Some(latest) = watcher.as_ref().and_then(Watcher::latest) {
                    usage = latest;
                }
                if let Some(forecast) = &forecast {
                    weather = forecast.latest();
                }
                if let Some(watched) = &watched {
                    containers = watched.latest();
                }
                let stats = metrics::sample(cpu)?;
                let mut frame = draw(
                    &stats,
                    &usage,
                    &weather,
                    &containers,
                    settings.theme,
                    sprites.as_ref(),
                )?;
                painter.update(&mut port, &mut frame)?;
            }
            (None, None) => unreachable!("o painel sempre tem leitura de CPU"),
        }
        nix::sys::termios::tcdrain(&port)?;
        frames += 1;
        if !continuous {
            break;
        }
        if frames == 1 {
            eprintln!("Primeiro quadro enviado. Use Ctrl+C para encerrar.");
        }
        delay =
            pace::next_update(started, settings.interval).saturating_duration_since(Instant::now());
    }
    drop(port);
    eprintln!("Envio encerrado. Atualizações completas: {frames}.");
    Ok(())
}

/// Turns the collection of Claude's limits on or off, or answers Claude Code's status line.
fn claude_limits(args: &[String]) -> Result<()> {
    let folders = Folders::from_env().ok_or("Pasta do usuário indisponível: defina HOME.")?;
    let settings = folders.claude.join("settings.json");
    match args {
        [action] if action == "ativar" => {
            claude::activate(&settings, &env::current_exe()?)?;
            println!(
                "Coleta dos limites do Claude ativada em {}.
Os percentuais aparecem após a próxima resposta do Claude Code.
Para desfazer, use turing claude desativar.",
                settings.display()
            );
        }
        [action] if action == "desativar" => {
            claude::deactivate(&settings)?;
            println!("Coleta dos limites do Claude desativada.");
        }
        [action] if action == "barra" => {
            let input = std::io::read_to_string(std::io::stdin())?;
            println!("{}", claude::bar(&input, &folders.limits, usage::now()));
        }
        _ => return Err("Use turing claude ativar ou turing claude desativar.".into()),
    }
    Ok(())
}

fn launch_gui() -> Result<()> {
    use std::os::unix::process::CommandExt;

    let gui = env::current_exe()?.with_file_name("turing-gui");
    if !gui.try_exists()? {
        return Err("Interface gráfica ausente. Execute ./bin/build na pasta do projeto.".into());
    }
    Err(std::process::Command::new(gui).exec().into())
}

fn run() -> Result<()> {
    let args: Vec<_> = env::args().skip(1).collect();
    let command = args.first().map(String::as_str).unwrap_or("help");
    let options = match command {
        "once" | "run" => &args[1..],
        "preview" => return preview(&args[1..]),
        "claude" => return claude_limits(&args[1..]),
        _ if args.len() <= 1 => &[],
        _ => return Err("Use turing --help".into()),
    };
    match command {
        "help" | "--help" | "-h" => println!(
            "turing gui                     Abre a janela do Turing
turing detect                  Identifica a tela sem abrir a porta
turing preview [--theme sistema|terminal|sprite|batman|ampulhetas|cupom|cassete|planta|estacao|linha|boletim|focas|quadro | --image foto.jpg] [arquivo.png]
                               Cria uma prévia
turing once [--theme sistema|terminal|sprite|batman|ampulhetas|cupom|cassete|planta|estacao|linha|boletim|focas|quadro | --image foto.jpg] [--brightness N]
                               Envia um painel, ou só a imagem, com brilho de 0 a 100% (padrão 20%)
turing run [--theme sistema|terminal|sprite|batman|ampulhetas|cupom|cassete|planta|estacao|linha|boletim|focas|quadro] [--brightness N] [--interval S]
                               Atualiza até Ctrl+C com brilho de 0 a 100% (padrão 20%)
                               Uma atualização a cada S segundos (inteiro positivo, padrão 1)
turing off                     Desliga a tela
turing claude ativar|desativar Mostra ou não os limites do Claude, pela barra de status do Claude Code

Tema padrão para preview, once e run: sistema
O tema sprite lê o personagem em ~/.config/turing/sprites. Com run, ele reage à CPU,
e --interval vale só para os números.
Os temas ampulhetas e cupom mostram os limites do Claude e do Codex, pelos registros deste PC:\num quanto resta, o outro quanto foi usado.
Os temas estacao, linha e boletim mostram o tempo na cidade escolhida, consultado no Open-Meteo.
Os temas focas e quadro mostram os contêineres do Podman deste usuário.
A imagem (PNG ou JPG) ocupa a tela inteira, centralizada e cortada, sem métricas."
        ),
        "gui" => return launch_gui(),
        "detect" => {
            let port = turing::usb::detect()?;
            println!(
                "Turing Rev. A • {} • {}",
                port.display(),
                if port.try_exists()? {
                    "porta presente"
                } else {
                    "porta ausente neste ambiente"
                }
            );
        }
        "once" | "run" => {
            monitor(parse_options(command, options)?, command == "run")?;
        }
        "off" => {
            display::off()?;
        }
        _ => return Err("Comando desconhecido. Use turing --help".into()),
    }
    Ok(())
}

#[test]
fn display_theme_options() -> Result<()> {
    for command in ["once", "run"] {
        assert_eq!(parse_options(command, &[])?.theme, Theme::System);
        let explicit = ["--theme".into(), "sistema".into()];
        assert_eq!(parse_options(command, &explicit)?.theme, Theme::System);
        for args in ["--theme", "--theme xyz", "--theme terminal --theme sistema"] {
            let options: Vec<_> = args.split_whitespace().map(String::from).collect();
            assert!(parse_options(command, &options).is_err());
        }
    }
    Ok(())
}

#[test]
fn terminal_frame_on_display() -> Result<()> {
    let stats = metrics::Stats {
        clock: "12:34:56".into(),
        uptime: "UP 01h 00m".into(),
        cpu: Some(50),
        gpu: None,
        ram: 25,
        memory: "4.0 GiB".into(),
        cpu_temp: String::new(),
        gpu_temp: String::new(),
        memory_total: 0,
    };
    for (command, args) in [
        ("once", "--theme terminal --brightness 15"),
        ("run", "--brightness 15 --theme terminal --interval 3"),
    ] {
        let options: Vec<_> = args.split_whitespace().map(String::from).collect();
        let settings = parse_options(command, &options)?;
        assert_eq!(settings.brightness, 15);
        if command == "run" {
            assert_eq!(settings.interval, Duration::from_secs(3));
        }
        let mut output = Vec::new();
        send_frame(
            &mut output,
            &mut panel::draw(&stats, &settings.theme.palette())?,
        )?;
        // The first pixel after the six-byte header is the Terminal background in RGB565.
        assert_eq!(&output[6..8], &[0x81, 0x00]);
    }
    Ok(())
}

#[test]
fn brightness_options() {
    for command in ["once", "run"] {
        assert_eq!(parse_options(command, &[]).unwrap().brightness, 20);
        for n in [0, 15, 100] {
            let args = ["--brightness".into(), n.to_string()];
            assert_eq!(parse_options(command, &args).unwrap().brightness, n);
        }
        for value in ["abc", "-1", "101", "256", "1.5"] {
            assert!(parse_options(command, &["--brightness".into(), value.into()]).is_err());
        }
        assert!(parse_options(command, &["--brightness".into()]).is_err());
        assert!(parse_options(command, &["--other".into(), "15".into()]).is_err());
    }
}

#[test]
fn run_interval() {
    assert_eq!(
        parse_options("run", &[]).unwrap().interval,
        Duration::from_secs(1)
    );
    for args in [
        "--interval 3 --brightness 15",
        "--brightness 15 --interval 3",
    ] {
        let args: Vec<_> = args.split_whitespace().map(String::from).collect();
        let settings = parse_options("run", &args).unwrap();
        assert_eq!(settings.interval, Duration::from_secs(3));
        assert_eq!(settings.brightness, 15);
    }
    let args = ["--interval".into(), "5".into()];
    let settings = parse_options("run", &args).unwrap();
    assert_eq!(settings.interval, Duration::from_secs(5));
    assert_eq!(settings.brightness, 20);
    assert!(parse_options("once", &args).is_err());
}

#[test]
fn invalid_run_options() {
    for args in [
        "--interval",
        "--interval 0",
        "--interval -1",
        "--interval 0.5",
        "--interval abc",
        "--interval 18446744073709551616",
        "--interval 1 --interval 2",
        "--brightness 15 --brightness 20",
    ] {
        let options: Vec<_> = args.split_whitespace().map(String::from).collect();
        assert!(parse_options("run", &options).is_err(), "{args}");
    }
}

fn main() -> std::process::ExitCode {
    if let Err(e) = run() {
        eprintln!("Erro: {e}");
        return std::process::ExitCode::FAILURE;
    }
    std::process::ExitCode::SUCCESS
}

#[test]
fn image_option_rules() -> Result<()> {
    let args = |text: &str| -> Vec<String> { text.split('|').map(String::from).collect() };
    let settings = parse_options("once", &args("--image|a b.jpg|--brightness|30"))?;
    assert_eq!(
        settings.image.as_deref(),
        Some(std::path::Path::new("a b.jpg"))
    );
    assert_eq!(settings.brightness, 30);
    assert_eq!(parse_options("once", &[])?.image, None);
    for (command, text, expected) in [
        ("once", "--image|x.png|--theme|terminal", "--theme"),
        ("once", "--theme|terminal|--image|x.png", "--image"),
        ("once", "--image|x.png|--image|y.png", "--image"),
        ("run", "--image|x.png", "Use once --image"),
    ] {
        let error = parse_options(command, &args(text))
            .err()
            .unwrap()
            .to_string();
        assert!(error.contains(expected), "{text}: {error}");
    }
    Ok(())
}

#[test]
fn invalid_image_fails_before_the_port_is_touched() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("não é foto.jpg");
    std::fs::write(&path, "texto").unwrap();
    let settings = parse_options("once", &["--image".into(), path.display().to_string()]).unwrap();
    // A port error would not mention the picture: the picture must fail first.
    let error = monitor(settings, false).err().unwrap().to_string();
    assert!(error.contains("não é foto.jpg"), "{error}");
}

#[test]
fn sprite_theme_is_accepted_by_once_and_run() {
    let args = ["--theme".into(), "sprite".into()];
    for command in ["once", "run"] {
        assert_eq!(parse_options(command, &args).unwrap().theme, Theme::Sprite);
    }
}
