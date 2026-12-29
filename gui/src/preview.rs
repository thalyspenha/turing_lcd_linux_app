use eframe::egui::{self, Color32, ColorImage, TextureHandle, TextureOptions};
use std::{
    fs::File,
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        mpsc::{self, Receiver, RecvTimeoutError, Sender, TryRecvError, TrySendError},
    },
    thread,
    time::{Duration, Instant},
};
use turing::{
    display,
    metrics::{self, Cpu},
    pace,
    palette::Theme,
    panel,
    partial::Painter,
    picture,
    podman::{self, Podman},
    scene,
    show::{self, Show},
    sprite::{self, Mood, Sprites},
    usage::{self, Folders, Usage, Watcher},
    usb,
    weather::{self, City, Weather},
};

/// How often the miniatures get a new sample while the LCD shows a still picture.
const SAMPLE_INTERVAL: Duration = Duration::from_secs(1);

/// Themes that fill the LCD with a panel without sprite animation.
pub const PANELS: [Theme; 12] = [
    Theme::System,
    Theme::Terminal,
    Theme::Batman,
    Theme::Ampulhetas,
    Theme::Cupom,
    Theme::Cassete,
    Theme::Planta,
    Theme::Estacao,
    Theme::Linha,
    Theme::Boletim,
    Theme::Focas,
    Theme::Quadro,
];

struct Frame {
    /// One image per theme, in `PANELS` order, all drawn from the same metrics sample.
    /// Empty between samples, while only the character moves.
    panels: Vec<ColorImage>,
    /// The Sprite theme: moving while it is on display, still otherwise.
    sprite: Option<ColorImage>,
    /// The accepted picture and its version. The texture changes only with the version.
    picture: Option<(u64, Arc<ColorImage>)>,
}

/// A picture decoded by the worker, ready for the LCD and for the window.
struct Picture {
    path: PathBuf,
    request: u64,
    surface: cairo::ImageSurface,
    image: Arc<ColorImage>,
}

impl Picture {
    fn load(path: &Path, request: u64) -> Result<Self, String> {
        let mut surface = picture::load(path)?;
        let image = Arc::new(render(&mut surface)?);
        Ok(Self {
            path: path.into(),
            request,
            surface,
            image,
        })
    }
}

/// A picture that could not be used, and what the worker kept in its place.
struct Rejection {
    path: PathBuf,
    request: u64,
    error: String,
    previous: Option<PathBuf>,
    showing: bool,
}

/// A theme that could not be used, and the one the worker kept.
struct ThemeRejection {
    request: u64,
    error: String,
    previous: Theme,
}

/// What the user chooses in the window.
#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    pub theme: Theme,
    pub brightness: u8,
    pub interval: u64,
    /// The last picture chosen. It is remembered while a panel is on display.
    pub image: Option<PathBuf>,
    /// Shows only `image`, in place of the panel.
    pub show_image: bool,
    /// Where the themes about the weather look.
    pub city: Option<City>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            theme: Theme::default(),
            brightness: display::DEFAULT_BRIGHTNESS,
            interval: 1,
            image: None,
            show_image: false,
            city: None,
        }
    }
}

fn render(surface: &mut cairo::ImageSurface) -> Result<ColorImage, String> {
    let size = [surface.width() as usize, surface.height() as usize];
    let data = surface.data().map_err(|e| e.to_string())?;
    // Cairo RGB24 stores each pixel as a native-endian 0x00RRGGBB word.
    let pixels = data
        .as_chunks::<4>()
        .0
        .iter()
        .map(|bytes| {
            let [_, r, g, b] = u32::from_ne_bytes(*bytes).to_be_bytes();
            Color32::from_rgb(r, g, b)
        })
        .collect();
    Ok(ColorImage::new(size, pixels))
}

/// Asks the open window, if there is one, to repaint. The worker outlives each window.
#[derive(Clone, Default)]
pub struct Repaint(Arc<Mutex<Option<egui::Context>>>);

impl Repaint {
    pub fn request(&self) {
        if let Some(ctx) = &*self.lock() {
            ctx.request_repaint();
        }
    }

    pub fn set(&self, ctx: egui::Context) {
        *self.lock() = Some(ctx);
    }

