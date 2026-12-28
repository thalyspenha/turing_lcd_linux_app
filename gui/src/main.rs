mod cities;
mod config;
mod instance;
mod picker;
mod preview;
mod session;
mod theme;
mod tray;
mod ui;
use preview::Repaint;
use session::{Mode, Request, Session};
use ui::{Screen, show_window};

use eframe::egui::{self, Vec2, ViewportCommand};
use std::{
    path::PathBuf,
    process::ExitCode,
    sync::mpsc::{self, Receiver, RecvTimeoutError, TryRecvError},
    time::Duration,
};
use winit::{
    application::ApplicationHandler,
    event::{StartCause, WindowEvent},
    event_loop::{ActiveEventLoop, EventLoop},
    platform::run_on_demand::EventLoopExtRunOnDemand,
    window::WindowId,
};

/// One window. Closing it leaves the session, and sending to the LCD, running.
struct Turing<'a> {
    session: &'a mut Session,
    theme: theme::DesktopTheme,
    requests: &'a Receiver<Request>,
}

impl Turing<'_> {
    /// Opens the file chooser once and collects its answer on a later repaint.
    fn pick_image(&mut self, ctx: &egui::Context, asked: bool) {
        let session = &mut *self.session;
        if let Some(picker) = &session.picker {
            let choice = match picker.try_recv() {
                Ok(choice) => choice,
                Err(TryRecvError::Empty) => return,
                Err(TryRecvError::Disconnected) => picker::Choice::Unavailable,
            };
            session.picker = None;
            match choice {
                picker::Choice::Picked(path) => session.preview.choose_image(path),
                picker::Choice::Cancelled => {}
                picker::Choice::Unavailable => {
                    session.preview.notice = Some(picker::unavailable(picker::on_wayland()).into());
                }
            }
        } else if asked {
            let current = session.preview.settings().image;
            let folder = current.as_deref().and_then(|path| path.parent());
            session.picker = Some(picker::open(ctx.clone(), folder));
        }
    }

    /// Requests from the tray reach the open window here.
    fn answer(&mut self, ctx: &egui::Context) {
        for request in self.requests.try_iter() {
            if self.session.handle(request) {
                ctx.send_viewport_cmd(ViewportCommand::Focus);
            }
            if self.session.quit {
                ctx.send_viewport_cmd(ViewportCommand::Close);
            }
        }
    }
}

impl eframe::App for Turing<'_> {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = &ui.ctx().clone();
        self.answer(ctx);
        self.theme.refresh(ctx);
        let session = &mut *self.session;
        session.preview.update(ctx);
        if let Some(path) = dropped_file(ctx) {
            session.preview.choose_image(path);
        }
        session.search.poll();
        let mut settings = session.preview.settings();
        let preview = &session.preview;
        let screen = Screen {
            sprite: preview.sprite.as_ref(),
            picture: preview.picture.as_ref(),
            notice: preview.notice.as_deref(),
            ..Screen::new(
                &preview.view,
                preview.usb.as_ref(),
                &preview.transmission,
                &preview.thumbnails,
            )
        };
        let clicks = show_window(
            ui,
            &screen,
            &mut session.tab,
            &mut settings,
            &mut session.search,
        );
        session.preview.apply(&settings);
        if clicks.search_city {
            session.search.ask(ctx, turing::weather::search);
        }
        if clicks.toggle {
            session.preview.toggle();
        }
        self.pick_image(ctx, clicks.choose_image);
        let session = &mut *self.session;
        session.preferences.theme_rejected = session.preview.theme_rejected;
        // Save once the slider or field is released, not on every step of a drag.
        if !ctx.input(|i| i.pointer.any_down())
            && let Some(error) = session.preferences.keep(session.preview.settings())
        {
            session.warn(error);
        }
        session.sync_tray();
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.session.preview.detach();
        self.session.save();
    }
}

fn dropped_file(ctx: &egui::Context) -> Option<PathBuf> {
    ctx.input(|i| {
        i.raw
            .dropped_files
            .iter()
            .map(|file| file.path().to_path_buf())
            .next()
    })
}

fn window_options() -> eframe::NativeOptions {
    eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Turing")
            // Matches StartupWMClass in the launcher entry written by bin/install.
            .with_app_id("turing")
            .with_inner_size(Vec2::new(760., 600.))
            .with_min_inner_size(Vec2::new(300., 260.))
            .with_resizable(true),
        // Wayland stops asking for frames while the window is out of sight. With vsync, the swap
        // would wait for one forever and the desktop would report the window as not responding.
        // eframe already skips the blocking swap on Wayland; this keeps X11 the same.
        glow_options: eframe::egui_glow::GlowConfiguration {
            vsync: false,
            ..Default::default()
        },
        ..Default::default()
    }
}

