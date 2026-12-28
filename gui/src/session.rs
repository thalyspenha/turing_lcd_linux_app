//! What lives between windows: sending to the LCD, the preferences and the window's choices.

use crate::{
    cities::CitySearch,
    config, picker,
    preview::{Preview, Settings},
    tray,
    ui::Tab,
};
use std::sync::mpsc::Receiver;

/// How the app opens.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// Only the tray icon, already sending to the LCD.
    Tray,
    /// The window, waiting for Iniciar, as before the tray existed.
    Window,
}

pub fn mode(mut args: impl Iterator<Item = String>) -> Result<Mode, String> {
    match (args.next().as_deref(), args.next()) {
        (None, _) => Ok(Mode::Tray),
        (Some("--janela"), None) => Ok(Mode::Window),
        _ => Err("Uso: turing-gui [--janela]".into()),
    }
}

/// What the tray icon and a second launch ask for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Request {
    Open,
    Toggle,
    Quit,
}

pub struct Session {
    pub preview: Preview,
    pub preferences: config::Store,
    pub tab: Tab,
    /// Answer of the file chooser while it is open.
    pub picker: Option<Receiver<picker::Choice>>,
    pub search: CitySearch,
    pub quit: bool,
    /// The tray icon. Without it, closing the window ends the app.
    pub tray: Option<tray::Link>,
}

impl Session {
    pub fn open(mode: Mode) -> Self {
        let (preferences, settings, warning) = config::Store::open(config::path());
        Self::with_preview(Preview::new(), mode, preferences, &settings, warning)
    }

    pub fn with_preview(
        mut preview: Preview,
        mode: Mode,
        preferences: config::Store,
        settings: &Settings,
        warning: Option<String>,
    ) -> Self {
        preview.apply(settings);
        // Only the tray starts sending by itself. The window waits for Iniciar.
        if mode == Mode::Tray {
            preview.toggle();
        }
        let mut session = Self {
            preview,
            preferences,
            tab: Tab::holding(settings),
            picker: None,
            search: CitySearch::default(),
            quit: false,
            tray: None,
        };
        if let Some(warning) = warning {
            session.warn(warning);
        }
        session
    }

    /// Returns whether the window should open.
    pub fn handle(&mut self, request: Request) -> bool {
        match request {
            Request::Open => return true,
            Request::Toggle => self.preview.toggle(),
            Request::Quit => self.quit = true,
        }
        false
    }

    /// Shows a preference problem in the warning row, below any transmission error.
    pub fn warn(&mut self, message: String) {
        eprintln!("{message}");
        self.preview.notice = Some(message);
    }

    /// Keeps the tray menu in step with the transmission.
    pub fn sync_tray(&mut self) {
        if let Some(tray) = &mut self.tray {
            tray.sync(&self.preview.transmission);
        }
    }

    pub fn save(&mut self) {
        self.preferences.theme_rejected = self.preview.theme_rejected;
        if let Some(error) = self.preferences.keep(self.preview.settings()) {
            eprintln!("{error}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::preview::Transmission;

    fn args(list: &[&str]) -> impl Iterator<Item = String> {
        list.iter()
            .map(|arg| (*arg).to_string())
            .collect::<Vec<_>>()
            .into_iter()
    }

    #[test]
    fn mode_defaults_to_tray() {
        assert_eq!(mode(args(&[])), Ok(Mode::Tray));
    }

    #[test]
    fn janela_flag_opens_window() {
        assert_eq!(mode(args(&["--janela"])), Ok(Mode::Window));
    }

    #[test]
    fn unknown_argument_is_rejected() {
        for wrong in [&["--outra"][..], &["--janela", "x"], &["janela"]] {
            assert_eq!(mode(args(wrong)), Err("Uso: turing-gui [--janela]".into()));
        }
    }

    fn without_port() -> Preview {
        Preview::spawn(|_| Err(std::io::Error::other("sem porta")))
    }

    fn opened(mode: Mode) -> (tempfile::TempDir, Session) {
        let dir = tempfile::tempdir().unwrap();
        let (store, settings, warning) = config::Store::open(Some(dir.path().join("config.toml")));
        let session = Session::with_preview(without_port(), mode, store, &settings, warning);
        (dir, session)
    }

    #[test]
    fn tray_mode_starts_sending() {
        let (_dir, session) = opened(Mode::Tray);
        assert!(matches!(
            session.preview.transmission,
            Transmission::Starting | Transmission::Failed(_)
        ));
        let (_dir, session) = opened(Mode::Window);
        assert_eq!(session.preview.transmission, Transmission::Idle);
    }

    #[test]
    fn requests_open_toggle_and_quit() {
        let (_dir, mut session) = opened(Mode::Window);
        assert!(session.handle(Request::Open));
        assert!(!session.handle(Request::Toggle));
        assert_eq!(session.preview.transmission, Transmission::Starting);
        assert!(!session.quit);
        assert!(!session.handle(Request::Quit));
        assert!(session.quit);
    }

    #[test]
    fn quit_finishes_the_current_frame() {
        use std::io::Read;
        let (mut master, path) = crate::preview::tests::simulated_port();
        let device = path.clone();
        let preview = Preview::spawn(move |percent| turing::display::open_at(&device, percent));
        let dir = tempfile::tempdir().unwrap();
        let (store, settings, _) = config::Store::open(Some(dir.path().join("config.toml")));
        let mut session = Session::with_preview(preview, Mode::Tray, store, &settings, None);
        // The PTY answers with an I/O error until the worker opens the port.
        let started = std::time::Instant::now();
        while session.preview.transmission != Transmission::Active {
            assert!(
                started.elapsed() < std::time::Duration::from_secs(3),
                "não iniciou"
            );
            session.preview.poll();
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        let mut header = [0; 34];
        master.read_exact(&mut header).unwrap();
        // The PTY buffer is too small for the entire bitmap. Quit while the sender is blocked.
        let done = std::thread::spawn(move || {
            session.handle(Request::Quit);
            session.save();
            drop(session);
        });
        let mut pixels = vec![0; 320 * 480 * 2];
        master.read_exact(&mut pixels).unwrap();
        done.join().unwrap();
        assert_eq!(&header[28..], &[0, 0, 4, 253, 223, 197]);
        // The worker closed the port: nothing else is waiting to be written.
        std::fs::File::open(path).unwrap().try_lock().unwrap();
    }
}