    pub fn clear(&self) {
        *self.lock() = None;
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Option<egui::Context>> {
        self.0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}

/// The newest drawings from the worker, kept so that a new window can show them at once.
#[derive(Default)]
struct Latest {
    panels: Vec<Arc<ColorImage>>,
    sprite: Option<Arc<ColorImage>>,
    picture: Option<(u64, Arc<ColorImage>)>,
    /// Which drawings the textures do not have yet.
    new_panels: bool,
    new_sprite: bool,
    new_picture: bool,
    /// Whether the view should be chosen again on the next window update.
    fresh: bool,
}

#[derive(PartialEq)]
enum Received {
    Frame,
    Nothing,
    /// The worker stopped answering.
    Gone,
}

pub enum View {
    Loading,
    Ready(TextureHandle),
    Error(String),
}

#[derive(Clone, Default, Debug, PartialEq)]
pub enum Transmission {
    #[default]
    Idle,
    Starting,
    Active,
    Stopping,
    Failed(String),
}

enum Command {
    Refresh,
    Start(u8),
    Brightness(u8),
    Interval(u64),
    Theme {
        request: u64,
        theme: Theme,
    },
    /// Prepares a picture for the miniature, and shows it in place of the panel if asked.
    Image {
        request: u64,
        path: Option<PathBuf>,
        show: bool,
    },
    Stop,
    Shutdown,
}

pub struct Preview {
    pub view: View,
    pub usb: Option<std::io::Result<usb::Status>>,
    pub transmission: Transmission,
    pub thumbnails: Vec<TextureHandle>,
    /// Miniature of the last accepted picture.
    pub picture: Option<TextureHandle>,
    /// Why the last chosen picture was rejected.
    pub notice: Option<String>,
    /// The last drawing of the Sprite theme.
    pub sprite: Option<TextureHandle>,
    /// Whether the theme on display replaced one that could not be used.
    pub theme_rejected: bool,
    picture_version: u64,
    image_request: u64,
    theme_request: u64,
    settings: Settings,
    request: Sender<Command>,
    events: Receiver<Transmission>,
    rejections: Receiver<Rejection>,
    theme_rejections: Receiver<ThemeRejection>,
    frames: Receiver<(Result<Frame, String>, std::io::Result<usb::Status>)>,
    next: Instant,
    latest: Latest,
    repaint: Repaint,
    /// Shared with the worker, which only reads the last answer.
    forecast: Option<Arc<weather::Watcher>>,
    /// The city and whether it is being watched, as last told to `forecast`.
    watched: (Option<City>, bool),
    /// Shared with the worker, like `forecast`.
    containers: Option<Arc<podman::Watcher>>,
    /// Whether the containers are being watched, as last told to `containers`.
    counted: bool,
    window: bool,
    worker: Option<thread::JoinHandle<()>>,
}

impl Drop for Preview {
    fn drop(&mut self) {
        // Closing the window must not cut a bitmap short.
        let _ = self.request.send(Command::Shutdown);
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

impl Preview {
    pub fn new() -> Self {
        let forecast = weather::cache().map(|cache| weather::Watcher::start(cache, weather::fetch));
        Self::start(
            display::open,
            sprite::folder(),
            Folders::from_env(),
            forecast,
            Some(podman::Watcher::start(podman::ask)),
        )
    }

    /// Tests never read the user's own records.
    #[cfg(test)]
    pub(crate) fn spawn(open: impl Fn(u8) -> std::io::Result<File> + Send + 'static) -> Self {
        Self::with_sprites(open, sprite::folder())
    }

    #[cfg(test)]
    fn with_sprites(
        open: impl Fn(u8) -> std::io::Result<File> + Send + 'static,
        sprites: Option<PathBuf>,
    ) -> Self {
        Self::start(open, sprites, None, None, None)
    }

    fn start(
        open: impl Fn(u8) -> std::io::Result<File> + Send + 'static,
        sprites: Option<PathBuf>,
        records: Option<Folders>,
        forecast: Option<weather::Watcher>,
        containers: Option<podman::Watcher>,
    ) -> Self {
        let forecast = forecast.map(Arc::new);
        let answers = forecast.clone();
        let containers = containers.map(Arc::new);
        let seals = containers.clone();
        let (request, commands) = mpsc::channel();
        let (notify, events) = mpsc::channel();
        let (reject, rejections) = mpsc::channel();
        let (reject_theme, theme_rejections) = mpsc::channel();
        let (output, frames) = mpsc::sync_channel(1);
        let repaint = Repaint::default();
        let ctx = repaint.clone();
        let worker = thread::spawn(move || {
            let mut cpu = None;
            // The records are read apart, so a slow disk never delays the LCD.
            let watcher = records.map(Watcher::start);
            let usage = || {
                let latest = watcher.as_ref().and_then(Watcher::latest);
                latest.unwrap_or_default()
            };
            let weather = || {
                let latest = answers.as_ref().map(|forecast| forecast.latest());
                latest.unwrap_or_default()
            };
            let podman = || {
                let latest = seals.as_ref().map(|containers| containers.latest());
                latest.unwrap_or_default()
            };
            let mut port = None;
            let mut interval = Duration::from_secs(1);
            let mut theme = Theme::default();
            // Present only while Sprite is the chosen theme, even behind a picture.
            let mut show: Option<Show> = None;
            // The character for the miniature. Choosing the theme reads the files again.
            let mut character = load_sprites(sprites.as_deref()).ok();
            // Miniatures the window has not taken yet.
            let mut waiting = Vec::new();
            // What the LCD shows. Reset when something else may have been drawn there.
            let mut painter = Painter::new();
            let mut picture: Option<Picture> = None;
            let mut showing = false;
            // A still picture goes to the LCD only when there is something new to show.
            let mut pending = false;
            let mut last_frame = Instant::now();
            let mut next_frame = last_frame;
            // Something new must reach the LCD at once, so a change of the pause does not hold it.
            let mut urgent = true;
            let report = |state| {
                let _ = notify.send(state);
                ctx.request();
            };
            loop {
                // USB updates continue even when the compositor suspends window repaints.
                let command = if port.is_some() || (show.is_some() && !showing) {
                    commands.recv_timeout(next_frame.saturating_duration_since(Instant::now()))
                } else {
                    commands.recv().map_err(|_| RecvTimeoutError::Disconnected)
                };
                match command {
                    Ok(Command::Shutdown) | Err(RecvTimeoutError::Disconnected) => break,
                    Ok(Command::Stop) => {
                        port = None;
                        report(Transmission::Idle);
                        continue;
                    }
                    Ok(Command::Start(percent)) if port.is_none() => match open(percent) {
                        Ok(file) => {
                            port = Some(file);
                            pending = true;
                            painter.reset();
                            show.iter_mut().for_each(Show::reset);
                            report(Transmission::Active);
                        }
                        Err(error) => {
                            report(Transmission::Failed(error.to_string()));
                            continue;
                        }
                    },
                    Ok(Command::Start(_)) => continue,
                    Ok(Command::Brightness(percent)) => {
                        // Only the worker writes to the LCD, after any pending frame has drained.
                        if let Some(file) = &mut port
                            && let Err(error) = display::set_brightness(file, percent)
                        {
                            port = None;
                            report(Transmission::Failed(format!(
                                "Falha ao ajustar o brilho: {error}"
                            )));
                        }
                        continue;
                    }
                    Ok(Command::Interval(seconds)) => {
                        // A new pause counts from the start of the last update.
                        interval = Duration::from_secs(seconds);
                        if let Some(show) = &mut show {
                            show.set_interval(interval);
                        } else if !showing && !urgent {
                            next_frame = pace::next_update(last_frame, interval);
                        }
                        continue;
                    }
                    Ok(Command::Theme {
                        request,
                        theme: choice,
                    }) => {
                        show = None;
                        if choice == Theme::Sprite {
                            match load_sprites(sprites.as_deref()) {
                                Ok(sprites) => {
                                    character = Some(sprites.clone());
                                    show = Some(Show::new(sprites, interval));
                                }
                                Err(error) => {
                                    let _ = reject_theme.send(ThemeRejection {
                                        request,
                                        error,
                                        previous: theme,
                                    });
                                    ctx.request();
                                    continue;
                                }
                            }
                        }
                        theme = choice;
                        painter.reset();
                        // Show the new theme on the LCD right after any pending frame.
                        if !showing {
                            next_frame = Instant::now();
                            urgent = true;
                        }
                        continue;
                    }
                    Ok(Command::Image {
                        request,
                        path,
                        show: visible,
                    }) => {
                        let mut changed = showing && !visible;
                        showing &= visible;
                        let wanted = path.filter(|path| {
                            visible || picture.as_ref().is_none_or(|kept| kept.path != *path)
                        });
                        // Decoding here keeps a large photo from freezing the window.
                        match wanted.map(|path| (Picture::load(&path, request), path)) {
                            Some((Ok(accepted), _)) => {
                                picture = Some(accepted);
                                showing = visible;
                                pending = visible;
                                changed |= visible;
                            }
                            Some((Err(error), path)) => {
                                let _ = reject.send(Rejection {
                                    path,
                                    request,
                                    error,
                                    previous: picture.as_ref().map(|p| p.path.clone()),
                                    showing,
                                });
                                ctx.request();
                            }
                            None => {}
                        }
                        let animated = show.is_some() && !showing;
                        if changed {
                            // The picture took the place of the last drawing on the LCD.
                            painter.reset();
                            show.iter_mut().for_each(Show::reset);
                        }
                        if port.is_some() || animated {
                            // Commands already queued are read before the next frame starts.
                            if changed {
                                next_frame = Instant::now();
                                urgent = true;
                            }
                            continue;
                        }
                    }
                    Ok(Command::Refresh) if port.is_some() || (show.is_some() && !showing) => {
                        continue;
                    }
                    Ok(Command::Refresh) | Err(RecvTimeoutError::Timeout) => {}
                }
                let started = Instant::now();
                let kept = picture.as_ref().map(|p| (p.request, p.image.clone()));
                if let Some(show) = show.as_mut().filter(|_| !showing) {
                    let mut reading = None;
                    let drawing = show.step(started, &mut || {
                        let stats = sample(&mut cpu)?;
                        reading = Some(stats.clone());
                        Ok(stats)
                    });
                    let result = drawing.and_then(|mut surface| {
                        if let Some(file) = &mut port
                            && let Err(error) = show
                                .transmit(file, &mut surface)
                                .and_then(|_| display::drain(file))
                        {
                            port = None;
                            report(Transmission::Failed(format!("Envio interrompido: {error}")));
                        }
                        if let Some(stats) = &reading {
                            waiting = draw_panels(stats, &usage(), &weather(), &podman())?;
                        }
                        Ok(Frame {
                            panels: std::mem::take(&mut waiting),
                            sprite: Some(render(&mut surface)?),
                            picture: kept,
                        })
                    });
                    next_frame = started
                        + if result.is_ok() {
                            show::FRAME
                        } else {
                            SAMPLE_INTERVAL
                        };
                    if let Err(TrySendError::Full((Ok(missed), _))) =
                        output.try_send((result, usb::status()))
                    {
                        waiting = missed.panels;
                    }
                    ctx.request();
                    continue;
                }
                let mut send = |port: &mut Option<File>, surface: &mut cairo::ImageSurface| {
                    if let Some(file) = port
                        && let Err(error) = painter
                            .update(file, surface)
                            .and_then(|_| Ok(display::drain(file)?))
                    {
                        *port = None;
                        report(Transmission::Failed(format!("Envio interrompido: {error}")));
                    }
                };
                if showing
                    && pending
                    && port.is_some()
                    && let Some(picture) = &mut picture
                {
                    send(&mut port, &mut picture.surface);
                    pending = false;
                }
                let result = sample(&mut cpu).and_then(|stats| {
                    let mut images = Vec::with_capacity(PANELS.len());
                    let (usage, weather, now) = (usage(), weather(), usage::now());
                    let podman = podman();
                    for each in PANELS {
                        let mut surface =
                            panel::draw_theme(&stats, &usage, &weather, &podman, now, each)
                                .map_err(|e| e.to_string())?;
                        images.push(render(&mut surface)?);
                        if each == theme && !showing {
                            send(&mut port, &mut surface);
                        }
                    }
                    let still = character.as_ref().map(|sprites| {
                        let still = &sprites.frames(Mood::Calm)[0];
                        let mut surface = scene::draw(&stats, still).map_err(|e| e.to_string())?;
                        render(&mut surface)
                    });
                    Ok(Frame {
                        panels: images,
                        sprite: still.transpose()?,
                        picture: kept,
                    })
                });
                last_frame = started;
                urgent = false;
                next_frame = if showing {
                    Instant::now() + SAMPLE_INTERVAL
                } else {
                    pace::next_update(started, interval)
                };
                // Never block a stop request on a minimized or closed window.
                let _ = output.try_send((result, usb::status()));
                ctx.request();
            }
        });
        Self {
            view: View::Loading,
            usb: None,
            transmission: Transmission::Idle,
            thumbnails: Vec::new(),
            picture: None,
            notice: None,
            sprite: None,
            theme_rejected: false,
            picture_version: 0,
            image_request: 0,
            theme_request: 0,
            settings: Settings::default(),
            request,
            events,
            rejections,
            theme_rejections,
            frames,
            next: Instant::now(),
            latest: Latest::default(),
            repaint,
            forecast,
            watched: (None, false),
            containers,
            counted: false,
            window: false,
            worker: Some(worker),
        }
    }

    pub fn settings(&self) -> Settings {
        self.settings.clone()
    }

    pub fn apply(&mut self, settings: &Settings) {
        // This order keeps the old theme from reaching the LCD between two commands.
        if settings.show_image {
            self.set_image(settings);
            self.set_theme(settings.theme);
        } else {
            self.set_theme(settings.theme);
            self.set_image(settings);
        }
        self.set_brightness(settings.brightness);
        self.set_interval(settings.interval);
        self.settings.city.clone_from(&settings.city);
        self.watch();
    }

    /// Asks about the weather and the containers only while someone can see them.
    fn watch(&mut self) {
        let counted = watches_containers(&self.settings, self.window);
        if self.counted != counted {
            self.counted = counted;
            if let Some(containers) = &self.containers {
                containers.set(counted);
            }
        }
        let active = watches_weather(&self.settings, self.window);
        if self.watched.1 == active && self.watched.0 == self.settings.city {
            return;
        }
        self.watched = (self.settings.city.clone(), active);
        if let Some(forecast) = &self.forecast {
            forecast.set(self.settings.city.clone(), active);
        }
    }

    /// Shows a file the user has just picked. The same file is read again, as it may have changed.
    pub fn choose_image(&mut self, path: PathBuf) {
        self.settings.image = Some(path);
        self.settings.show_image = true;
        self.request_image();
    }

    fn set_image(&mut self, settings: &Settings) {
        let show = settings.show_image && settings.image.is_some();
        if self.settings.image == settings.image && self.settings.show_image == show {
            return;
        }
        self.settings.image.clone_from(&settings.image);
        self.settings.show_image = show;
        self.request_image();
    }

    /// The worker decodes the picture. Until it answers, the window keeps the previous view.
    fn request_image(&mut self) {
        self.notice = None;
        self.image_request += 1;
        let _ = self.request.send(Command::Image {
            request: self.image_request,
            path: self.settings.image.clone(),
            show: self.settings.show_image,
        });
        self.show_selected();
    }

    /// Goes back to what the worker kept, unless the user has already chosen something else.
    fn reject(&mut self, rejection: Rejection) {
        if rejection.request == self.image_request {
            self.settings.show_image = rejection.showing;
        } else if self.settings.show_image {
            return;
        }
        if self.settings.image.as_ref() == Some(&rejection.path) {
            self.settings.image = rejection.previous;
        }
        self.notice = Some(rejection.error);
        self.show_selected();
    }

    /// The preview switches at once; the LCD gets the theme on its next complete frame.
    pub fn set_theme(&mut self, theme: Theme) {
        if self.settings.theme == theme {
            return;
        }
        self.settings.theme = theme;
        self.theme_rejected = false;
        self.notice = None;
        self.theme_request += 1;
        let _ = self.request.send(Command::Theme {
            request: self.theme_request,
            theme,
        });
        self.show_selected();
    }

    /// Goes back to the theme still in use, unless the user has already chosen another one.
    fn reject_theme(&mut self, rejection: ThemeRejection) {
        if rejection.request == self.theme_request {
            self.settings.theme = rejection.previous;
            self.theme_rejected = true;
            self.notice = Some(rejection.error);
            self.show_selected();
        }
    }

    /// Switches between images already on hand. An error stays until the next good sample.
    fn show_selected(&mut self) {
        if matches!(self.view, View::Ready(_)) {
            self.show_latest();
        }
    }

    fn show_latest(&mut self) {
        if self.settings.show_image
            && let Some(texture) = &self.picture
        {
            self.view = View::Ready(texture.clone());
            return;
        }
        if self.settings.theme == Theme::Sprite
            && let Some(texture) = &self.sprite
        {
            self.view = View::Ready(texture.clone());
            return;
        }
        let index = PANELS.iter().position(|t| *t == self.settings.theme);
        if let Some(texture) = index.and_then(|i| self.thumbnails.get(i)) {
            self.view = View::Ready(texture.clone());
        }
    }

    pub fn set_brightness(&mut self, percent: u8) {
        if self.settings.brightness == percent || percent > 100 {
            return;
        }
        self.settings.brightness = percent;
        if matches!(
            self.transmission,
            Transmission::Starting | Transmission::Active
        ) {
            let _ = self.request.send(Command::Brightness(percent));
        }
    }

    /// Seconds between LCD frames. Zero is rejected, like `turing run --interval`.
    pub fn set_interval(&mut self, seconds: u64) {
        if seconds == 0 || self.settings.interval == seconds {
            return;
        }
        self.settings.interval = seconds;
        // The worker keeps the pause even while stopped, so the next start uses it.
        let _ = self.request.send(Command::Interval(seconds));
    }

    pub fn toggle(&mut self) {
        let (command, state) = match self.transmission {
            Transmission::Idle | Transmission::Failed(_) => (
                Command::Start(self.settings.brightness),
                Transmission::Starting,
            ),
            Transmission::Active => (Command::Stop, Transmission::Stopping),
            _ => return,
        };
        if self.request.send(command).is_ok() {
            self.transmission = state;
        }
    }

    /// Connects a new window. Its textures are made again from the newest drawings.
    pub fn attach(&mut self, ctx: &egui::Context) {
        self.repaint.set(ctx.clone());
        self.window = true;
        self.watch();
        self.forget_textures();
        let latest = &mut self.latest;
        latest.new_panels = !latest.panels.is_empty();
        latest.new_sprite = latest.sprite.is_some();
        latest.new_picture = latest.picture.is_some();
        // An error stays on display until the next good sample, as before.
        latest.fresh = !matches!(self.view, View::Error(_));
    }

    /// The window is gone. Sending goes on, and `poll` takes the place of `update`.
    pub fn detach(&mut self) {
        self.repaint.clear();
        self.window = false;
        self.watch();
        self.forget_textures();
    }

    fn forget_textures(&mut self) {
        self.thumbnails.clear();
        self.picture = None;
        self.sprite = None;
        if matches!(self.view, View::Ready(_)) {
            self.view = View::Loading;
        }
    }

    /// What `update` does without a window: reads the worker's answers and keeps the drawings.
    pub fn poll(&mut self) {
        while self.receive() == Received::Frame {}
    }

    /// Reads what the worker sent, and at most one frame.
    fn receive(&mut self) -> Received {
        for event in self.events.try_iter() {
            self.transmission = event;
        }
        while let Ok(rejection) = self.rejections.try_recv() {
            self.reject(rejection);
        }
        while let Ok(rejection) = self.theme_rejections.try_recv() {
            self.reject_theme(rejection);
        }
        // A rejected picture or theme may have brought another one back.
        self.watch();
        match self.frames.try_recv() {
            Ok((frame, status)) => {
                self.usb = Some(status);
                match frame {
                    Ok(frame) => self.keep(frame),
                    Err(error) => self.view = View::Error(error),
                }
                Received::Frame
            }
            Err(TryRecvError::Disconnected) => {
                self.usb = Some(Err(std::io::Error::other("Monitoramento interrompido")));
                self.view = View::Error("Coleta de métricas interrompida.".into());
                Received::Gone
            }
            Err(TryRecvError::Empty) => Received::Nothing,
        }
    }

    fn keep(&mut self, frame: Frame) {
        let latest = &mut self.latest;
        if let Some(image) = frame.sprite {
            latest.sprite = Some(Arc::new(image));
            latest.new_sprite = true;
        }
        if let Some((version, image)) = frame.picture
            && latest
                .picture
                .as_ref()
                .is_none_or(|(kept, _)| *kept != version)
        {
            latest.picture = Some((version, image));
            latest.new_picture = true;
        }
        if !frame.panels.is_empty() {
            latest.panels = frame.panels.into_iter().map(Arc::new).collect();
            latest.new_panels = true;
        }
        latest.fresh = true;
    }

    /// Gives the window's textures the drawings they do not have yet.
    fn upload(&mut self, ctx: &egui::Context) {
        let latest = &mut self.latest;
        if std::mem::take(&mut latest.new_sprite)
            && let Some(image) = &latest.sprite
        {
            match &mut self.sprite {
                Some(texture) => texture.set(image.clone(), TextureOptions::LINEAR),
                None => {
                    self.sprite = Some(ctx.load_texture(
                        Theme::Sprite.name(),
                        image.clone(),
                        TextureOptions::LINEAR,
                    ));
                }
            }
        }
        if std::mem::take(&mut latest.new_picture)
            && let Some((version, image)) = &latest.picture
        {
            self.picture = Some(ctx.load_texture("imagem", image.clone(), TextureOptions::LINEAR));
            self.picture_version = *version;
        }
        if std::mem::take(&mut latest.new_panels) {
            if self.thumbnails.len() == latest.panels.len() {
                for (texture, image) in self.thumbnails.iter_mut().zip(&latest.panels) {
                    texture.set(image.clone(), TextureOptions::LINEAR);
                }
            } else {
                self.thumbnails = PANELS
                    .iter()
                    .zip(&latest.panels)
                    .map(|(theme, image)| {
                        ctx.load_texture(theme.name(), image.clone(), TextureOptions::LINEAR)
                    })
                    .collect();
            }
        }
        if std::mem::take(&mut self.latest.fresh) {
            self.show_latest();
        }
    }

    pub fn update(&mut self, ctx: &egui::Context) {
        if self.receive() == Received::Gone {
            return;
        }
        self.upload(ctx);
        if matches!(
            self.transmission,
            Transmission::Active | Transmission::Starting | Transmission::Stopping
        ) || ctx.input(|i| i.viewport().minimized == Some(true))
        {
            return;
        }
        let now = Instant::now();
        if now >= self.next {
            let _ = self.request.send(Command::Refresh);
            self.next = now + Duration::from_secs(1);
        }
        ctx.request_repaint_after(self.next - now);
    }
}

/// Whether someone can see the weather: on the LCD, or in the miniatures of the window.
fn watches_weather(settings: &Settings, window: bool) -> bool {
    window || (settings.theme.shows_weather() && !settings.show_image)
}

/// Whether someone can see the containers, by the same rule.
fn watches_containers(settings: &Settings, window: bool) -> bool {
    window || (settings.theme.shows_containers() && !settings.show_image)
}

fn load_sprites(folder: Option<&Path>) -> Result<Sprites, String> {
    Sprites::load(folder.ok_or("Pasta de sprites indisponível: defina HOME.")?)
}

fn draw_panels(
    stats: &metrics::Stats,
    usage: &Usage,
    weather: &Weather,
    podman: &Podman,
) -> Result<Vec<ColorImage>, String> {
    let now = usage::now();
    PANELS
        .iter()
        .map(|theme| {
            let surface = panel::draw_theme(stats, usage, weather, podman, now, *theme);
            render(&mut surface.map_err(|e| e.to_string())?)
        })
        .collect()
}

fn sample(cpu: &mut Option<Cpu>) -> Result<metrics::Stats, String> {
    if cpu.is_none() {
        *cpu = Some(Cpu::read().map_err(|e| e.to_string())?);
        thread::sleep(Duration::from_millis(300));
    }
    metrics::sample(cpu.as_mut().unwrap()).map_err(|e| e.to_string())
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use turing::palette::Palette;

    pub(crate) fn simulated_port() -> (File, std::path::PathBuf) {
        use std::os::fd::AsRawFd;
        let pair = nix::pty::openpty(None, None).unwrap();
        let path = std::fs::read_link(format!("/proc/self/fd/{}", pair.slave.as_raw_fd())).unwrap();
        (File::from(pair.master), path)
    }

    fn silent(master: &File, millis: u16) -> bool {
        use nix::poll::{PollFd, PollFlags, poll};
        use std::os::fd::AsFd;
        let mut fds = [PollFd::new(master.as_fd(), PollFlags::POLLIN)];
        poll(&mut fds, millis).unwrap() == 0
    }

    fn read_header(master: &mut File) {
        use std::io::Read;
        assert!(!silent(master, 3000), "nenhum quadro chegou");
        let mut header = [0; 6];
        master.read_exact(&mut header).unwrap();
        assert_eq!(header, [0, 0, 4, 253, 223, 197]);
    }

    fn read_pixels(master: &mut File) -> Vec<u8> {
        use std::io::Read;
        let mut pixels = vec![0; 320 * 480 * 2];
        master.read_exact(&mut pixels).unwrap();
        pixels
    }

    fn solid_png(dir: &std::path::Path, name: &str, rgb: u32, size: (i32, i32)) -> PathBuf {
        let surface = cairo::ImageSurface::create(cairo::Format::Rgb24, size.0, size.1).unwrap();
        let cr = cairo::Context::new(&surface).unwrap();
        let [_, r, g, b] = rgb.to_be_bytes().map(|c| f64::from(c) / 255.);
        cr.set_source_rgb(r, g, b);
        cr.paint().unwrap();
        let path = dir.join(name);
        surface
            .write_to_png(&mut File::create(&path).unwrap())
            .unwrap();
        path
    }

    fn showing(image: &std::path::Path) -> Settings {
        Settings {
            image: Some(image.into()),
            show_image: true,
            ..Settings::default()
        }
    }

    fn update_until(preview: &mut Preview, what: &str, done: impl Fn(&Preview) -> bool) {
        let ctx = egui::Context::default();
        let started = Instant::now();
        while !done(preview) {
            assert!(started.elapsed() < Duration::from_secs(5), "{what}");
            preview.update(&ctx);
            thread::sleep(Duration::from_millis(10));
        }
    }

    #[test]
    fn image_mode_sends_one_frame_and_resends_only_on_change() {
        use std::io::Read;
        let dir = tempfile::tempdir().unwrap();
        let red = solid_png(dir.path(), "vermelha.png", 0xff0000, (320, 480));
        let blue = solid_png(dir.path(), "azul.png", 0x0000ff, (320, 480));
        let all = |pixels: &[u8], rgb| pixels.as_chunks::<2>().0.iter().all(|p| *p == rgb565(rgb));
        let (master, path) = simulated_port();
        let mut preview = Preview::spawn(move |percent| display::open_at(&path, percent));
        // Dropped before the preview, so a failed assertion does not leave the worker blocked.
        let mut master = master;
        preview.apply(&showing(&red));
        preview.toggle();
        preview.transmission = preview.events.recv_timeout(Duration::from_secs(3)).unwrap();
        assert_eq!(preview.transmission, Transmission::Active);
        let mut setup = [0; 28];
        master.read_exact(&mut setup).unwrap();
        read_header(&mut master);
        assert!(all(&read_pixels(&mut master), 0xff0000));
        assert_eq!(preview.settings().interval, 1);
        assert!(silent(&master, 1500), "a imagem parada foi reenviada");
        // Neither the panel theme nor the pause concerns a still picture.
        preview.set_theme(Theme::Terminal);
        preview.set_interval(3600);
        assert!(silent(&master, 300), "o tema reenviou a imagem");
        preview.set_brightness(100);
        let mut brightness = [0; 6];
        master.read_exact(&mut brightness).unwrap();
        assert_eq!(brightness, [0, 0, 0, 0, 0, 110]);
        assert!(silent(&master, 300), "o brilho reenviou a imagem");
        let choice = |image: &std::path::Path| Settings {
            theme: Theme::Terminal,
            interval: 3600,
            brightness: 100,
            ..showing(image)
        };
        preview.apply(&choice(&blue));
        read_header(&mut master);
        // The sender is blocked on the blue bitmap while the picture changes.
        preview.apply(&choice(&red));
        assert!(all(&read_pixels(&mut master), 0x0000ff));
        read_header(&mut master);
        assert!(all(&read_pixels(&mut master), 0xff0000));
        preview.apply(&Settings {
            show_image: false,
            ..choice(&red)
        });
        read_header(&mut master);
        let pixels = read_pixels(&mut master);
        assert_eq!(pixels[..2], rgb565(Palette::TERMINAL.background));
        assert_eq!(preview.settings().image, Some(red.clone()));
        // Coming back to the same picture sends it again.
        preview.apply(&choice(&red));
        read_header(&mut master);
        assert!(all(&read_pixels(&mut master), 0xff0000));
        // A new start sends the picture once more.
        preview.toggle();
        preview.transmission = preview.events.recv_timeout(Duration::from_secs(3)).unwrap();
        assert_eq!(preview.transmission, Transmission::Idle);
        preview.toggle();
        // Reading before the worker reopens the port would fail.
        preview.transmission = preview.events.recv_timeout(Duration::from_secs(3)).unwrap();
        assert_eq!(preview.transmission, Transmission::Active);
        master.read_exact(&mut setup).unwrap();
        read_header(&mut master);
        assert!(all(&read_pixels(&mut master), 0xff0000));
    }

    #[test]
    fn rejected_image_keeps_the_previous_choice() {
        let dir = tempfile::tempdir().unwrap();
        let good = solid_png(dir.path(), "boa.png", 0xff0000, (320, 480));
        let bad = dir.path().join("foto.jpg");
        std::fs::write(&bad, "não é imagem").unwrap();
        let opened = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let flag = opened.clone();
        let mut preview = Preview::spawn(move |_| {
            flag.store(true, std::sync::atomic::Ordering::SeqCst);
            Err(std::io::Error::other("não deveria abrir"))
        });
        // Without an earlier picture, the panel stays.
        preview.apply(&showing(&bad));
        update_until(&mut preview, "sem aviso", |p| p.notice.is_some());
        assert_eq!(preview.settings(), Settings::default());
        preview.apply(&showing(&good));
        assert_eq!(preview.notice, None);
        preview.apply(&showing(&bad));
        update_until(&mut preview, "sem aviso", |p| p.notice.is_some());
        assert_eq!(preview.settings(), showing(&good));
        assert!(preview.notice.as_ref().unwrap().contains("foto.jpg"));
        assert!(!opened.load(std::sync::atomic::Ordering::SeqCst));
    }

    #[test]
    fn late_rejection_does_not_undo_a_newer_choice() {
        let dir = tempfile::tempdir().unwrap();
        let good = solid_png(dir.path(), "boa.png", 0xff0000, (320, 480));
        let bad = dir.path().join("foto.jpg");
        std::fs::write(&bad, "não é imagem").unwrap();
        let panel = |image: &std::path::Path| Settings {
            show_image: false,
            ..showing(image)
        };
        let mut preview = Preview::spawn(|_| Err(std::io::Error::other("sem porta")));
        preview.apply(&showing(&good));
        // The panel is chosen before the rejection arrives: only the path goes back.
        preview.apply(&showing(&bad));
        preview.apply(&panel(&bad));
        update_until(&mut preview, "sem aviso", |p| p.notice.is_some());
        assert_eq!(preview.settings(), panel(&good));
        // The last request decides, and it was made while the panel was on.
        preview.apply(&showing(&good));
        preview.apply(&showing(&bad));
        preview.apply(&panel(&bad));
        preview.apply(&showing(&bad));
        update_until(&mut preview, "sem aviso", |p| p.notice.is_some());
        assert_eq!(preview.settings(), panel(&good));
    }

    #[test]
    fn saved_image_gets_a_miniature_while_the_panel_is_shown() {
        let dir = tempfile::tempdir().unwrap();
        let photo = solid_png(dir.path(), "salva.png", 0x00ff00, (320, 480));
        let saved = Settings {
            show_image: false,
            ..showing(&photo)
        };
        let (master, path) = simulated_port();
        let mut preview = Preview::spawn(move |percent| display::open_at(&path, percent));
        let mut master = master;
        preview.apply(&saved);
        update_until(&mut preview, "sem miniatura", |p| p.picture.is_some());
        assert_eq!(preview.settings(), saved);
        let View::Ready(texture) = &preview.view else {
            panic!("prévia indisponível")
        };
        assert_eq!(texture.id(), preview.thumbnails[0].id());
        // The LCD still gets the panel.
        preview.set_interval(3600);
        preview.toggle();
        preview.transmission = preview.events.recv_timeout(Duration::from_secs(3)).unwrap();
        let mut setup = [0; 28];
        std::io::Read::read_exact(&mut master, &mut setup).unwrap();
        read_header(&mut master);
        assert_ne!(read_pixels(&mut master)[..2], rgb565(0x00ff00));
    }

    #[test]
    fn choosing_the_same_file_again_reloads_it() {
        let dir = tempfile::tempdir().unwrap();
        let photo = solid_png(dir.path(), "foto.png", 0xff0000, (320, 480));
        let mut preview = Preview::spawn(|_| Err(std::io::Error::other("sem porta")));
        preview.choose_image(photo.clone());
        update_until(&mut preview, "sem imagem", |p| p.picture.is_some());
        assert_eq!(preview.settings(), showing(&photo));
        let first = preview.picture_version;
        solid_png(dir.path(), "foto.png", 0x0000ff, (320, 480));
        preview.choose_image(photo);
        update_until(&mut preview, "não recarregou", |p| {
            p.picture_version != first
        });
    }

    #[test]
    fn large_image_does_not_block_update() {
        let dir = tempfile::tempdir().unwrap();
        let photo = solid_png(dir.path(), "grande.png", 0x00ff00, (4000, 3000));
        let ctx = egui::Context::default();
        let mut preview = Preview::spawn(|_| Err(std::io::Error::other("sem porta")));
        let started = Instant::now();
        preview.apply(&showing(&photo));
        assert!(started.elapsed() < Duration::from_millis(50));
        while preview.picture.is_none() {
            assert!(started.elapsed() < Duration::from_secs(5));
            let call = Instant::now();
            preview.update(&ctx);
            assert!(call.elapsed() < Duration::from_millis(50));
            thread::sleep(Duration::from_millis(5));
        }
        let shown = |preview: &Preview| match &preview.view {
            View::Ready(texture) => texture.id(),
            _ => panic!("prévia indisponível"),
        };
        let picture = preview.picture.as_ref().unwrap().id();
        assert_eq!(shown(&preview), picture);
        // The panels keep their miniatures, and choosing one shows it at once.
        preview.apply(&Settings {
            show_image: false,
            ..showing(&photo)
        });
        assert_eq!(shown(&preview), preview.thumbnails[0].id());
    }

    #[test]
    fn brightness_changes_only_between_complete_frames() {
        use std::io::Read;
        let (mut master, path) = simulated_port();
        let mut preview = Preview::spawn(move |percent| display::open_at(&path, percent));
        assert_eq!(preview.settings().brightness, 20);
        preview.set_brightness(15);
        preview.toggle();
        preview.transmission = preview.events.recv_timeout(Duration::from_secs(3)).unwrap();
        let mut header = [0; 34];
        master.read_exact(&mut header).unwrap();
        // The sender is blocked on the first bitmap while the slider moves.
        preview.set_brightness(0);
        preview.set_brightness(0);
        preview.set_brightness(100);
        let mut pixels = vec![0; 320 * 480 * 2];
        master.read_exact(&mut pixels).unwrap();
        let mut next = [0; 12];
        master.read_exact(&mut next).unwrap();
        // The next update is made of complete rectangles.
        assert_ne!(read_rect(&mut master), WHOLE);
        preview.toggle();
        let stopped = loop {
            if let Ok(event) = preview.events.try_recv() {
                break event;
            }
            if !silent(&master, 50) {
                next_rect(&mut master);
            }
        };
        assert_eq!(stopped, Transmission::Idle);
        assert_eq!(&header[6..12], &[54, 0, 0, 0, 0, 110]);
        assert_eq!(&next[..6], &[63, 192, 0, 0, 0, 110]);
        assert_eq!(&next[6..12], &[0, 0, 0, 0, 0, 110]);
    }

    #[test]
    fn stop_and_close_finish_the_current_frame() {
        use std::io::Read;
        for close in [false, true] {
            let (mut master, path) = simulated_port();
            let device = path.clone();
            let mut preview = Preview::spawn(move |percent| display::open_at(&device, percent));
            preview.toggle();
            preview.transmission = preview.events.recv_timeout(Duration::from_secs(3)).unwrap();
            assert_eq!(preview.transmission, Transmission::Active);
            let mut header = [0; 34];
            master.read_exact(&mut header).unwrap();
            // The PTY buffer is too small for the entire bitmap. Stop while the sender is blocked.
            let done = thread::spawn(move || {
                if !close {
                    preview.toggle();
                    assert_eq!(preview.transmission, Transmission::Stopping);
                    assert_eq!(
                        preview.events.recv_timeout(Duration::from_secs(3)).unwrap(),
                        Transmission::Idle
                    );
                    assert!(preview.frames.try_recv().unwrap().0.is_ok());
                }
                drop(preview);
            });
            let mut pixels = vec![0; 320 * 480 * 2];
            master.read_exact(&mut pixels).unwrap();
            done.join().unwrap();
            assert_eq!(&header[28..], &[0, 0, 4, 253, 223, 197]);
            File::open(path).unwrap().try_lock().unwrap();
        }
    }

    #[test]
    fn interval_starts_at_one_second_and_rejects_zero() {
        let mut preview = Preview::spawn(|_| Err(std::io::Error::other("sem porta")));
        assert_eq!(preview.settings().interval, 1);
        preview.set_interval(0);
        assert_eq!(preview.settings().interval, 1);
        preview.set_interval(5);
        assert_eq!(preview.settings().interval, 5);
        preview.set_interval(0);
        assert_eq!(preview.settings().interval, 5);
    }

    #[test]
    fn interval_changes_during_transmission_and_stop_interrupts_the_pause() {
        use std::io::Read;
        let (mut master, path) = simulated_port();
        let mut preview = Preview::spawn(move |percent| display::open_at(&path, percent));
        preview.toggle();
        preview.transmission = preview.events.recv_timeout(Duration::from_secs(3)).unwrap();
        let mut header = [0; 34];
        master.read_exact(&mut header).unwrap();
        // The sender is blocked on the first bitmap while the pause changes. By then the next
        // update is already late, and even so the new pause must hold it.
        thread::sleep(Duration::from_millis(1200));
        preview.set_interval(3600);
        let mut pixels = vec![0; 320 * 480 * 2];
        master.read_exact(&mut pixels).unwrap();
        assert!(silent(&master, 1500), "a pausa de 1 s não foi substituída");
        // Shortening the pause counts from the start of the previous update.
        preview.set_interval(2);
        assert_ne!(read_rect(&mut master), WHOLE);
        preview.set_interval(3600);
        while !silent(&master, 200) {
            next_rect(&mut master);
        }
        let mut frame = [0; 6];
        assert!(silent(&master, 300));
        let asked = Instant::now();
        preview.toggle();
        assert_eq!(
            preview.events.recv_timeout(Duration::from_secs(1)).unwrap(),
            Transmission::Idle
        );
        assert!(asked.elapsed() < Duration::from_millis(500));
        // Stopping closes the port without starting another frame.
        assert!(!matches!(master.read(&mut frame), Ok(n) if n > 0));
    }

    fn rgb565(rgb: u32) -> [u8; 2] {
        (((rgb >> 8) & 0xf800 | (rgb >> 5) & 0x7e0 | (rgb >> 3) & 31) as u16).to_le_bytes()
    }

    #[test]
    fn theme_change_finishes_the_frame_and_sends_the_next_in_the_new_theme() {
        use std::io::Read;
        let (mut master, path) = simulated_port();
        let mut preview = Preview::spawn(move |percent| display::open_at(&path, percent));
        assert_eq!(preview.settings().theme, Theme::System);
        // A long pause shows the new theme does not wait for the next scheduled frame.
        preview.set_interval(3600);
        preview.toggle();
        preview.transmission = preview.events.recv_timeout(Duration::from_secs(3)).unwrap();
        let mut header = [0; 34];
        master.read_exact(&mut header).unwrap();
        // The sender is blocked on the first bitmap while the theme changes.
        preview.set_theme(Theme::Terminal);
        preview.set_theme(Theme::Terminal);
        // Nor does a pause changed right after the theme hold it.
        preview.set_interval(1800);
        let mut pixels = vec![0; 320 * 480 * 2];
        master.read_exact(&mut pixels).unwrap();
        let terminal = rgb565(Palette::TERMINAL.background);
        assert_ne!(
            pixels[..2],
            terminal,
            "o primeiro quadro mudou de tema no meio"
        );
        read_header(&mut master);
        master.read_exact(&mut pixels).unwrap();
        assert_eq!(pixels[..2], terminal);
        assert_eq!(pixels[pixels.len() - 2..], terminal);
        preview.set_theme(Theme::Batman);
        read_header(&mut master);
        master.read_exact(&mut pixels).unwrap();
        // A clockwise rotation puts the right edge of the dashboard at the bottom.
        let dark = rgb565(Theme::Batman.palette().background);
        assert!(
            pixels[pixels.len() - 640..]
                .as_chunks::<2>()
                .0
                .iter()
                .all(|pixel| *pixel == dark)
        );
        assert_ne!(pixels[..2], dark);
        preview.set_theme(Theme::Terminal);
        read_header(&mut master);
        master.read_exact(&mut pixels).unwrap();
        assert_eq!(pixels[..2], terminal);
        preview.toggle();
        assert_eq!(
            preview.events.recv_timeout(Duration::from_secs(1)).unwrap(),
            Transmission::Idle
        );
    }

    #[test]
    fn thumbnails_share_one_sample_and_switch_the_preview_at_once() {
        let ctx = egui::Context::default();
        let mut preview = Preview::spawn(|_| Err(std::io::Error::other("sem porta")));
        preview.request.send(Command::Refresh).unwrap();
        let (images, _) = preview.frames.recv_timeout(Duration::from_secs(3)).unwrap();
        let images = images.unwrap().panels;
        assert_eq!(images.len(), PANELS.len());
        assert_eq!(images[2].resolution(), [480, 320]);
        let background = |image: &ColorImage| image.pixels()[0].to_array();
        let [r, g, b, _] = background(&images[1]);
        assert_eq!(
            u32::from_be_bytes([0, r, g, b]),
            Palette::TERMINAL.background
        );
        // Only the colors differ: both images come from the same metrics sample. The faint edges
        // of the letters can round to the background in one theme and to a neighbor in the other.
        let letters = |image: &ColorImage| {
            let bg = background(image);
            let far = |p: &Color32| {
                let pairs = p.to_array().into_iter().zip(bg);
                pairs.map(|(a, b)| a.abs_diff(b)).max().unwrap()
            };
            image.pixels().iter().map(far).collect::<Vec<_>>()
        };
        for (index, pair) in letters(&images[0])
            .into_iter()
            .zip(letters(&images[1]))
            .enumerate()
        {
            let same = (pair.0 == 0) == (pair.1 == 0) || pair.0.max(pair.1) <= 3;
            assert!(same, "{}, {}: {pair:?}", index % 320, index / 320);
        }
        let started = Instant::now();
        while preview.thumbnails.is_empty() {
            assert!(started.elapsed() < Duration::from_secs(3));
            preview.update(&ctx);
            thread::sleep(Duration::from_millis(20));
        }
        assert_eq!(preview.thumbnails.len(), PANELS.len());
        let shown = |preview: &Preview| match &preview.view {
            View::Ready(texture) => texture.id(),
            _ => panic!("prévia indisponível"),
        };
        assert_eq!(shown(&preview), preview.thumbnails[0].id());
        preview.set_theme(Theme::Terminal);
        assert_eq!(shown(&preview), preview.thumbnails[1].id());
        preview.set_theme(Theme::Batman);
        assert_eq!(shown(&preview), preview.thumbnails[2].id());
    }

    #[test]
    fn applying_saved_settings_does_not_start_sending() {
        let opened = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let flag = opened.clone();
        let mut preview = Preview::spawn(move |_| {
            flag.store(true, std::sync::atomic::Ordering::SeqCst);
            Err(std::io::Error::other("não deveria abrir"))
        });
        let saved = Settings {
            theme: Theme::Terminal,
            brightness: 70,
            interval: 30,
            ..Settings::default()
        };
        preview.apply(&saved);
        assert_eq!(preview.settings(), saved);
        preview.request.send(Command::Refresh).unwrap();
        let (images, _) = preview.frames.recv_timeout(Duration::from_secs(3)).unwrap();
        assert_eq!(images.unwrap().panels.len(), PANELS.len());
        assert!(preview.events.try_recv().is_err());
        assert_eq!(preview.transmission, Transmission::Idle);
        assert!(!opened.load(std::sync::atomic::Ordering::SeqCst));
    }

    #[test]
    fn busy_port_keeps_preview_alive_and_allows_retry() {
        let (master, path) = simulated_port();
        let owner = File::open(&path).unwrap();
        owner.try_lock().unwrap();
        let mut preview = Preview::spawn(move |percent| display::open_at(&path, percent));
        preview.toggle();
        let event = preview.events.recv_timeout(Duration::from_secs(3)).unwrap();
        assert!(matches!(&event, Transmission::Failed(message) if message.contains("ocupada")));
        preview.transmission = event;
        preview.request.send(Command::Refresh).unwrap();
        assert!(
            preview
                .frames
                .recv_timeout(Duration::from_secs(3))
                .unwrap()
                .0
                .is_ok()
        );
        drop(owner);
        preview.toggle();
        let event = preview.events.recv_timeout(Duration::from_secs(3)).unwrap();
        drop(master);
        assert_eq!(event, Transmission::Active);
    }

    #[test]
    fn preview_matches_png_pixel_for_pixel() {
        let stats = metrics::Stats {
            clock: "17:42:35".into(),
            uptime: "UP 03h 04m".into(),
            cpu: Some(100),
            gpu: Some(42),
            ram: 65,
            memory: "8.1 GiB".into(),
            cpu_temp: "60°C".into(),
            gpu_temp: "55°C".into(),
            memory_total: 0,
        };
        let palette = Palette::default();
        let mut png = Vec::new();
        panel::draw(&stats, &palette)
            .unwrap()
            .write_to_png(&mut png)
            .unwrap();
        let mut decoded = cairo::ImageSurface::create_from_png(&mut png.as_slice()).unwrap();
        let image = render(&mut panel::draw(&stats, &palette).unwrap()).unwrap();
        assert_eq!(image.resolution(), [320, 480]);
        assert_eq!(image.pixels().len(), 320 * 480);
        let data = decoded.data().unwrap();
        for (rgba, word) in image.pixels().iter().zip(data.as_chunks::<4>().0) {
            let [r, g, b, a] = rgba.to_array();
            assert_eq!(a, 255);
            assert_eq!(
                u32::from_be_bytes([0, r, g, b]),
                u32::from_ne_bytes(*word) & 0xffffff
            );
        }
    }

    #[test]
    fn worker_updates_clock_without_usb() {
        let ctx = egui::Context::default();
        let mut preview = Preview::new();
        let mut get_frame = || {
            let _ = ctx.run_ui(Default::default(), |ui| preview.update(ui.ctx()));
            preview
                .frames
                .recv_timeout(Duration::from_secs(3))
                .unwrap()
                .0
                .unwrap()
                .panels
                .swap_remove(0)
        };
        let first = get_frame();
        thread::sleep(Duration::from_millis(1050));
        let second = get_frame();
        let clock = 45 * 320..105 * 320;
        assert_ne!(&first.pixels()[clock.clone()], &second.pixels()[clock]);
    }

    #[test]
    fn resized_preview_stays_visible_and_proportional() {
        check_preview_size([320, 480], 2. / 3.);
        check_preview_size([480, 320], 1.5);
    }

    fn check_preview_size(dimensions: [usize; 2], ratio: f32) {
        let ctx = egui::Context::default();
        let texture = ctx.load_texture(
            "test",
            ColorImage::filled(dimensions, Color32::BLACK),
            TextureOptions::LINEAR,
        );
        let id = texture.id();
        let view = View::Ready(texture);
        for size in [
            egui::vec2(300., 260.),
            egui::vec2(520., 600.),
            egui::vec2(960., 528.),
            egui::vec2(320., 900.),
        ] {
            let output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                    ..Default::default()
                },
                |ui| {
                    crate::ui::show_window(
                        ui,
                        &crate::ui::Screen::new(
                            &view,
                            Some(&Ok(usb::Status::Present("/dev/ttyACM0".into()))),
                            &Transmission::Idle,
                            &[],
                        ),
                        &mut crate::ui::Tab::default(),
                        &mut Settings::default(),
                        &mut Default::default(),
                    );
                },
            );
            let rect = output
                .shapes
                .iter()
                .find_map(|shape| match &shape.shape {
                    egui::Shape::Mesh(mesh) if mesh.texture_id == id => {
                        let bounds = mesh.calc_bounds();
                        assert!(shape.clip_rect.contains_rect(bounds));
                        Some(bounds)
                    }
                    _ => None,
                })
                .unwrap();
            assert!((rect.aspect_ratio() - ratio).abs() < 0.001);
            for shape in &output.shapes {
                if let egui::Shape::Text(text) = &shape.shape {
                    assert!(!rect.intersects(text.visual_bounding_rect()));
                }
            }
        }
    }

    /// A folder whose moods all have two large frames, red and then blue.
    fn sprite_folder() -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        let strip = cairo::ImageSurface::create(cairo::Format::ARgb32, 240, 60).unwrap();
        let cr = cairo::Context::new(&strip).unwrap();
        for (x, red, blue) in [(0., 1., 0.), (120., 0., 1.)] {
            cr.set_source_rgb(red, 0., blue);
            cr.rectangle(x, 0., 120., 60.);
            cr.fill().unwrap();
        }
        for name in ["parado", "andando", "furioso"] {
            let mut file = File::create(dir.path().join(format!("{name}.png"))).unwrap();
            strip.write_to_png(&mut file).unwrap();
        }
        std::fs::write(
            dir.path().join("sprites.toml"),
            "parado = 2\nandando = 2\nfurioso = 2\n",
        )
        .unwrap();
        dir
    }

    /// Reads one complete rectangle: x, y, width and height.
    fn read_rect(master: &mut File) -> [usize; 4] {
        assert!(!silent(master, 3000), "nenhum retângulo chegou");
        next_rect(master).unwrap()
    }

    /// Nothing comes between two rectangles once the port is closed.
    fn next_rect(master: &mut File) -> Option<[usize; 4]> {
        use std::io::Read;
        let mut header = [0; 6];
        master.read_exact(&mut header).ok()?;
        assert_eq!(header[5], 197);
        let packed = header[..5].iter().fold(0u64, |p, b| p << 8 | u64::from(*b));
        let [x, y, right, bottom] = [30, 20, 10, 0].map(|s| (packed >> s & 1023) as usize);
        let (w, h) = (right + 1 - x, bottom + 1 - y);
        let mut pixels = vec![0; w * h * 2];
        master.read_exact(&mut pixels).unwrap();
        Some([x, y, w, h])
    }

    const WHOLE: [usize; 4] = [0, 0, 320, 480];

    fn start_on(master: &mut File, path: PathBuf, sprites: &Path, settings: &Settings) -> Preview {
        let mut preview = Preview::with_sprites(
            move |percent| display::open_at(&path, percent),
            Some(sprites.into()),
        );
        preview.apply(settings);
        preview.toggle();
        preview.transmission = preview.events.recv_timeout(Duration::from_secs(3)).unwrap();
        assert_eq!(preview.transmission, Transmission::Active);
        std::io::Read::read_exact(master, &mut [0; 28]).unwrap();
        preview
    }

    /// Reads every rectangle in the background and notes when each one arrived.
    fn record_rects(mut master: File) -> Arc<std::sync::Mutex<Vec<Instant>>> {
        let arrivals = Arc::new(std::sync::Mutex::new(Vec::new()));
        let noted = arrivals.clone();
        thread::spawn(move || {
            while next_rect(&mut master).is_some() {
                noted.lock().unwrap().push(Instant::now());
            }
        });
        arrivals
    }

    fn all_miniatures(preview: &Preview) -> bool {
        preview.thumbnails.len() == PANELS.len()
            && preview.picture.is_some()
            && preview.sprite.is_some()
    }

    #[test]
    fn reattached_window_gets_all_miniatures_back() {
        let sprites = sprite_folder();
        let dir = tempfile::tempdir().unwrap();
        let red = solid_png(dir.path(), "vermelha.png", 0xff0000, (320, 480));
        // A long pause: the worker draws once, so the new window must reuse that drawing.
        let settings = Settings {
            image: Some(red),
            interval: 60,
            ..Settings::default()
        };
        let (mut master, path) = simulated_port();
        let mut preview = start_on(&mut master, path, sprites.path(), &settings);
        let _arrivals = record_rects(master);
        let first = egui::Context::default();
        preview.attach(&first);
        let started = Instant::now();
        while !all_miniatures(&preview) {
            assert!(
                started.elapsed() < Duration::from_secs(5),
                "primeira janela"
            );
            preview.update(&first);
            thread::sleep(Duration::from_millis(10));
        }
        preview.detach();
        assert!(preview.thumbnails.is_empty() && preview.picture.is_none());
        assert!(preview.sprite.is_none());
        for _ in 0..3 {
            preview.poll();
            thread::sleep(Duration::from_millis(300));
        }
        let second = egui::Context::default();
        preview.attach(&second);
        preview.update(&second);
        assert!(
            all_miniatures(&preview),
            "a janela nova ficou sem miniaturas"
        );
        assert!(matches!(preview.view, View::Ready(_)));
    }

    #[test]
    fn windowless_sending_does_not_block_or_pile_up() {
        let settings = Settings {
            theme: Theme::Terminal,
            ..Settings::default()
        };
        let (mut master, path) = simulated_port();
        let mut preview = start_on(&mut master, path, Path::new("/nao-existe"), &settings);
        let arrivals = record_rects(master);
        preview.detach();
        let started = Instant::now();
        while started.elapsed() < Duration::from_secs(5) {
            preview.poll();
            thread::sleep(Duration::from_millis(200));
        }
        let times = arrivals.lock().unwrap().clone();
        let mut updates: Vec<Instant> = Vec::new();
        // The pieces of one update arrive together; a new update starts after a quiet gap.
        for time in times {
            if updates
                .last()
                .is_none_or(|last| time - *last > Duration::from_millis(500))
            {
                updates.push(time);
            }
        }
        assert!(updates.len() >= 4, "{} atualizações", updates.len());
        let longest = updates.windows(2).map(|w| w[1] - w[0]).max().unwrap();
        assert!(longest < Duration::from_millis(1500), "{longest:?}");
        preview.toggle();
        let stopping = Instant::now();
        while preview.transmission != Transmission::Idle {
            assert!(stopping.elapsed() < Duration::from_secs(3), "não parou");
            preview.poll();
            thread::sleep(Duration::from_millis(20));
        }
    }

    fn sprite_settings() -> Settings {
        Settings {
            theme: Theme::Sprite,
            ..Settings::default()
        }
    }

    #[test]
    fn sprite_theme_sends_a_full_frame_then_small_ones() {
        let sprites = sprite_folder();
        let (master, path) = simulated_port();
        let mut master = master;
        let _preview = start_on(&mut master, path, sprites.path(), &sprite_settings());
        let mut master = master;
        assert_eq!(read_rect(&mut master), WHOLE);
        for _ in 0..3 {
            let [_, _, w, h] = read_rect(&mut master);
            assert!(w * h < 320 * 480 / 2, "{w} × {h}");
        }
    }

    #[test]
    fn themes_without_seconds_send_nothing_while_nothing_changes() {
        // Side by side, since most of this test is waiting.
        thread::scope(|scope| {
            let quiet = |theme: &Theme| {
                theme.shows_usage() || theme.shows_weather() || theme.shows_containers()
            };
            for theme in PANELS.into_iter().filter(quiet) {
                scope.spawn(move || quiet_while_nothing_changes(theme));
            }
        });
    }

    fn city(name: &str) -> City {
        City {
            name: name.into(),
            region: String::new(),
            latitude: 0.,
            longitude: 0.,
        }
    }

    #[test]
    fn weather_is_asked_only_for_its_themes_or_an_open_window() {
        let dir = tempfile::tempdir().unwrap();
        let (asked, questions) = mpsc::channel();
        let forecast = weather::Watcher::start(dir.path().join("w.json"), move |city| {
            let _ = asked.send(city.name.clone());
            Err("sem rede".into())
        });
        let mut preview = Preview::start(
            |_| Err(std::io::Error::other("sem porta")),
            None,
            None,
            Some(forecast),
            None,
        );
        let quiet = || questions.recv_timeout(Duration::from_millis(150)).is_err();
        let question = || questions.recv_timeout(Duration::from_secs(5)).unwrap();
        let mut settings = Settings {
            city: Some(city("A")),
            ..Settings::default()
        };
        preview.apply(&settings);
        assert_eq!(preview.settings().city, Some(city("A")));
        assert!(quiet(), "sem ninguém olhando");
        settings.theme = Theme::Estacao;
        // A picture on display hides the theme.
        settings.image = Some("/nao-existe.png".into());
        settings.show_image = true;
        assert!(!watches_weather(&settings, false) && watches_weather(&settings, true));
        settings.show_image = false;
        preview.apply(&settings);
        assert_eq!(question(), "A");
        settings.theme = Theme::Terminal;
        settings.city = Some(city("B"));
        preview.apply(&settings);
        assert!(quiet(), "tema sem tempo");
        // The window shows the miniature of every theme.
        preview.attach(&egui::Context::default());
        assert_eq!(question(), "B");
        preview.detach();
        settings.city = Some(city("C"));
        preview.apply(&settings);
        assert!(quiet(), "janela fechada");
    }

    #[test]
    fn containers_are_read_only_when_visible_and_reach_the_miniature() {
        let (asked, questions) = mpsc::channel();
        let containers = podman::Watcher::start(move |_| {
            let _ = asked.send(());
            Ok(r#"[{"Id":"a","Names":["a"],"State":"exited","Status":"","ExitCode":0}]"#.into())
        });
        let mut preview = Preview::start(
            |_| Err(std::io::Error::other("sem porta")),
            None,
            None,
            None,
            Some(containers),
        );
        let mut settings = Settings::default();
        preview.apply(&settings);
        let quiet = questions.recv_timeout(Duration::from_millis(150)).is_err();
        assert!(quiet, "sem ninguém olhando");
        settings.theme = Theme::Focas;
        settings.show_image = true;
        assert!(!watches_containers(&settings, false) && watches_containers(&settings, true));
        settings.show_image = false;
        preview.apply(&settings);
        questions.recv_timeout(Duration::from_secs(5)).unwrap();
        settings.theme = Theme::Terminal;
        preview.apply(&settings);
        assert!(!preview.counted, "tema sem contêineres");
        // The window shows the miniature of every theme.
        let ctx = egui::Context::default();
        preview.attach(&ctx);
        assert!(preview.counted);
        // The ice of the first seal, where the open water is until the answer.
        let index = PANELS.iter().position(|t| *t == Theme::Focas).unwrap();
        let limit = Instant::now() + Duration::from_secs(10);
        loop {
            preview.update(&ctx);
            let ice = Color32::from_rgb(0xe9, 0xf4, 0xf6);
            let panel = preview.latest.panels.get(index);
            if panel.is_some_and(|image| image[(80, 147)] == ice) {
                break;
            }
            assert!(Instant::now() < limit, "a foca não apareceu");
            thread::sleep(Duration::from_millis(20));
        }
        preview.detach();
        assert!(!preview.counted, "janela fechada");
    }

    #[test]
    fn weather_answer_reaches_the_miniature() {
        let dir = tempfile::tempdir().unwrap();
        let (release, answers) = mpsc::channel::<()>();
        let answer = r#"{"current": {"temperature_2m": 24, "apparent_temperature": 26,
            "relative_humidity_2m": 86, "weather_code": 61, "is_day": 1,
            "wind_speed_10m": 22, "wind_direction_10m": 225},
            "hourly": {"time": []}, "daily": {"time": []}}"#;
        let forecast = weather::Watcher::start(dir.path().join("w.json"), move |_| {
            let _ = answers.recv();
            Ok(answer.into())
        });
        let mut preview = Preview::start(
            |_| Err(std::io::Error::other("sem porta")),
            None,
            None,
            Some(forecast),
            None,
        );
        let ctx = egui::Context::default();
        preview.attach(&ctx);
        preview.apply(&Settings {
            theme: Theme::Estacao,
            city: Some(city("A")),
            ..Settings::default()
        });
        // The red of the thermometer above its bulb.
        let index = PANELS.iter().position(|t| *t == Theme::Estacao).unwrap();
        let limit = Instant::now() + Duration::from_secs(10);
        let mut wait_for = |filled: bool| loop {
            preview.update(&ctx);
            let red = preview
                .latest
                .panels
                .get(index)
                .map(|image| image[(49, 240)] == Color32::from_rgb(0xc4, 0x26, 0x2b));
            if red == Some(filled) {
                break;
            }
            assert!(Instant::now() < limit, "{filled}: {red:?}");
            thread::sleep(Duration::from_millis(20));
        };
        wait_for(false);
        release.send(()).unwrap();
        wait_for(true);
    }