/// Shows the window until it is closed. The session keeps sending in the meantime.
/// Wayland cannot hide a window, so closing it destroys it and the next one is made anew.
fn show(
    session: &mut Session,
    requests: &Receiver<Request>,
    wake: &Repaint,
    event_loop: &mut EventLoop<eframe::UserEvent>,
) -> Result<(), String> {
    let mut app = eframe::create_native(
        "Turing",
        window_options(),
        Box::new(|cc| {
            wake.set(cc.egui_ctx.clone());
            session.preview.attach(&cc.egui_ctx);
            Ok(Box::new(Turing {
                session,
                theme: theme::DesktopTheme::new(&cc.egui_ctx),
                requests,
            }))
        }),
        event_loop,
    );
    let shown = event_loop.run_app_on_demand(&mut app);
    wake.clear();
    drop(app);
    // winit destroys a dropped window only on a later turn of its loop.
    let destroyed = event_loop.run_app_on_demand(&mut OneTurn);
    shown.and(destroyed).map_err(|error| error.to_string())
}

/// Runs the event loop once, then leaves it.
struct OneTurn;

impl ApplicationHandler<eframe::UserEvent> for OneTurn {
    fn new_events(&mut self, event_loop: &ActiveEventLoop, _cause: StartCause) {
        event_loop.exit();
    }

    fn resumed(&mut self, _event_loop: &ActiveEventLoop) {}

    fn window_event(&mut self, _: &ActiveEventLoop, _: WindowId, _: WindowEvent) {}
}

fn main() -> ExitCode {
    let mode = match session::mode(std::env::args().skip(1)) {
        Ok(mode) => mode,
        Err(usage) => {
            eprintln!("{usage}");
            return ExitCode::from(2);
        }
    };
    let (ask, requests) = mpsc::channel();
    // Wakes the open window when the tray or a second launch asks for something.
    let wake = Repaint::default();
    let _instance = match instance::claim(instance::NAME, ask.clone(), wake.clone()) {
        instance::Claim::First(guard) => guard,
        instance::Claim::Running => {
            return match instance::ask_open(instance::NAME) {
                Ok(()) => ExitCode::SUCCESS,
                Err(error) => {
                    eprintln!("{error}");
                    ExitCode::FAILURE
                }
            };
        }
    };
    let mut event_loop = match EventLoop::with_user_event().build() {
        Ok(event_loop) => event_loop,
        Err(error) => {
            eprintln!("Não foi possível conectar à sessão gráfica: {error}");
            return ExitCode::FAILURE;
        }
    };
    let mut session = Session::open(mode);
    session.tray = tray::Link::spawn(ask, wake.clone());
    // Without an icon the app would run out of sight, so the window opens.
    let mut open = mode == Mode::Window || session.tray.is_none();
    let mut status = ExitCode::SUCCESS;
    while !session.quit {
        if std::mem::take(&mut open) {
            if let Err(error) = show(&mut session, &requests, &wake, &mut event_loop) {
                eprintln!("Não foi possível abrir a janela: {error}");
                status = ExitCode::FAILURE;
                break;
            }
            if session.tray.is_none() {
                break;
            }
            continue;
        }
        match requests.recv_timeout(Duration::from_millis(250)) {
            Ok(request) => open = session.handle(request),
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => break,
        }
        session.preview.poll();
        session.sync_tray();
    }
    session.save();
    // Dropping the preview lets the current frame finish before the port closes.
    drop(session);
    status
}

#[cfg(test)]
mod tests {
    use super::*;

    /// With vsync, a hidden Wayland window blocks inside `swap_buffers` and stops responding.
    #[test]
    fn hidden_window_does_not_wait_for_the_compositor() {
        assert!(!window_options().glow_options.vsync);
    }

    #[derive(Debug)]
    struct Dropped(PathBuf);

    impl egui::DroppedFile for Dropped {
        fn path(&self) -> &std::path::Path {
            &self.0
        }

        fn bytes(&self) -> Result<Vec<u8>, String> {
            Err("não usado".into())
        }
    }

    #[test]
    fn first_dropped_file_is_taken() {
        let ctx = egui::Context::default();
        let raw = egui::RawInput {
            dropped_files: ["/tmp/a b.jpg", "/tmp/c.png"]
                .map(|path| std::sync::Arc::new(Dropped(path.into())) as egui::DroppedFileHandle)
                .into(),
            ..Default::default()
        };
        let mut found = None;
        let _ = ctx.run_ui(raw, |ui| found = dropped_file(ui.ctx()));
        assert_eq!(found, Some("/tmp/a b.jpg".into()));
        let _ = ctx.run_ui(egui::RawInput::default(), |ui| {
            found = dropped_file(ui.ctx())
        });
        assert_eq!(found, None);
    }
}
