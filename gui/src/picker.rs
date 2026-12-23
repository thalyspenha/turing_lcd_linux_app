//! The system file chooser, opened through the desktop portal without blocking the window.

use std::{
    path::{Path, PathBuf},
    sync::{
        Once,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver},
    },
    thread,
};

#[derive(Debug, PartialEq)]
pub enum Choice {
    Picked(PathBuf),
    Cancelled,
    Unavailable,
}

/// `rfd` answers `None` both for a cancelled dialog and for a missing portal.
/// Only its error log tells them apart: it reports zenity, its last resort, when that fails too.
struct Log;

static FAILED: AtomicBool = AtomicBool::new(false);

impl log::Log for Log {
    fn enabled(&self, metadata: &log::Metadata) -> bool {
        metadata.level() == log::Level::Error
    }

    fn log(&self, record: &log::Record) {
        if !self.enabled(record.metadata()) {
            return;
        }
        let message = record.args().to_string();
        if record.target().starts_with("rfd") && message.contains("zenity") {
            FAILED.store(true, Ordering::SeqCst);
        }
        eprintln!("{}: {message}", record.target());
    }

    fn flush(&self) {}
}

/// Opens the chooser in its own thread, starting in `folder` when given. Open one at a time.
pub fn open(ctx: eframe::egui::Context, folder: Option<&Path>) -> Receiver<Choice> {
    static LOGGER: Once = Once::new();
    LOGGER.call_once(|| {
        if log::set_logger(&Log).is_ok() {
            log::set_max_level(log::LevelFilter::Error);
        }
    });
    let mut dialog = rfd::FileDialog::new()
        .set_title("Escolher imagem")
        // The portal matches extensions by case, and many cameras write them in capitals.
        .add_filter("Imagens", &["png", "jpg", "jpeg", "PNG", "JPG", "JPEG"]);
    if let Some(folder) = folder {
        dialog = dialog.set_directory(folder);
    }
    let (answer, choice) = mpsc::channel();
    thread::spawn(move || {
        FAILED.store(false, Ordering::SeqCst);
        let result = match dialog.pick_file() {
            Some(path) => Choice::Picked(path),
            None if FAILED.load(Ordering::SeqCst) => Choice::Unavailable,
            None => Choice::Cancelled,
        };
        let _ = answer.send(result);
        ctx.request_repaint();
    });
    choice
}

/// What to do without a chooser. The window toolkit only receives dropped files under X11.
pub fn unavailable(wayland: bool) -> &'static str {
    if wayland {
        "Seletor de arquivos indisponível. Instale o xdg-desktop-portal e o xdg-desktop-portal-gtk."
    } else {
        "Seletor de arquivos indisponível. Arraste a imagem para a janela."
    }
}

pub fn on_wayland() -> bool {
    std::env::var_os("WAYLAND_DISPLAY").is_some_and(|name| !name.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Runs only as a child process of the test below, with no portal and no zenity within reach.
    #[test]
    #[ignore]
    fn child_without_portal() {
        let answer = open(eframe::egui::Context::default(), None)
            .recv_timeout(std::time::Duration::from_secs(10))
            .unwrap();
        assert_eq!(answer, Choice::Unavailable);
    }

    #[test]
    fn missing_portal_is_not_mistaken_for_a_cancelled_dialog() {
        let output = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--ignored",
                "--exact",
                "picker::tests::child_without_portal",
            ])
            .env("DBUS_SESSION_BUS_ADDRESS", "unix:path=/nao/existe")
            .env("PATH", "/nao/existe")
            .output()
            .unwrap();
        let text = String::from_utf8_lossy(&output.stdout);
        assert!(output.status.success(), "{text}");
        assert!(text.contains("1 passed"), "{text}");
    }

    #[test]
    fn advice_matches_what_the_session_supports() {
        assert!(unavailable(false).contains("Arraste a imagem"));
        assert!(!unavailable(true).contains("Arraste"));
        assert!(unavailable(true).contains("xdg-desktop-portal"));
    }
}