    fn quiet_while_nothing_changes(theme: Theme) {
        let (mut master, path) = simulated_port();
        let settings = Settings {
            theme,
            ..Settings::default()
        };
        let _preview = start_on(&mut master, path, Path::new("/nao-existe"), &settings);
        let mut master = master;
        assert_eq!(read_rect(&mut master), WHOLE);
        let started = Instant::now();
        let mut area = 0;
        while started.elapsed() < Duration::from_millis(2500) {
            if !silent(&master, 50) {
                let [_, _, w, h] = next_rect(&mut master).unwrap();
                area += w * h;
            }
        }
        // The minute can turn during the test. Then only the clock is sent.
        assert!(area < 320 * 480 / 10, "{area} pixels");
    }

    #[test]
    fn panels_tick_every_second_and_send_only_what_changed() {
        // Themes without seconds on the clock have nothing to send every second.
        for theme in [Theme::System, Theme::Terminal, Theme::Batman] {
            let (mut master, path) = simulated_port();
            let settings = Settings {
                theme,
                ..Settings::default()
            };
            let _preview = start_on(&mut master, path, Path::new("/nao-existe"), &settings);
            // Dropped before the preview, so a failure does not leave the worker blocked.
            let mut master = master;
            assert_eq!(read_rect(&mut master), WHOLE);
            // The first update may come at once, to catch up with the clock.
            let mut ticks: Vec<Instant> = Vec::new();
            let mut area = 0;
            let started = Instant::now();
            while started.elapsed() < Duration::from_millis(4500) {
                if silent(&master, 50) {
                    continue;
                }
                let now = Instant::now();
                if ticks
                    .last()
                    .is_none_or(|t| now - *t > Duration::from_millis(400))
                {
                    ticks.push(now);
                }
                let [_, _, w, h] = next_rect(&mut master).unwrap();
                area += w * h;
            }
            let name = theme.name();
            assert!((4..=6).contains(&ticks.len()), "{name}: {}", ticks.len());
            for pair in ticks[1..].windows(2) {
                let gap = (pair[1] - pair[0]).as_millis();
                assert!((850..1150).contains(&gap), "{name}: {gap} ms");
            }
            assert!(area / ticks.len() < 320 * 480 / 4, "{name}: {area} pixels");
        }
    }

