use eframe::egui::{self, Color32, Stroke};
use notify::{RecommendedWatcher, RecursiveMode, Watcher};
use std::{
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};
use turing::palette::Palette;

fn rgb(value: u32) -> Color32 {
    Color32::from_rgb((value >> 16) as u8, (value >> 8) as u8, value as u8)
}

fn luminance(color: Color32) -> f32 {
    let [r, g, b, _] = egui::Rgba::from(color).to_array();
    0.2126 * r + 0.7152 * g + 0.0722 * b
}

fn contrast(a: Color32, b: Color32) -> f32 {
    let (a, b) = (luminance(a), luminance(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

fn readable_on(bg: Color32) -> Color32 {
    if contrast(bg, Color32::BLACK) > contrast(bg, Color32::WHITE) {
        Color32::BLACK
    } else {
        Color32::WHITE
    }
}

fn apply(ctx: &egui::Context, colors: Palette) {
    let bg = rgb(colors.background);
    let mut fg = rgb(colors.foreground);
    if contrast(bg, fg) < 4.5 {
        fg = readable_on(bg);
    }
    let mut accent = rgb(colors.accent);
    if contrast(bg, accent) < 3.0 {
        accent = fg;
    }
    let on_accent = readable_on(accent);
    let dark = luminance(bg) < luminance(fg);
    ctx.set_theme(if dark {
        egui::Theme::Dark
    } else {
        egui::Theme::Light
    });
    let mut visuals = if dark {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };
    visuals.panel_fill = bg;
    visuals.window_fill = bg;
    visuals.widgets.noninteractive.fg_stroke.color = fg;
    visuals.selection.bg_fill = accent;
    visuals.selection.stroke.color = on_accent;
    let widgets = &mut visuals.widgets;
    for state in [
        &mut widgets.inactive,
        &mut widgets.hovered,
        &mut widgets.active,
        &mut widgets.open,
    ] {
        state.bg_fill = accent;
        state.weak_bg_fill = accent;
        state.fg_stroke.color = on_accent;
        state.bg_stroke = Stroke::NONE;
    }
    widgets.hovered.bg_stroke = Stroke::new(1.5_f32, fg);
    widgets.active.bg_stroke = Stroke::new(2.0_f32, bg);
    ctx.set_visuals(visuals);
}

pub struct DesktopTheme {
    path: Option<PathBuf>,
    dirty: Arc<AtomicBool>,
    watcher: Option<RecommendedWatcher>,
}

impl DesktopTheme {
    pub fn new(ctx: &egui::Context) -> Self {
        Self::from_path(ctx, Palette::omarchy_path())
    }

    fn from_path(ctx: &egui::Context, path: Option<PathBuf>) -> Self {
        let mut theme = Self {
            path,
            dirty: Arc::new(AtomicBool::new(true)),
            watcher: None,
        };
        theme.refresh(ctx);
        theme
    }

    pub fn refresh(&mut self, ctx: &egui::Context) {
        if !self.dirty.swap(false, Ordering::Relaxed) {
            return;
        }
        let Some(path) = self.path.as_deref() else {
            apply(ctx, Palette::default());
            return;
        };
        self.watcher = match watch(path, ctx.clone(), self.dirty.clone()) {
            Ok(watcher) => Some(watcher),
            Err(e) => {
                eprintln!("Não foi possível acompanhar o tema do Omarchy: {e}");
                None
            }
        };
        apply(ctx, Palette::load(path));
    }
}

fn watch(
    path: &Path,
    ctx: egui::Context,
    dirty: Arc<AtomicBool>,
) -> notify::Result<RecommendedWatcher> {
    let target = path.to_owned();
    let mut watcher =
        notify::recommended_watcher(move |result: notify::Result<notify::Event>| match result {
            Ok(event)
                if !event.kind.is_access() && event.paths.iter().any(|p| target.starts_with(p)) =>
            {
                dirty.store(true, Ordering::Relaxed);
                ctx.request_repaint();
            }
            Err(e) => eprintln!("Erro ao acompanhar o tema do Omarchy: {e}"),
            _ => {}
        })?;
    // Omarchy can replace the entire theme directory or its symlink.
    for dir in path.ancestors().skip(1).filter(|p| p.is_dir()).take(3) {
        watcher.watch(dir, RecursiveMode::NonRecursive)?;
    }
    Ok(watcher)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        fs, thread,
        time::{Duration, Instant},
    };

    fn check(ctx: &egui::Context, bg: u32, fg: u32, accent: u32, dark: bool) {
        let style = ctx.global_style();
        let v = &style.visuals;
        assert_eq!(v.dark_mode, dark);
        assert_eq!(v.panel_fill, rgb(bg));
        assert_eq!(v.text_color(), rgb(fg));
        assert_eq!(v.selection.bg_fill, rgb(accent));
        for state in [&v.widgets.inactive, &v.widgets.hovered, &v.widgets.active] {
            assert_eq!(state.weak_bg_fill, rgb(accent));
            assert!(contrast(state.weak_bg_fill, state.text_color()) >= 4.5);
        }
    }

    #[test]
    fn window_renders_desktop_colors() {
        let ctx = egui::Context::default();
        for (background, foreground, accent) in [
            (0x282828, 0xd4be98, 0x7daea3),
            (0xffffff, 0x121212, 0x2244cc),
        ] {
            apply(
                &ctx,
                Palette {
                    background,
                    foreground,
                    accent,
                    ..Default::default()
                },
            );
            let view = crate::preview::View::Ready(ctx.load_texture(
                "teste",
                egui::ColorImage::filled([320, 480], Color32::GRAY),
                egui::TextureOptions::LINEAR,
            ));
            let usb = Ok(turing::usb::Status::Present("/dev/ttyACM0".into()));
            let output = ctx.run_ui(egui::RawInput::default(), |ui| {
                crate::ui::show_window(
                    ui,
                    &crate::ui::Screen::new(
                        &view,
                        Some(&usb),
                        &crate::preview::Transmission::Idle,
                        &[],
                    ),
                    &mut crate::ui::Tab::default(),
                    &mut crate::preview::Settings::default(),
                    &mut Default::default(),
                );
            });
            let meshes = ctx.tessellate(output.shapes, output.pixels_per_point);
            for expected in [
                rgb(background),
                rgb(foreground),
                rgb(accent),
                readable_on(rgb(accent)),
            ] {
                assert!(
                    meshes.iter().any(|primitive| match &primitive.primitive {
                        egui::epaint::Primitive::Mesh(mesh) =>
                            mesh.vertices.iter().any(|v| v.color == expected),
                        _ => false,
                    }),
                    "Missing rendered color {expected:?}"
                );
            }
        }
    }

    #[test]
    fn missing_or_low_contrast_theme_is_readable() {
        let ctx = egui::Context::default();
        let _theme = DesktopTheme::from_path(&ctx, None);
        check(&ctx, 0x10141c, 0xe2e8f0, 0x61dafb, true);
        apply(
            &ctx,
            Palette {
                background: 0xffffff,
                foreground: 0xeeeeee,
                accent: 0xffffff,
                ..Default::default()
            },
        );
        check(&ctx, 0xffffff, 0, 0, false);
    }

    #[test]
    fn live_theme_follows_directory_replacement() {
        let dir = tempfile::tempdir().unwrap();
        let current = dir.path().join("current");
        let theme = current.join("theme");
        fs::create_dir_all(&theme).unwrap();
        let path = theme.join("colors.toml");
        let ctx = egui::Context::default();
        let mut desktop = DesktopTheme::from_path(&ctx, Some(path.clone()));
        check(&ctx, 0x10141c, 0xe2e8f0, 0x61dafb, true);
        let mut refresh = || {
            let deadline = Instant::now() + Duration::from_secs(2);
            while !desktop.dirty.load(Ordering::Relaxed) {
                assert!(Instant::now() < deadline, "No theme change notification");
                thread::sleep(Duration::from_millis(10));
            }
            desktop.refresh(&ctx);
        };
        fs::write(
            &path,
            "background = #ffffff\nforeground = #121212\naccent = #2244cc",
        )
        .unwrap();
        refresh();
        check(&ctx, 0xffffff, 0x121212, 0x2244cc, false);
        fs::rename(&theme, current.join("previous")).unwrap();
        fs::create_dir(&theme).unwrap();
        fs::write(
            &path,
            "background = #282828\nforeground = #d4be98\naccent = #7daea3",
        )
        .unwrap();
        refresh();
        check(&ctx, 0x282828, 0xd4be98, 0x7daea3, true);
        fs::remove_file(path).unwrap();
        refresh();
        check(&ctx, 0x10141c, 0xe2e8f0, 0x61dafb, true);
    }
}