    #[test]
    fn coming_back_to_the_sprite_redraws_the_whole_screen() {
        let sprites = sprite_folder();
        let photo = solid_png(sprites.path(), "foto.png", 0x00ff00, (320, 480));
        let (mut master, path) = simulated_port();
        let mut preview = start_on(&mut master, path, sprites.path(), &sprite_settings());
        // Dropped before the preview, so a failure does not leave the worker blocked.
        let mut master = master;
        let until_whole = |master: &mut File| {
            for _ in 0..40 {
                if read_rect(master) == WHOLE {
                    return;
                }
            }
            panic!("a tela inteira não chegou");
        };
        until_whole(&mut master);
        for other in [
            Settings {
                theme: Theme::Terminal,
                interval: 3600,
                ..Settings::default()
            },
            Settings {
                theme: Theme::Sprite,
                ..showing(&photo)
            },
        ] {
            preview.apply(&other);
            until_whole(&mut master);
            assert!(silent(&master, 600), "a animação continuou");
            preview.apply(&Settings {
                image: other.image,
                ..sprite_settings()
            });
            assert_eq!(read_rect(&mut master), WHOLE);
            assert_ne!(read_rect(&mut master), WHOLE);
        }
        // Something else may have been drawn on the LCD before a new start.
        preview.toggle();
        while preview.events.try_recv().is_err() {
            if !silent(&master, 20) {
                next_rect(&mut master);
            }
        }
        preview.transmission = Transmission::Idle;
        preview.toggle();
        preview.transmission = preview.events.recv_timeout(Duration::from_secs(3)).unwrap();
        assert_eq!(preview.transmission, Transmission::Active);
        std::io::Read::read_exact(&mut master, &mut [0; 28]).unwrap();
        assert_eq!(read_rect(&mut master), WHOLE);
    }

    #[test]
    fn miniatures_missed_by_a_busy_window_are_not_lost() {
        let sprites = sprite_folder();
        let mut preview = Preview::with_sprites(
            |_| Err(std::io::Error::other("sem porta")),
            Some(sprites.path().into()),
        );
        preview.apply(&sprite_settings());
        let next = || {
            let (frame, _) = preview.frames.recv_timeout(Duration::from_secs(3)).unwrap();
            frame.unwrap().panels.len()
        };
        assert_eq!(next(), PANELS.len());
        // The second sample finds an unread frame in the way.
        thread::sleep(Duration::from_millis(1400));
        assert_eq!(next(), 0);
        assert_eq!(next(), PANELS.len());
    }

    #[test]
    fn sprite_preview_animates_without_usb() {
        let sprites = sprite_folder();
        let opened = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let flag = opened.clone();
        let mut preview = Preview::with_sprites(
            move |_| {
                flag.store(true, std::sync::atomic::Ordering::SeqCst);
                Err(std::io::Error::other("não deveria abrir"))
            },
            Some(sprites.path().into()),
        );
        preview.apply(&sprite_settings());
        let started = Instant::now();
        let (mut frames, mut panels) = (Vec::new(), 0);
        while started.elapsed() < Duration::from_millis(2300) {
            let (frame, _) = preview.frames.recv_timeout(Duration::from_secs(3)).unwrap();
            let frame = frame.unwrap();
            panels += usize::from(!frame.panels.is_empty());
            frames.push(frame.sprite.unwrap().pixels()[100 * 320 + 160]);
        }
        assert!((8..=15).contains(&frames.len()), "{}", frames.len());
        assert!(frames.windows(2).any(|pair| pair[0] != pair[1]));
        // The other miniatures keep their slower pace.
        assert!((2..=3).contains(&panels), "{panels}");
        update_until(&mut preview, "sem textura", |p| p.sprite.is_some());
        let View::Ready(texture) = &preview.view else {
            panic!("prévia indisponível")
        };
        assert_eq!(texture.id(), preview.sprite.as_ref().unwrap().id());
        assert!(!opened.load(std::sync::atomic::Ordering::SeqCst));
    }

    #[test]
    fn sprite_has_a_still_miniature_while_another_theme_is_shown() {
        let sprites = sprite_folder();
        let preview = Preview::with_sprites(
            |_| Err(std::io::Error::other("sem porta")),
            Some(sprites.path().into()),
        );
        for _ in 0..2 {
            preview.request.send(Command::Refresh).unwrap();
            let (frame, _) = preview.frames.recv_timeout(Duration::from_secs(3)).unwrap();
            let image = frame.unwrap().sprite.unwrap();
            assert_eq!(image.pixels()[100 * 320 + 160], Color32::RED);
        }
        assert!(
            preview
                .frames
                .recv_timeout(Duration::from_millis(500))
                .is_err()
        );
    }

    #[test]
    fn missing_sprites_keep_the_previous_theme() {
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().join("sprites");
        let mut preview = Preview::with_sprites(
            |_| Err(std::io::Error::other("sem porta")),
            Some(folder.clone()),
        );
        preview.set_theme(Theme::Terminal);
        preview.set_theme(Theme::Sprite);
        update_until(&mut preview, "sem aviso", |p| p.notice.is_some());
        assert_eq!(preview.settings().theme, Theme::Terminal);
        let notice = preview.notice.clone().unwrap();
        assert!(notice.contains(folder.to_str().unwrap()), "{notice}");
        assert!(preview.theme_rejected);
        // A late answer does not undo a newer choice.
        preview.set_theme(Theme::Sprite);
        preview.set_theme(Theme::System);
        let late = preview
            .theme_rejections
            .recv_timeout(Duration::from_secs(3))
            .unwrap();
        preview.reject_theme(late);
        assert_eq!(preview.settings().theme, Theme::System);
        assert_eq!(preview.notice, None);
    }

    #[test]
    fn stop_during_the_animation_finishes_the_rectangle() {
        use std::io::Read;
        let sprites = sprite_folder();
        let (mut master, path) = simulated_port();
        let device = path.clone();
        let mut preview = start_on(&mut master, path, sprites.path(), &sprite_settings());
        // Dropped before the preview, so a failure does not leave the worker blocked.
        let mut master = master;
        assert_eq!(read_rect(&mut master), WHOLE);
        // The rectangle is larger than the PTY buffer, so the sender is blocked on it.
        let mut header = [0; 6];
        master.read_exact(&mut header).unwrap();
        preview.toggle();
        assert_eq!(preview.transmission, Transmission::Stopping);
        let mut pixels = vec![0; 240 * 120 * 2];
        master.read_exact(&mut pixels).unwrap();
        assert_eq!(header[5], 197);
        // Pieces of the same step may still follow, each one complete.
        while preview.events.try_recv().is_err() {
            if !silent(&master, 50) {
                next_rect(&mut master);
            }
        }
        File::open(device).unwrap().try_lock().unwrap();
    }
}
