//! Everything the window draws: the preview with its controls, and one tab per group of options.

use crate::{
    cities::CitySearch,
    config,
    preview::{self, Settings, Transmission, View},
};
use eframe::egui::{
    self, Align2, Color32, FontId, Galley, Pos2, Rect, Response, RichText, Sense, Stroke,
    StrokeKind, TextureHandle, Ui, UiBuilder, Vec2, epaint::text::LayoutJob, pos2, vec2,
};
use std::{io, path::Path, sync::Arc};
use turing::{palette::Theme, panel, usb::Status, weather::City};

const PORTRAIT: Vec2 = vec2(panel::WIDTH as f32, panel::HEIGHT as f32);
const CHOOSE: &str = "Escolher imagem…";

/// What the window draws, apart from the settings it can change.
pub struct Screen<'a> {
    pub view: &'a View,
    pub usb: Option<&'a io::Result<Status>>,
    pub transmission: &'a Transmission,
    pub thumbnails: &'a [TextureHandle],
    pub sprite: Option<&'a TextureHandle>,
    pub picture: Option<&'a TextureHandle>,
    pub notice: Option<&'a str>,
}

impl<'a> Screen<'a> {
    pub fn new(
        view: &'a View,
        usb: Option<&'a io::Result<Status>>,
        transmission: &'a Transmission,
        thumbnails: &'a [TextureHandle],
    ) -> Self {
        Self {
            view,
            usb,
            transmission,
            thumbnails,
            sprite: None,
            picture: None,
            notice: None,
        }
    }

    fn miniature(&self, theme: Theme) -> Option<&'a TextureHandle> {
        if theme == Theme::Sprite {
            return self.sprite;
        }
        let index = preview::PANELS.iter().position(|t| *t == theme)?;
        self.thumbnails.get(index)
    }

    fn landscape(&self) -> bool {
        matches!(self.view, View::Ready(texture) if texture.aspect_ratio() > 1.)
    }
}

#[derive(Debug, Default, PartialEq)]
pub struct Clicks {
    pub toggle: bool,
    pub choose_image: bool,
    /// The name in the city field should be searched.
    pub search_city: bool,
}

/// The group of options in sight. It never changes what goes to the LCD.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Tab {
    #[default]
    Themes,
    Picture,
    Adjustments,
}

impl Tab {
    const ALL: [Self; 3] = [Self::Themes, Self::Picture, Self::Adjustments];

    /// The tab of what is on display.
    pub fn holding(settings: &Settings) -> Self {
        if settings.show_image {
            Self::Picture
        } else {
            Self::Themes
        }
    }

    fn name(self) -> &'static str {
        match self {
            Self::Themes => "Temas",
            Self::Picture => "Imagem",
            Self::Adjustments => "Ajustes",
        }
    }
}

/// Where the fixed parts of the window go, below the header.
struct Places {
    preview: Rect,
    /// What is on display and the button that sends it.
    bar: Rect,
    options: Rect,
}

impl Places {
    /// Narrowest column that still shows the themes with their descriptions.
    const OPTIONS: f32 = 240.;

    /// `row` is the height of the bar.
    fn new(area: Rect, row: f32, gap: f32) -> Self {
        if area.height() > area.width() * 1.6 {
            let height = ((area.height() - row) * 0.5 - gap).min(area.width() * 1.5);
            let preview = area.with_max_y(area.top() + height);
            let bar = area
                .with_min_y(preview.bottom() + gap)
                .with_max_y(preview.bottom() + gap + row);
            return Self {
                preview,
                bar,
                options: area.with_min_y(bar.bottom() + gap),
            };
        }
        let gutter = gap * 2.;
        let room = area.width() - gutter;
        let height = area.height() - row - gap;
        let width = (room - Self::OPTIONS).max(room * 0.42).min(height / 1.5);
        let preview = Rect::from_min_size(
            pos2(area.right() - width, area.top()),
            vec2(width, width * 1.5),
        );
        let options = area.with_max_x(preview.left() - gutter);
        // A small preview has no room for the bar under it, so the bar takes the bottom row.
        if width < 200. {
            let bar = area.with_min_y(area.bottom() - row);
            let options = options.with_max_y(bar.top() - gap);
            let preview = preview.translate(vec2(0., (height - preview.height()) / 2.));
            return Self {
                preview,
                bar,
                options,
            };
        }
        let bar = preview
            .with_min_y(preview.bottom() + gap)
            .with_max_y(preview.bottom() + gap + row);
        Self {
            preview,
            bar,
            options,
        }
    }
}

pub fn show_window(
    root: &mut Ui,
    screen: &Screen,
    tab: &mut Tab,
    settings: &mut Settings,
    search: &mut CitySearch,
) -> Clicks {
    let ctx = &root.ctx().clone();
    let mut clicks = Clicks::default();
    if ctx.input(|i| i.key_pressed(egui::Key::Q)) && !typing(ctx) {
        close(ctx);
    }
    let size = ctx.content_rect().size();
    let small = size.x < 400. || size.y < 340.;
    let (margin, gap, row) = if small {
        (8., 6., 32.)
    } else {
        (14., 10., 40.)
    };
    let frame = egui::Frame::central_panel(&ctx.global_style()).inner_margin(margin);
    egui::CentralPanel::default().frame(frame).show(root, |ui| {
        ui.spacing_mut().item_spacing.y = gap;
        header(ui, screen.usb);
        warning(ui, screen, if size.y < 400. { 1 } else { 3 });
        let places = Places::new(ui.available_rect_before_wrap(), row, gap);
        show_preview(ui, places.preview, screen);
        clicks.toggle = send_bar(ui, places.bar, screen, settings);
        if places.bar.top() > places.options.bottom() {
            // The options scroll right above the bar.
            ui.painter().hline(
                places.options.x_range(),
                places.bar.top() - gap / 2.,
                hairline(ui),
            );
        }
        let tabs = places.options.with_max_y(places.options.top() + row - 8.);
        tab_row(ui, tabs, tab);
        let body = places.options.with_min_y(tabs.bottom() + gap);
        let mut ui = ui.new_child(UiBuilder::new().max_rect(body));
        ui.spacing_mut().scroll = egui::style::ScrollStyle::thin();
        // The accent belongs to what is selected, not to the scroll bar.
        let style = ui.style().clone();
        let text = ui.visuals().text_color();
        let visuals = ui.visuals_mut();
        visuals.extreme_bg_color = Color32::TRANSPARENT;
        visuals.widgets.inactive.bg_fill = text.gamma_multiply(0.35);
        visuals.widgets.hovered.bg_fill = text.gamma_multiply(0.6);
        visuals.widgets.active.bg_fill = text.gamma_multiply(0.6);
        let needs_city = *tab == Tab::Themes
            && settings.theme.shows_weather()
            && !settings.show_image
            && settings.city.is_none();
        if needs_city {
            let size = vec2(ui.available_width(), 28.);
            if outlined_button(&mut ui, size, "Escolha a cidade em Ajustes").clicked() {
                *tab = Tab::Adjustments;
            }
        }
        let height = ui.available_height();
        egui::ScrollArea::vertical()
            .id_salt(tab.name())
            .auto_shrink(false)
            .show(&mut ui, |ui| {
                ui.set_style(style);
                match tab {
                    Tab::Themes => {
                        let reveal = appeared(ui, needs_city);
                        themes(ui, height, reveal, screen, settings);
                    }
                    Tab::Picture => {
                        clicks.choose_image = picture(ui, body.height(), screen, settings);
                    }
                    Tab::Adjustments => {
                        clicks.search_city = adjustments(ui, screen, settings, search);
                    }
                }
            });
    });
    clicks
}

fn close(ctx: &egui::Context) {
    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
}

/// Whether the keyboard is writing in a field. Other focused widgets do not take letters.
fn typing(ctx: &egui::Context) -> bool {
    ctx.memory(|memory| memory.focused())
        .is_some_and(|id| egui::TextEdit::load_state(ctx, id).is_some())
}

fn accent(ui: &Ui) -> Color32 {
    ui.visuals().selection.bg_fill
}

fn muted(ui: &Ui) -> Color32 {
    ui.visuals().text_color().gamma_multiply(0.8)
}

fn hairline(ui: &Ui) -> Stroke {
    Stroke::new(1.0_f32, ui.visuals().text_color().gamma_multiply(0.2))
}

/// Text that fits `size`, ending in an ellipsis when it has to.
fn elided(ui: &Ui, text: &str, font: f32, color: Color32, size: Vec2) -> Arc<Galley> {
    let mut job = LayoutJob::simple(text.into(), FontId::proportional(font), color, size.x);
    job.wrap.max_rows = ((size.y / (font * 1.2)) as usize).max(1);
    // File names have no spaces to break at.
    job.wrap.break_anywhere = job.wrap.max_rows == 1;
    ui.fonts_mut(|fonts| fonts.layout_job(job))
}

/// Outlined controls leave the accent fill to the main action and to what is selected.
fn outlined(ui: &mut Ui) {
    let text = ui.visuals().text_color();
    let panel = ui.visuals().panel_fill;
    let accent = accent(ui);
    let visuals = ui.visuals_mut();
    // A field being typed in keeps its text readable over the selection.
    visuals.extreme_bg_color = panel;
    visuals.selection.bg_fill = accent.gamma_multiply(0.4);
    visuals.selection.stroke = Stroke::new(1.5_f32, accent);
    let widgets = &mut visuals.widgets;
    for (state, fill, stroke) in [
        (&mut widgets.inactive, 0., 0.4),
        (&mut widgets.hovered, 0.1, 0.8),
        (&mut widgets.active, 0.2, 1.),
    ] {
        state.weak_bg_fill = text.gamma_multiply(fill);
        state.bg_fill = state.weak_bg_fill;
        state.bg_stroke = Stroke::new(1.0_f32, text.gamma_multiply(stroke));
        state.fg_stroke.color = text;
    }
}

fn outlined_button(ui: &mut Ui, size: Vec2, label: &str) -> Response {
    ui.scope(|ui| {
        outlined(ui);
        ui.add_sized(size, egui::Button::new(label))
    })
    .inner
}

fn display_icon(ui: &mut Ui) {
    let (area, _) = ui.allocate_exact_size(vec2(22.0, 32.0), Sense::hover());
    let painter = ui.painter();
    let center = area.center();
    let frame = Rect::from_center_size(center, vec2(20.0, 30.0));
    let accent = accent(ui);
    painter.rect_filled(frame, 4.0, accent);
    painter.rect_filled(frame.shrink(2.0), 2.0, ui.visuals().panel_fill);
    let trace = [
        (-19., 2.),
        (-10., 2.),
        (-5., -13.),
        (2., 12.),
        (8., -4.),
        (12., 2.),
        (19., 2.),
    ];
    for pair in trace.windows(2) {
        let point = |(x, y)| center + vec2(x, y) * 0.34_f32;
        painter.line_segment(
            [point(pair[0]), point(pair[1])],
            Stroke::new(1.4_f32, accent),
        );
    }
}

/// State of the connection, its port and what to make of it.
fn connection(usb: Option<&io::Result<Status>>) -> (&'static str, Option<&Path>, String) {
    match usb {
        None => ("Verificando…", None, "Procurando a tela Turing.".into()),
        Some(Ok(Status::Absent)) => (
            "Tela ausente",
            None,
            "Confira a conexão USB da tela.".into(),
        ),
        Some(Ok(Status::MissingPort(path))) => (
            "Porta não visível",
            Some(path),
            "Tela detectada, mas a porta não está visível neste ambiente.".into(),
        ),
        Some(Ok(Status::Present(path))) => (
            "Porta presente",
            Some(path),
            "A porta está visível. A disponibilidade é verificada ao iniciar o envio.".into(),
        ),
        Some(Err(error)) => ("Erro de detecção", None, error.to_string()),
    }
}

fn header(ui: &mut Ui, usb: Option<&io::Result<Status>>) {
    let width = ui.available_width();
    let row = vec2(width, 32.);
    ui.allocate_ui_with_layout(
        row,
        egui::Layout::right_to_left(egui::Align::Center),
        |ui| {
            if outlined_button(ui, vec2(92., 28.), "Fechar (Q)").clicked() {
                close(ui.ctx());
            }
            let rest = vec2(ui.available_width(), row.y);
            ui.allocate_ui_with_layout(
                rest,
                egui::Layout::left_to_right(egui::Align::Center),
                |ui| {
                    display_icon(ui);
                    if width >= 380. {
                        ui.label(RichText::new("Turing").size(22.));
                        ui.add_space(6.);
                    }
                    let (state, port, hint) = connection(usb);
                    let label = match port.filter(|_| width >= 470.) {
                        Some(port) => format!("USB · {state} · {}", port.display()),
                        None => format!("USB · {state}"),
                    };
                    let label = RichText::new(label).size(13.).color(muted(ui));
                    ui.add(egui::Label::new(label).truncate())
                        .on_hover_text(hint);
                },
            );
        },
    );
}

fn warning(ui: &mut Ui, screen: &Screen, rows: usize) {
    let message = match screen.transmission {
        Transmission::Failed(error) => error,
        _ => match screen.notice {
            Some(notice) => notice,
            None => return,
        },
    };
    const PAD: Vec2 = vec2(10., 5.);
    let text = ui.visuals().text_color();
    let title = ui
        .painter()
        .layout_no_wrap("Aviso".into(), FontId::proportional(14.), accent(ui));
    let indent = PAD.x + title.size().x + 8.;
    let room = vec2(
        ui.available_width() - indent - PAD.x,
        14. * 1.2 * rows as f32 + 0.5,
    );
    let body = elided(ui, message, 14., text, room);
    let size = vec2(ui.available_width(), body.size().y + PAD.y * 2.);
    let (area, response) = ui.allocate_exact_size(size, Sense::hover());
    let painter = ui.painter();
    painter.rect_filled(area, 4., accent(ui).gamma_multiply(0.14));
    painter.galley(area.min + PAD, title, text);
    painter.galley(area.min + vec2(indent, PAD.y), body, text);
    response.on_hover_text(message);
}

/// The largest rectangle with the proportions of `native` in the middle of `slot`.
fn fit(native: Vec2, slot: Rect) -> Rect {
    let scale = (slot.size() / native).min_elem();
    Rect::from_center_size(slot.center(), native * scale)
}

fn paint_texture(ui: &Ui, texture: &TextureHandle, area: Rect) {
    ui.painter().image(
        texture.id(),
        area,
        Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
        Color32::WHITE,
    );
}

fn show_preview(ui: &mut Ui, slot: Rect, screen: &Screen) {
    let native = match screen.view {
        View::Ready(texture) => texture.resolution_vec2(),
        _ => PORTRAIT,
    };
    let area = fit(native, slot);
    // The frame lights up while the LCD is receiving what it shows.
    let stroke = if *screen.transmission == Transmission::Active {
        Stroke::new(2.0_f32, accent(ui))
    } else {
        Stroke::new(1.0_f32, ui.visuals().text_color().gamma_multiply(0.35))
    };
    ui.painter()
        .rect_stroke(area.expand(2.), 4., stroke, StrokeKind::Outside);
    match screen.view {
        View::Ready(texture) => paint_texture(ui, texture, area),
        View::Loading => {
            ui.put(area, egui::Spinner::new().size(24.).color(accent(ui)));
        }
        View::Error(message) => {
            let text = ui.visuals().text_color();
            let inner = area.shrink(8.);
            let body = elided(ui, message, 14., text, inner.size());
            ui.painter().galley(inner.min, body, text);
            ui.interact(area, ui.scope_id().with("erro"), Sense::hover())
                .on_hover_text(message);
        }
    }
}

/// Names what is on display next to the button that sends it. Returns whether it was clicked.
fn send_bar(ui: &mut Ui, bar: Rect, screen: &Screen, settings: &Settings) -> bool {
    let present = matches!(screen.usb, Some(Ok(Status::Present(_))));
    let (label, enabled) = match screen.transmission {
        Transmission::Idle | Transmission::Failed(_) => {
            ("Iniciar", present && matches!(screen.view, View::Ready(_)))
        }
        Transmission::Active => ("Parar", true),
        Transmission::Starting => ("Iniciando…", false),
        Transmission::Stopping => ("Parando…", false),
    };
    let status = match (screen.transmission, screen.view) {
        (_, View::Error(_)) => "Prévia indisponível",
        (Transmission::Active, _) => "Enviando ao LCD",
        (Transmission::Stopping, _) => "Finalizando envio",
        (_, View::Ready(_)) => "Prévia ao vivo",
        (_, View::Loading) => "Carregando…",
    };
    let name = match &settings.image {
        Some(path) if settings.show_image => format!("Imagem {}", file_name(path)),
        _ => format!("Tema {}", settings.theme.name()),
    };
    let button = Rect::from_min_max(bar.right_top() - vec2(96., 0.), bar.right_bottom());
    let room = vec2(button.left() - bar.left() - 8., 18.);
    let name = elided(ui, &name, 15., ui.visuals().text_color(), room);
    let status = elided(ui, status, 13., muted(ui), room);
    let top = bar.center().y - (name.size().y + status.size().y + 1.) / 2.;
    let below = pos2(bar.left(), top + name.size().y + 1.);
    ui.painter()
        .galley(pos2(bar.left(), top), name, Color32::PLACEHOLDER);
    ui.painter().galley(below, status, Color32::PLACEHOLDER);
    ui.scope_builder(UiBuilder::new().max_rect(button), |ui| {
        ui.add_enabled_ui(enabled, |ui| {
            let label = RichText::new(label).size(15.);
            ui.add_sized(button.size(), egui::Button::new(label))
                .clicked()
        })
        .inner
    })
    .inner
}

fn file_name(path: &Path) -> String {
    path.file_name()
        .unwrap_or(path.as_os_str())
        .to_string_lossy()
        .into_owned()
}

fn tab_row(ui: &mut Ui, row: Rect, tab: &mut Tab) {
    let text = ui.visuals().text_color();
    let font = FontId::proportional(if row.width() < 200. { 14. } else { 16. });
    let names = Tab::ALL.map(|each| {
        ui.painter()
            .layout_no_wrap(each.name().into(), font.clone(), text)
    });
    let taken: f32 = names.iter().map(|name| name.size().x).sum();
    let gap = ((row.width() - taken) / 2.).clamp(4., 24.);
    ui.painter()
        .hline(row.x_range(), row.bottom() - 0.5, hairline(ui));
    let mut left = row.left();
    for (each, name) in Tab::ALL.into_iter().zip(names) {
        let area = Rect::from_min_size(pos2(left, row.top()), vec2(name.size().x, row.height()));
        left = area.right() + gap;
        let response = ui
            .interact(
                area.expand2(vec2(gap / 2., 0.)),
                ui.scope_id().with(each.name()),
                Sense::click(),
            )
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        if response.clicked() {
            *tab = each;
        }
        let selected = *tab == each;
        let lit = selected || response.hovered() || response.has_focus();
        let color = if lit { text } else { muted(ui) };
        let line = match (selected, lit) {
            (true, _) => Stroke::new(3.0_f32, accent(ui)),
            (_, true) => Stroke::new(3.0_f32, text.gamma_multiply(0.4)),
            _ => Stroke::NONE,
        };
        ui.painter().hline(area.x_range(), row.bottom() - 1.5, line);
        let pos = Align2::LEFT_CENTER.anchor_size(area.left_center() - vec2(0., 2.), name.size());
        ui.painter()
            .galley_with_override_text_color(pos.min, name, color);
        if response.has_focus() {
            focus_ring(ui, area.expand2(vec2(3., -2.)));
        }
    }
}

fn focus_ring(ui: &Ui, area: Rect) {
    let stroke = Stroke::new(1.0_f32, ui.visuals().text_color());
    ui.painter()
        .rect_stroke(area, 4., stroke, StrokeKind::Inside);
}

/// Background and outline of something that can be put on display.
fn card(ui: &Ui, area: Rect, response: &Response, selected: bool) {
    let text = ui.visuals().text_color();
    let (fill, stroke) = if selected {
        (
            accent(ui).gamma_multiply(0.14),
            Stroke::new(2.0_f32, accent(ui)),
        )
    } else if response.hovered() {
        (
            text.gamma_multiply(0.07),
            Stroke::new(1.0_f32, text.gamma_multiply(0.7)),
        )
    } else {
        (
            Color32::TRANSPARENT,
            Stroke::new(1.0_f32, text.gamma_multiply(0.2)),
        )
    };
    ui.painter()
        .rect(area, 6., fill, stroke, StrokeKind::Inside);
    if response.has_focus() {
        focus_ring(ui, area.shrink(3.));
    }
}

/// The height of the miniatures.
const MINIATURE: f32 = 120.;

fn description(theme: Theme) -> &'static str {
    match theme {
        Theme::System => "Relógio e métricas no visual padrão.",
        Theme::Terminal => "Relógio e métricas em verde, como num terminal.",
        Theme::Sprite => "Personagem na selva que reage ao uso da CPU.",
        Theme::Batman => "Métricas em Gotham. Gire a tela 90° para a esquerda.",
        Theme::Ampulhetas => "Quanto resta do Claude e do Codex.",
        Theme::Cupom => "Quanto você gastou no Claude e no Codex.",
        Theme::Cassete => "Métricas numa fita. Gire a tela 90° para a esquerda.",
        Theme::Planta => "Métricas na placa-mãe. Gire a tela 90° para a esquerda.",
        Theme::Estacao => "O tempo na sua cidade. Gire a tela 90° para a esquerda.",
        Theme::Linha => "As próximas 24 horas. Gire a tela 90° para a esquerda.",
        Theme::Boletim => "O tempo numa primeira página de jornal.",
        Theme::Focas => "Seus contêineres do Podman, em focas.",
        Theme::Quadro => "Seus contêineres do Podman, num quadro de luz.",
    }
}

/// Where the themes about the weather look. Returns whether the written name should be searched.
fn city(ui: &mut Ui, settings: &mut Settings, search: &mut CitySearch) -> bool {
    let mut ask = false;
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.y = 4.;
        let (text, width) = (ui.visuals().text_color(), ui.available_width());
        let chosen = match &settings.city {
            Some(city) => place(city),
            None => "Escolha a cidade".into(),
        };
        const BUTTON: f32 = 84.;
        let gap = ui.spacing().item_spacing.x;
        if settings.city.is_some() {
            // The city chosen before, and the search only for who wants another one.
            ui.horizontal(|ui| {
                let words = elided(ui, &chosen, 14., text, vec2(width - BUTTON - gap, 17.));
                let place = vec2(width - BUTTON - gap, 26.);
                let (area, response) = ui.allocate_exact_size(place, Sense::hover());
                ui.painter().galley(area.min + vec2(0., 4.), words, text);
                response.on_hover_text(&chosen);
                let label = if search.open { "Cancelar" } else { "Trocar" };
                if outlined_button(ui, vec2(BUTTON, 26.), label).clicked() {
                    search.open = !search.open;
                    search.results = None;
                    search.text.clear();
                }
            });
            if !search.open {
                return;
            }
        } else {
            let words = elided(ui, &chosen, 14., text, vec2(width, 17.));
            let (area, _) = ui.allocate_exact_size(vec2(width, 18.), Sense::hover());
            ui.painter().galley(area.min, words, text);
        }
        // A narrow column has no room for the button beside the name.
        let (layout, field, button) = if width < 210. {
            let whole = vec2(width, 26.);
            (egui::Layout::top_down(egui::Align::Min), whole, whole)
        } else {
            let field = vec2(width - BUTTON - gap, 26.);
            let layout = egui::Layout::left_to_right(egui::Align::Center);
            (layout, field, vec2(BUTTON, 26.))
        };
        ui.allocate_ui_with_layout(vec2(width, 26.), layout, |ui| {
            let field = ui
                .scope(|ui| {
                    outlined(ui);
                    ui.add_sized(
                        field,
                        egui::TextEdit::singleline(&mut search.text)
                            .hint_text("Nome da cidade")
                            .align(Align2::LEFT_CENTER)
                            .char_limit(80),
                    )
                })
                .inner;
            let entered = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            // The service needs at least two letters.
            let ready = search.text.trim().chars().count() >= 2 && !search.waiting();
            let label = if search.waiting() {
                "Buscando…"
            } else {
                "Buscar"
            };
            let clicked = ui
                .add_enabled_ui(ready, |ui| {
                    ui.add_sized(button, egui::Button::new(label)).clicked()
                })
                .inner;
            ask = ready && (clicked || entered);
        });
        let mut picked = None;
        match &search.results {
            Some(Ok(cities)) if cities.is_empty() => {
                note(ui, "Nenhuma cidade encontrada. Confira a grafia.");
            }
            Some(Ok(cities)) => {
                for (index, city) in cities.iter().enumerate() {
                    let label = place(city);
                    let id = ui.scope_id().with(("cidade", index));
                    let (area, _) = ui.allocate_exact_size(vec2(width, 24.), Sense::hover());
                    let response = ui
                        .interact(area, id, Sense::click())
                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                        .on_hover_text(&label);
                    card(ui, area, &response, false);
                    let words = elided(ui, &label, 13., text, vec2(width - 16., 16.));
                    ui.painter().galley(area.min + vec2(8., 4.), words, text);
                    if response.clicked() {
                        picked = Some(city.clone());
                    }
                }
            }
            Some(Err(error)) => {
                let message = "Sem resposta da busca. Confira a internet e tente de novo.";
                ui.scope(|ui| note(ui, message))
                    .response
                    .on_hover_text(error);
            }
            None => {}
        }
        if let Some(city) = picked {
            settings.city = Some(city);
            search.results = None;
            search.text.clear();
            search.open = false;
        }
    });
    note(ui, "Usada nos temas de tempo. Dados: Open-Meteo.com");
    ask
}

fn place(city: &City) -> String {
    match city.region.as_str() {
        "" => city.name.clone(),
        region => format!("{}, {region}", city.name),
    }
}

/// Whether the list of themes was not on screen in the last frame, or the reminder of the
/// city has just come or gone. Then the theme in use must be brought into sight.
fn appeared(ui: &Ui, needs_city: bool) -> bool {
    let (id, frame) = (
        egui::Id::unique("lista de temas"),
        ui.ctx().cumulative_frame_nr(),
    );
    ui.data_mut(|data| {
        let last = data.get_temp::<(u64, bool)>(id);
        data.insert_temp(id, (frame, needs_city));
        last.is_none_or(|(last, asked)| last + 1 < frame || asked != needs_city)
    })
}

/// Scrolls just enough for `area` to be in sight.
fn show_now(ui: &Ui, area: Rect) {
    ui.scroll_to_rect_animation(area, None, egui::style::ScrollAnimation::none());
}

/// One card per theme, always of the same height, however many there are. The tab scrolls.
/// `height` is the part of the list in sight. `reveal` scrolls to the theme in use.
fn themes(ui: &mut Ui, height: f32, reveal: bool, screen: &Screen, settings: &mut Settings) {
    const GAP: f32 = 8.;
    const PAD: f32 = 8.;
    const NAME: f32 = 20.;
    /// The narrowest card with the description below the name.
    const CARD: f32 = 120.;
    let (text, muted) = (ui.visuals().text_color(), muted(ui));
    let width = ui.available_width();
    let painter = ui.painter().clone();
    let describe = |theme, width| {
        let font = FontId::proportional(13.);
        painter.layout(description(theme).into(), font, muted, width)
    };
    // A narrow tab has one theme per row, with the words beside the miniature.
    let list = width < 340.;
    let columns = if list {
        1
    } else {
        ((width + GAP) / (CARD + GAP)) as usize
    };
    let cell = (width - GAP * (columns as f32 - 1.)) / columns as f32;
    // Only a very low window has smaller ones, so that a whole miniature is in sight.
    let thumb = (height - PAD * 2.).clamp(40., MINIATURE);
    let below = if list {
        0.
    } else {
        let words = Theme::ALL.map(|theme| describe(theme, cell - PAD * 2.).size().y);
        6. + NAME + words.into_iter().fold(0., f32::max) + 2.
    };
    let cell = vec2(cell, thumb + below + PAD * 2.);
    let rows = Theme::ALL.len().div_ceil(columns) as f32;
    let (area, _) = ui.allocate_exact_size(
        vec2(width, cell.y * rows + GAP * (rows - 1.)),
        Sense::hover(),
    );
    for (index, theme) in Theme::ALL.into_iter().enumerate() {
        let place = vec2((index % columns) as f32, (index / columns) as f32);
        let area = Rect::from_min_size(area.min + place * (cell + Vec2::splat(GAP)), cell);
        let inner = area.shrink(PAD);
        let response = ui
            .interact(area, ui.scope_id().with(theme.name()), Sense::click())
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        if response.clicked() {
            settings.theme = theme;
            settings.show_image = false;
        }
        let selected = settings.theme == theme && !settings.show_image;
        card(ui, area, &response, selected);
        if selected && reveal {
            show_now(ui, area);
        }
        let slot = vec2(if list { thumb / 1.5 } else { inner.width() }, thumb);
        let slot = Rect::from_min_size(inner.min, slot);
        match screen.miniature(theme) {
            Some(texture) => paint_texture(ui, texture, fit(texture.resolution_vec2(), slot)),
            None => {
                let empty = fit(PORTRAIT, slot);
                ui.painter()
                    .rect_filled(empty, 3., text.gamma_multiply(0.06));
            }
        }
        let name =
            ui.painter()
                .layout_no_wrap(theme.name().into(), FontId::proportional(15.), text);
        if list {
            let left = slot.right() + 12.;
            let words = describe(theme, inner.right() - left);
            let top = inner.center().y - (NAME + words.size().y) / 2.;
            ui.painter().galley(pos2(left, top), name, text);
            ui.painter().galley(pos2(left, top + NAME), words, muted);
        } else {
            let pos = slot.left_bottom() + vec2(0., 6.);
            ui.painter().galley(pos, name, text);
            let words = describe(theme, inner.width());
            ui.painter().galley(pos + vec2(0., NAME), words, muted);
        }
    }
}

/// The user's own picture. Returns whether a file was asked for.
fn picture(ui: &mut Ui, height: f32, screen: &Screen, settings: &mut Settings) -> bool {
    const GAP: f32 = 14.;
    ui.set_max_width(ui.available_width().min(480.));
    let width = ui.available_width();
    let text = ui.visuals().text_color();
    let (title, state) = match &settings.image {
        None => (
            "Nenhuma imagem".to_owned(),
            "Escolha uma foto para mostrar no lugar do tema.",
        ),
        Some(path) => (
            file_name(path),
            if settings.show_image && height < 300. {
                "Em exibição."
            } else if settings.show_image {
                "Em exibição. Para voltar às métricas, escolha um tema."
            } else {
                "Guardada, fora de exibição."
            },
        ),
    };
    let thumb = (width * 0.4).min(height * 0.48 / 1.5).clamp(36., 200.);
    let beside = width - thumb - GAP;
    let title = elided(ui, &title, 16., text, vec2(beside, 19.));
    let font = FontId::proportional(13.);
    let state = ui.painter().layout(state.into(), font, muted(ui), beside);
    let below = title.size().y + 4.;
    let needed = below + state.size().y;
    let size = vec2(width, needed.max(thumb * 1.5));
    let (row, _) = ui.allocate_exact_size(size, Sense::hover());

    let slot = Rect::from_min_size(row.min, vec2(thumb, thumb * 1.5));
    let response = ui
        .interact(slot, ui.scope_id().with("imagem"), Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    let mut choose = false;
    if response.clicked() {
        if settings.image.is_some() {
            settings.show_image = true;
        } else {
            choose = true;
        }
    }
    card(ui, slot, &response, settings.show_image);
    match screen.picture.filter(|_| settings.image.is_some()) {
        Some(texture) => {
            paint_texture(ui, texture, fit(texture.resolution_vec2(), slot.shrink(5.)));
        }
        None if settings.image.is_none() => {
            let font = FontId::proportional(28.);
            ui.painter()
                .text(slot.center(), Align2::CENTER_CENTER, "+", font, text);
        }
        None => {}
    }

    let words = row.with_min_x(slot.right() + GAP);
    ui.painter().galley(words.min, title, text);
    ui.painter()
        .galley(words.min + vec2(0., below), state, text);
    if let Some(path) = &settings.image {
        ui.interact(words, ui.scope_id().with("arquivo"), Sense::hover())
            .on_hover_text(path.display().to_string());
    }
    let count = if settings.image.is_some() { 2. } else { 1. };
    let stack = 30. * count + 8. * (count - 1.);
    if beside >= 160. && needed + GAP + stack <= row.height() {
        let area = words.with_min_y(words.bottom() - stack);
        choose |= ui
            .scope_builder(UiBuilder::new().max_rect(area), |ui| {
                picture_buttons(ui, settings)
            })
            .inner;
    } else {
        choose |= picture_buttons(ui, settings);
    }
    ui.add_space(4.);
    explain(
        ui,
        "Formato",
        "PNG ou JPG. O melhor encaixe é 320 × 480 pixels, em pé.",
    );
    explain(
        ui,
        "Corte",
        "A imagem fica centralizada e ocupa a tela inteira. O excedente é cortado.",
    );
    explain(
        ui,
        "Envio",
        "A imagem vai ao LCD uma vez e só é reenviada quando você a troca.",
    );
    choose
}

fn picture_buttons(ui: &mut Ui, settings: &mut Settings) -> bool {
    ui.spacing_mut().item_spacing.y = 8.;
    let size = vec2(ui.available_width(), 30.);
    if settings.image.is_none() {
        return ui.add_sized(size, egui::Button::new(CHOOSE)).clicked();
    }
    ui.add_enabled_ui(!settings.show_image, |ui| {
        let show = ui.add_sized(size, egui::Button::new("Exibir imagem"));
        settings.show_image |= show.clicked();
    });
    outlined_button(ui, size, CHOOSE).clicked()
}

/// A titled explanation.
fn explain(ui: &mut Ui, title: &str, body: &str) {
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.y = 2.;
        ui.label(RichText::new(title).size(15.));
        note(ui, body);
    });
}

fn note(ui: &mut Ui, body: &str) {
    let body = RichText::new(body).size(13.).color(muted(ui));
    ui.add(egui::Label::new(body).wrap());
}

/// A label in a column of its own, so the controls line up.
fn field_label(ui: &mut Ui, label: &str) {
    let (area, _) = ui.allocate_exact_size(vec2(46., 24.), Sense::hover());
    let text = ui.visuals().text_color();
    ui.painter().text(
        area.left_center(),
        Align2::LEFT_CENTER,
        label,
        FontId::proportional(15.),
        text,
    );
}

/// Returns whether the name written for the city should be searched.
fn adjustments(
    ui: &mut Ui,
    screen: &Screen,
    settings: &mut Settings,
    search: &mut CitySearch,
) -> bool {
    ui.set_max_width(ui.available_width().min(460.));
    ui.spacing_mut().item_spacing.y = 4.;
    ui.horizontal(|ui| {
        field_label(ui, "Brilho");
        ui.spacing_mut().slider_width = ui.available_width() - 38.;
        let text = ui.visuals().text_color();
        let inactive = &mut ui.visuals_mut().widgets.inactive;
        inactive.bg_fill = text.gamma_multiply(0.28);
        inactive.bg_stroke = Stroke::new(1.5_f32, text);
        ui.add(
            egui::Slider::new(&mut settings.brightness, 0..=100)
                .show_value(false)
                .trailing_fill(true),
        );
        ui.monospace(format!("{:>3}%", settings.brightness));
    });
    note(ui, "Com o envio parado, o ajuste vale ao iniciar.");
    ui.add_space(12.);
    ui.horizontal(|ui| {
        field_label(ui, "Pausa");
        outlined(ui);
        ui.add_enabled_ui(!settings.show_image, |ui| {
            ui.add_sized(
                vec2(72., 24.),
                egui::DragValue::new(&mut settings.interval)
                    .range(1..=config::MAX_INTERVAL)
                    .speed(0.1)
                    .suffix(" s"),
            );
        });
    });
    if settings.show_image {
        note(
            ui,
            "A imagem é parada: ela só é reenviada quando você a troca.",
        );
    } else if settings.theme == Theme::Sprite {
        note(
            ui,
            "Segundos entre as atualizações dos números. O personagem não para.",
        );
    } else {
        let limit = config::MAX_INTERVAL;
        note(
            ui,
            &format!("Segundos entre as atualizações do LCD, de 1 a {limit}."),
        );
    }
    ui.add_space(12.);
    field_label(ui, "Cidade");
    let ask = city(ui, settings, search);
    ui.add_space(8.);
    ui.separator();
    ui.add_space(4.);
    let (state, port, hint) = connection(screen.usb);
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.y = 2.;
        ui.label(RichText::new("Conexão USB").size(15.));
        note(
            ui,
            &match port {
                Some(port) => format!("{state} em {}", port.display()),
                None => state.to_owned(),
            },
        );
        note(ui, &hint);
    });
    ui.add_space(10.);
    explain(
        ui,
        "Tela",
        if screen.landscape() {
            "3,5 polegadas, 480 × 320, deitada"
        } else {
            "3,5 polegadas, 320 × 480, em pé"
        },
    );
    ask
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Event, Pos2, Rect, Shape, epaint::ClippedShape};

    const TABS: [(Tab, &str); 3] = [
        (Tab::Themes, "Temas"),
        (Tab::Picture, "Imagem"),
        (Tab::Adjustments, "Ajustes"),
    ];
    const MINIMUM: Vec2 = vec2(300., 260.);
    const SIZES: [Vec2; 10] = [
        MINIMUM,
        vec2(300., 700.),
        vec2(480., 1000.),
        vec2(520., 600.),
        vec2(640., 480.),
        vec2(640., 1100.),
        vec2(760., 600.),
        vec2(960., 260.),
        vec2(960., 528.),
        vec2(1900., 1000.),
    ];

    /// The window in memory, with everything it can draw.
    struct Window {
        ctx: egui::Context,
        size: Vec2,
        time: f64,
        tab: Tab,
        settings: Settings,
        view: View,
        usb: Option<std::io::Result<Status>>,
        transmission: Transmission,
        thumbnails: Vec<TextureHandle>,
        sprite: Option<TextureHandle>,
        picture: Option<TextureHandle>,
        notice: Option<String>,
        clicks: Clicks,
        search: CitySearch,
    }

    impl Window {
        fn new(size: Vec2, tab: Tab) -> Self {
            let ctx = egui::Context::default();
            Self {
                thumbnails: preview::PANELS
                    .map(|theme| {
                        let wide = theme.landscape();
                        texture(&ctx, if wide { [480, 320] } else { [320, 480] })
                    })
                    .into(),
                sprite: Some(texture(&ctx, [320, 480])),
                picture: Some(texture(&ctx, [320, 480])),
                view: View::Ready(texture(&ctx, [320, 480])),
                ctx,
                size,
                time: 0.,
                tab,
                settings: Settings::default(),
                usb: Some(Ok(Status::Present("/dev/ttyACM0".into()))),
                transmission: Transmission::Idle,
                notice: None,
                clicks: Clicks::default(),
                search: CitySearch::default(),
            }
        }

        fn with_picture(mut self, show_image: bool) -> Self {
            self.settings.image = Some("/tmp/foto.jpg".into());
            self.settings.show_image = show_image;
            self
        }

        /// Draws one frame. `clicks` holds what that frame asked for.
        fn draw(&mut self, events: Vec<Event>) -> egui::FullOutput {
            self.time += 0.1;
            let input = egui::RawInput {
                screen_rect: Some(self.area()),
                time: Some(self.time),
                events,
                ..Default::default()
            };
            self.ctx.clone().run_ui(input, |ui| {
                let screen = Screen {
                    sprite: self.sprite.as_ref(),
                    picture: self.picture.as_ref(),
                    notice: self.notice.as_deref(),
                    ..Screen::new(
                        &self.view,
                        self.usb.as_ref(),
                        &self.transmission,
                        &self.thumbnails,
                    )
                };
                self.clicks = show_window(
                    ui,
                    &screen,
                    &mut self.tab,
                    &mut self.settings,
                    &mut self.search,
                );
            })
        }

        /// The window after the layout settles.
        fn look(&mut self) -> egui::FullOutput {
            self.draw(vec![]);
            self.draw(vec![])
        }

        fn area(&self) -> Rect {
            Rect::from_min_size(Pos2::ZERO, self.size)
        }

        fn press(&mut self, pos: Pos2) -> egui::FullOutput {
            self.draw(vec![Event::PointerMoved(pos), button(pos, true)])
        }

        fn click(&mut self, pos: Pos2) -> egui::FullOutput {
            self.press(pos);
            assert_eq!(self.clicks, Clicks::default());
            self.draw(vec![button(pos, false)])
        }

        fn click_text(&mut self, label: &str) -> egui::FullOutput {
            let output = self.look();
            let pos = text_rect(&output, label)
                .unwrap_or_else(|| panic!("{:?}: sem {label}", self.size))
                .center();
            self.click(pos)
        }

        /// Scrolls the open tab down and then up until `find` returns something fully in sight.
        fn reach(&mut self, find: impl Fn(&egui::FullOutput) -> Option<Rect>) -> Rect {
            let mut output = self.look();
            let tab = text_rect(&output, "Temas").unwrap();
            for step in 0..480 {
                if let Some(rect) = find(&output) {
                    return rect;
                }
                output = self.draw(vec![
                    Event::PointerMoved(tab.center_bottom() + vec2(0., 100.)),
                    Event::MouseWheel {
                        unit: egui::MouseWheelUnit::Point,
                        delta: vec2(0., if step < 240 { -10. } else { 10. }),
                        modifiers: egui::Modifiers::NONE,
                        phase: egui::TouchPhase::Move,
                        source: egui::MouseWheelSource::Wheel,
                    },
                ]);
            }
            panic!("{:?} {:?}: fora de alcance", self.size, self.tab);
        }
    }

    fn texture(ctx: &egui::Context, size: [usize; 2]) -> TextureHandle {
        ctx.load_texture(
            "teste",
            egui::ColorImage::filled(size, egui::Color32::BLACK),
            egui::TextureOptions::LINEAR,
        )
    }

    fn button(pos: Pos2, pressed: bool) -> Event {
        Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        }
    }

    fn key(key: egui::Key) -> Event {
        Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        }
    }

    fn closing(output: &egui::FullOutput) -> bool {
        output.viewport_output[&egui::ViewportId::ROOT]
            .commands
            .iter()
            .any(|cmd| matches!(cmd, egui::ViewportCommand::Close))
    }

    /// The part of `rect` that is not scrolled out of sight.
    fn seen(shape: &ClippedShape, rect: Rect) -> Option<Rect> {
        let seen = rect.intersect(shape.clip_rect);
        seen.is_positive().then_some(seen)
    }

    fn texts(output: &egui::FullOutput) -> Vec<(&str, Rect)> {
        output
            .shapes
            .iter()
            .filter_map(|shape| match &shape.shape {
                Shape::Text(text) if !text.galley.text().is_empty() => Some((
                    text.galley.text(),
                    seen(shape, text.visual_bounding_rect())?,
                )),
                _ => None,
            })
            .collect()
    }

    fn text_rect(output: &egui::FullOutput, label: &str) -> Option<Rect> {
        texts(output)
            .into_iter()
            .find_map(|(text, rect)| (text == label).then_some(rect))
    }

    /// The pause field. egui draws the number and the unit as two texts.
    fn pause_rect(output: &egui::FullOutput, seconds: u64) -> Option<Rect> {
        let number = seconds.to_string();
        texts(output).windows(2).find_map(|pair| {
            (pair[0].0 == number && pair[1].0 == " s").then(|| pair[0].1.union(pair[1].1))
        })
    }

    fn says(output: &egui::FullOutput, part: &str) -> bool {
        texts(output).iter().any(|(text, _)| text.contains(part))
    }

    fn meshes(output: &egui::FullOutput) -> Vec<(egui::TextureId, Rect)> {
        output
            .shapes
            .iter()
            .filter_map(|shape| match &shape.shape {
                Shape::Mesh(mesh) if mesh.texture_id != egui::TextureId::default() => {
                    Some((mesh.texture_id, seen(shape, mesh.calc_bounds())?))
                }
                _ => None,
            })
            .collect()
    }

    fn mesh_rect(output: &egui::FullOutput, id: egui::TextureId) -> Option<Rect> {
        meshes(output)
            .into_iter()
            .find_map(|(mesh, rect)| (mesh == id).then_some(rect))
    }

    /// A miniature that is entirely in sight.
    fn whole(output: &egui::FullOutput, id: egui::TextureId, ratio: f32) -> Option<Rect> {
        mesh_rect(output, id).filter(|rect| (rect.aspect_ratio() - ratio).abs() < 0.01)
    }

    /// Nothing leaves the window, is cut sideways or covers something else.
    fn check_layout(window: &Window, output: &egui::FullOutput) {
        let place = format!("{:?} {:?}", window.size, window.tab);
        for shape in &output.shapes {
            if let Shape::Text(text) = &shape.shape
                // An empty field has no size to measure.
                && !text.galley.text().is_empty()
                && let Some(seen) = seen(shape, text.visual_bounding_rect())
            {
                let full = text.visual_bounding_rect();
                let label = text.galley.text();
                assert!(
                    seen.width() >= full.width() - 0.5,
                    "{place}: {label} cortado"
                );
                assert!(window.area().contains_rect(seen), "{place}: {label}");
            }
        }
        let mut areas = texts(output);
        areas.extend(meshes(output).into_iter().map(|(_, rect)| ("imagem", rect)));
        for (index, (name, area)) in areas.iter().enumerate() {
            assert!(window.area().contains_rect(*area), "{place}: {name}");
            for (other, rect) in &areas[..index] {
                assert!(
                    !area.shrink(0.5).intersects(rect.shrink(0.5)),
                    "{place}: {name} sobre {other}"
                );
            }
        }
    }

    #[test]
    fn tabs_switch_the_content_and_nothing_else() {
        let marks = [
            (Tab::Themes, "Sistema"),
            (Tab::Picture, "Escolher imagem…"),
            (Tab::Adjustments, "Brilho"),
        ];
        for size in SIZES {
            for show_image in [false, true] {
                let mut window = Window::new(size, Tab::default()).with_picture(show_image);
                let before = window.settings.clone();
                for (tab, label) in TABS.into_iter().chain([TABS[0]]) {
                    window.click_text(label);
                    assert_eq!(window.tab, tab, "{size:?}");
                    let output = window.look();
                    for (owner, mark) in marks {
                        let shown = text_rect(&output, mark).is_some();
                        assert_eq!(shown, owner == tab, "{size:?} {tab:?}: {mark}");
                    }
                    assert_eq!(window.settings, before);
                    assert_eq!(window.clicks, Clicks::default());
                    assert!(!closing(&output));
                }
            }
        }
    }

    #[test]
    fn window_opens_on_the_tab_of_what_is_on_display() {
        for (show_image, tab) in [(false, Tab::Themes), (true, Tab::Picture)] {
            let settings = Settings {
                show_image,
                ..Settings::default()
            };
            assert_eq!(Tab::holding(&settings), tab);
        }
    }

    #[test]
    fn preview_and_button_stay_put_in_every_tab() {
        for size in SIZES {
            for native in [[320, 480], [480, 320]] {
                for notice in [None, Some("foto.jpg não é uma imagem PNG ou JPG válida.")] {
                    let mut places = vec![];
                    for (tab, _) in TABS {
                        let mut window = Window::new(size, tab).with_picture(false);
                        window.notice = notice.map(Into::into);
                        let main = texture(&window.ctx, native);
                        window.view = View::Ready(main.clone());
                        let output = window.look();
                        check_layout(&window, &output);
                        let preview = mesh_rect(&output, main.id()).unwrap();
                        let ratio = native[0] as f32 / native[1] as f32;
                        assert!((preview.aspect_ratio() - ratio).abs() < 0.01, "{size:?}");
                        assert!(preview.width() >= 80., "{size:?} {preview:?}");
                        assert!(says(&output, "Tema Sistema"));
                        assert!(says(&output, "Prévia ao vivo"));
                        assert!(says(&output, "USB · Porta presente"));
                        if let Some(notice) = notice {
                            assert!(text_rect(&output, notice).is_some(), "{size:?} {tab:?}");
                        }
                        places.push((preview, text_rect(&output, "Iniciar").unwrap()));
                        window.click_text("Iniciar");
                        assert!(window.clicks.toggle, "{size:?} {tab:?}");
                    }
                    assert!(places.iter().all(|place| *place == places[0]), "{size:?}");
                }
            }
        }
    }

    #[test]
    fn preview_frame_lights_up_only_while_sending() {
        for (state, sending) in [
            (Transmission::Idle, false),
            (Transmission::Starting, false),
            (Transmission::Active, true),
            (Transmission::Stopping, false),
        ] {
            let mut window = Window::new(vec2(760., 600.), Tab::Adjustments);
            window.transmission = state;
            let View::Ready(main) = &window.view else {
                unreachable!()
            };
            let id = main.id();
            let output = window.look();
            let frame = mesh_rect(&output, id).unwrap().expand(2.);
            let accent = window.ctx.global_style().visuals.selection.bg_fill;
            let lit = output.shapes.iter().any(|shape| match &shape.shape {
                Shape::Rect(rect) => rect.rect == frame && rect.stroke.color == accent,
                _ => false,
            });
            assert_eq!(lit, sending, "{:?}", window.transmission);
        }
    }

    #[test]
    fn loading_and_errors_fit_every_size() {
        let error = "Não foi possível ler as métricas em /proc/stat: permissão negada. ".repeat(4);
        for size in SIZES {
            for (tab, _) in TABS {
                for (view, status) in [
                    (View::Loading, "Carregando…"),
                    (View::Error(error.clone()), "Prévia indisponível"),
                ] {
                    let mut window = Window::new(size, tab);
                    window.view = view;
                    let output = window.look();
                    check_layout(&window, &output);
                    assert!(text_rect(&output, status).is_some());
                    assert!(text_rect(&output, "Iniciar").is_some());
                }
            }
        }
    }

    #[test]
    fn what_is_on_display_is_named_in_every_tab() {
        for size in SIZES {
            for (tab, _) in TABS {
                let mut window = Window::new(size, tab).with_picture(false);
                window.settings.theme = Theme::Terminal;
                assert!(text_rect(&window.look(), "Tema Terminal").is_some());
                window.settings.show_image = true;
                let output = window.look();
                check_layout(&window, &output);
                assert!(text_rect(&output, "Imagem foto.jpg").is_some());
                assert!(text_rect(&output, "Tema Terminal").is_none());
            }
        }
    }

    #[test]
    fn long_names_fit_every_size() {
        for size in SIZES {
            for (tab, _) in TABS {
                let mut window = Window::new(size, tab).with_picture(true);
                let name = format!("/home/{}/{}.jpeg", "pasta-".repeat(30), "foto_".repeat(30));
                window.settings.image = Some(name.into());
                window.notice = Some("sem_espaços_".repeat(40));
                let output = window.look();
                check_layout(&window, &output);
            }
        }
    }

    #[test]
    fn usb_state_fits_the_header_and_the_port_is_in_the_adjustments() {
        for (status, state, port) in [
            (None, "Verificando…", None),
            (Some(Ok(Status::Absent)), "Tela ausente", None),
            (
                Some(Ok(Status::MissingPort("/dev/ttyACM0".into()))),
                "Porta não visível",
                Some("/dev/ttyACM0"),
            ),
            (
                Some(Ok(Status::Present("/dev/ttyACM0".into()))),
                "Porta presente",
                Some("/dev/ttyACM0"),
            ),
            (
                Some(Err(std::io::Error::other("Mais de uma tela"))),
                "Erro de detecção",
                None,
            ),
        ] {
            let mut window = Window::new(MINIMUM, Tab::Themes);
            window.usb = status;
            for width in [300., 400., 506., 520., 960.] {
                window.size = vec2(width, 260.);
                for (tab, _) in TABS {
                    window.tab = tab;
                    let output = window.look();
                    check_layout(&window, &output);
                    assert!(says(&output, &format!("USB · {state}")), "{width}");
                    if width >= 506.
                        && let Some(port) = port
                    {
                        assert!(says(&output, &format!("USB · {state} · {port}")));
                    }
                }
                window.tab = Tab::Adjustments;
                let expected = port.map_or(state.to_owned(), |port| format!("{state} em {port}"));
                window.reach(|output| text_rect(output, &expected));
                // A pointer left over the cards would open their tips.
                window.draw(vec![Event::PointerGone]);
            }
        }
    }

    #[test]
    fn connection_problems_are_explained_without_hovering() {
        for (status, expected) in [
            (Ok(Status::Absent), "Confira a conexão USB da tela."),
            (
                Err(std::io::Error::other("Mais de uma tela")),
                "Mais de uma tela",
            ),
        ] {
            let mut window = Window::new(vec2(760., 600.), Tab::Adjustments);
            window.usb = Some(status);
            assert!(text_rect(&window.look(), expected).is_some());
        }
    }

    #[test]
    fn screen_format_follows_the_preview() {
        for (native, expected) in [
            ([320, 480], "3,5 polegadas, 320 × 480, em pé"),
            ([480, 320], "3,5 polegadas, 480 × 320, deitada"),
        ] {
            for size in SIZES {
                let mut window = Window::new(size, Tab::Adjustments);
                window.view = View::Ready(texture(&window.ctx, native));
                window.reach(|output| text_rect(output, expected));
            }
        }
    }

    #[test]
    fn start_requires_a_port_and_stop_stays_enabled() {
        let present = || Ok(Status::Present("/dev/ttyACM0".into()));
        let absent = || Ok(Status::Absent);
        for (tab, _) in TABS {
            for (state, usb, label, expected) in [
                (Transmission::Idle, present(), "Iniciar", true),
                (Transmission::Idle, absent(), "Iniciar", false),
                (Transmission::Active, absent(), "Parar", true),
                (Transmission::Starting, present(), "Iniciando…", false),
                (Transmission::Stopping, present(), "Parando…", false),
                (
                    Transmission::Failed("Porta ocupada".into()),
                    present(),
                    "Iniciar",
                    true,
                ),
            ] {
                let mut window = Window::new(MINIMUM, tab);
                window.transmission = state;
                window.usb = Some(usb);
                window.click_text(label);
                assert_eq!(window.clicks.toggle, expected, "{:?}", window.transmission);
            }
        }
    }

    #[test]
    fn start_waits_for_the_preview() {
        let mut window = Window::new(MINIMUM, Tab::Themes);
        window.view = View::Loading;
        window.click_text("Iniciar");
        assert!(!window.clicks.toggle);
    }

    #[test]
    fn button_labels_are_centered() {
        let mut window = Window::new(vec2(760., 600.), Tab::Picture).with_picture(false);
        let output = window.look();
        for label in ["Iniciar", "Fechar (Q)", "Escolher imagem…", "Exibir imagem"] {
            let text = text_rect(&output, label).unwrap();
            let button = output
                .shapes
                .iter()
                .filter_map(|shape| match &shape.shape {
                    Shape::Rect(rect) if rect.rect.contains_rect(text) => Some(rect.rect),
                    _ => None,
                })
                .min_by(|a, b| a.area().total_cmp(&b.area()))
                .unwrap();
            let offset = button.center().x - text.center().x;
            assert!(offset.abs() < 1.5, "{label}: {offset}");
        }
    }

    #[test]
    fn brightness_drag_works_before_start_and_during_transmission() {
        for state in [Transmission::Idle, Transmission::Active] {
            let mut window = Window::new(MINIMUM, Tab::Adjustments);
            window.transmission = state;
            let label = text_rect(&window.look(), "Brilho").unwrap();
            let y = label.center().y;
            window.press(egui::pos2(label.right() + 30., y));
            for (x, expected) in [(5., 0), (295., 100)] {
                let output = window.draw(vec![Event::PointerMoved(egui::pos2(x, y))]);
                assert_eq!(window.settings.brightness, expected);
                let shown = format!("{expected}%");
                assert!(texts(&output).iter().any(|(text, _)| text.trim() == shown));
            }
        }
    }

    #[test]
    fn pause_drag_works_during_transmission_and_never_reaches_zero() {
        for state in [Transmission::Idle, Transmission::Active] {
            let mut window = Window::new(MINIMUM, Tab::Adjustments);
            window.transmission = state;
            let pos = pause_rect(&window.look(), 1).unwrap().center();
            window.press(pos);
            window.draw(vec![Event::PointerMoved(pos + vec2(40., 0.))]);
            assert!(window.settings.interval > 1);
            window.draw(vec![Event::PointerMoved(pos - vec2(200., 0.))]);
            assert_eq!(window.settings.interval, 1);
            assert!(pause_rect(&window.look(), 1).is_some());
        }
    }

    #[test]
    fn pause_stays_enabled_with_the_sprite() {
        let mut window = Window::new(vec2(520., 600.), Tab::Adjustments);
        window.settings.theme = Theme::Sprite;
        window.settings.interval = 7;
        window.transmission = Transmission::Active;
        let output = window.look();
        let hint = "Segundos entre as atualizações dos números. O personagem não para.";
        assert!(text_rect(&output, hint).is_some());
        let pos = pause_rect(&output, 7).unwrap().center();
        window.press(pos);
        window.draw(vec![Event::PointerMoved(pos + vec2(60., 0.))]);
        window.draw(vec![button(pos, false)]);
        assert!(window.settings.interval > 7);
    }

    #[test]
    fn pause_is_disabled_and_explained_in_image_mode() {
        let mut window = Window::new(MINIMUM, Tab::Adjustments).with_picture(true);
        window.settings.interval = 7;
        window.transmission = Transmission::Active;
        let pos = pause_rect(&window.look(), 7).unwrap().center();
        window.press(pos);
        window.draw(vec![Event::PointerMoved(pos + vec2(60., 0.))]);
        window.draw(vec![button(pos, false)]);
        assert_eq!(window.settings.interval, 7);
        window.reach(|output| {
            text_rect(
                output,
                "A imagem é parada: ela só é reenviada quando você a troca.",
            )
        });
    }

    #[test]
    fn themes_are_chosen_by_their_miniatures() {
        for size in SIZES {
            for state in [Transmission::Idle, Transmission::Active] {
                // A picture on display gives way to the theme, but is remembered.
                let mut window = Window::new(size, Tab::Themes).with_picture(true);
                window.transmission = state;
                for theme in Theme::ALL.into_iter().rev() {
                    let id = match theme {
                        Theme::Sprite => window.sprite.as_ref().unwrap().id(),
                        _ => {
                            let index = preview::PANELS.iter().position(|t| *t == theme);
                            window.thumbnails[index.unwrap()].id()
                        }
                    };
                    let ratio = if theme.landscape() { 1.5 } else { 2. / 3. };
                    let thumb = window.reach(|output| whole(output, id, ratio));
                    window.click(thumb.center());
                    assert_eq!(window.clicks, Clicks::default());
                    let expected = Settings {
                        theme,
                        ..Settings::default()
                    };
                    let image = Some("/tmp/foto.jpg".into());
                    assert_eq!(window.settings, Settings { image, ..expected }, "{size:?}");
                    assert_eq!(window.tab, Tab::Themes);
                }
            }
        }
    }

    #[test]
    fn themes_follow_the_catalog_order_and_are_named() {
        for size in SIZES {
            let mut window = Window::new(size, Tab::Themes);
            let output = window.look();
            let names = Theme::ALL.map(|theme| text_rect(&output, theme.name()));
            for pair in names.windows(2) {
                if let [Some(a), Some(b)] = pair {
                    assert!(a.min.x < b.min.x || a.min.y < b.min.y, "{size:?}");
                }
            }
            assert!(names[0].is_some());
        }
    }

    /// More themes make the tab longer, never the miniatures smaller.
    #[test]
    fn miniatures_and_descriptions_keep_their_size() {
        for size in SIZES.into_iter().filter(|size| size.y >= 480.) {
            let mut window = Window::new(size, Tab::Themes);
            let id = window.thumbnails[0].id();
            let first = window.reach(|output| whole(output, id, 2. / 3.));
            assert!(
                (first.height() - MINIATURE).abs() < 0.5,
                "{size:?} {first:?}"
            );
            for theme in Theme::ALL {
                window.reach(|output| text_rect(output, description(theme)));
            }
        }
    }

    #[test]
    fn opening_the_tab_shows_the_theme_in_use() {
        for size in SIZES {
            let mut window = Window::new(size, Tab::Themes);
            window.settings.theme = Theme::Quadro;
            let id = window.thumbnails.last().unwrap().id();
            let shown = |output: &egui::FullOutput| whole(output, id, 2. / 3.).is_some();
            // The scroll asked for in one frame is seen after the next.
            window.look();
            assert!(shown(&window.look()), "{size:?}");
            // The user can go elsewhere, and choosing a theme does not move the list.
            let first = window.thumbnails[0].id();
            window.reach(|output| whole(output, first, 2. / 3.));
            // The wheel takes a few frames to stop.
            (0..10).for_each(|_| drop(window.look()));
            let place = whole(&window.look(), first, 2. / 3.).unwrap();
            let output = window.click(place.center());
            assert_eq!(window.settings.theme, Theme::System);
            assert_eq!(whole(&output, first, 2. / 3.), Some(place), "{size:?}");
            window.tab = Tab::Adjustments;
            window.settings.theme = Theme::Quadro;
            window.look();
            window.tab = Tab::Themes;
            // The scroll asked for in one frame is seen after the next.
            window.look();
            assert!(shown(&window.look()), "{size:?}");
        }
    }

    #[test]
    fn missing_picture_asks_for_a_file() {
        for size in SIZES {
            for label in ["+", "Escolher imagem…"] {
                let mut window = Window::new(size, Tab::Picture);
                let output = window.look();
                check_layout(&window, &output);
                assert!(says(&output, "Nenhuma imagem"), "{size:?}");
                assert!(text_rect(&output, "Exibir imagem").is_none());
                window.click_text(label);
                assert!(window.clicks.choose_image, "{size:?} {label}");
                assert_eq!(window.settings, Settings::default());
            }
        }
    }

    #[test]
    fn remembered_picture_goes_on_display_only_when_asked() {
        for size in SIZES {
            for by_button in [true, false] {
                let mut window = Window::new(size, Tab::Picture).with_picture(false);
                let picture = window.picture.as_ref().unwrap().id();
                let output = window.look();
                let thumb = whole(&output, picture, 2. / 3.).unwrap();
                assert!(thumb.height() >= 40., "{size:?} {thumb:?}");
                assert!(text_rect(&output, "foto.jpg").is_some());
                let pos = if by_button {
                    window.reach(|o| text_rect(o, "Exibir imagem")).center()
                } else {
                    thumb.center()
                };
                window.click(pos);
                assert_eq!(window.clicks, Clicks::default());
                let shown = Settings {
                    image: Some("/tmp/foto.jpg".into()),
                    show_image: true,
                    ..Settings::default()
                };
                assert_eq!(window.settings, shown, "{size:?}");
                // Another file can still be chosen while this one is on display.
                let pos = window.reach(|o| text_rect(o, "Escolher imagem…")).center();
                window.click(pos);
                assert!(window.clicks.choose_image);
                assert_eq!(window.settings, shown);
            }
        }
    }

    #[test]
    fn picture_tab_explains_format_and_crop() {
        for size in SIZES {
            let mut window = Window::new(size, Tab::Picture);
            for tip in ["PNG ou JPG", "cortado", "320 × 480"] {
                window.reach(|output| {
                    texts(output)
                        .into_iter()
                        .find_map(|(text, rect)| text.contains(tip).then_some(rect))
                });
            }
        }
    }

    #[test]
    fn close_button_closes_window() {
        for (tab, _) in TABS {
            let output = Window::new(MINIMUM, tab).click_text("Fechar (Q)");
            assert!(closing(&output));
        }
    }

    #[test]
    fn q_closes_window() {
        for (tab, _) in TABS {
            let mut window = Window::new(vec2(640., 480.), tab);
            assert!(closing(&window.draw(vec![key(egui::Key::Q)])));
        }
    }

    #[test]
    fn q_does_not_close_the_window_while_the_pause_is_typed() {
        let mut window = Window::new(vec2(760., 600.), Tab::Adjustments);
        let pos = pause_rect(&window.look(), 1).unwrap().center();
        window.click(pos);
        window.look();
        let typed = vec![key(egui::Key::Q), Event::Text("q".into())];
        assert!(!closing(&window.draw(typed)));
        window.draw(vec![key(egui::Key::Escape)]);
        window.look();
        assert!(closing(&window.draw(vec![key(egui::Key::Q)])));
    }

    fn cities() -> Vec<City> {
        ["Ilinóis, EUA", "Massachusetts, EUA", ""]
            .map(|region| City {
                name: "Springfield".into(),
                region: region.into(),
                latitude: region.len() as f64,
                longitude: 0.,
            })
            .into()
    }

    fn weather_window(size: Vec2) -> Window {
        Window::new(size, Tab::Adjustments)
    }

    #[test]
    fn chosen_city_stays_and_the_field_opens_only_to_change_it() {
        for size in SIZES {
            let mut window = weather_window(size);
            window.reach(|output| text_rect(output, "Buscar").filter(|r| r.height() > 8.));
            window.settings.city = Some(cities()[0].clone());
            for theme in [Theme::System, Theme::Estacao] {
                window.settings.theme = theme;
                window.reach(|output| says(output, "Springfield").then_some(Rect::ZERO));
                // Without the pointer there is no tooltip over the rest.
                window.draw(vec![Event::PointerGone]);
                let output = window.look();
                assert!(text_rect(&output, "Buscar").is_none(), "{size:?}");
                check_layout(&window, &output);
            }
            for (label, open) in [("Trocar", true), ("Cancelar", false), ("Trocar", true)] {
                window.search.text = "resto".into();
                let place =
                    window.reach(|output| text_rect(output, label).filter(|r| r.height() > 8.));
                window.click(place.center());
                assert!(window.search.open == open && window.search.text.is_empty());
                assert_eq!(window.settings.city, Some(cities()[0].clone()));
            }
            window.reach(|output| text_rect(output, "Buscar").filter(|r| r.height() > 8.));
            let (_release, blocked) = std::sync::mpsc::channel::<()>();
            window.search.ask(&window.ctx, move |_| {
                let _ = blocked.recv();
                Ok(vec![])
            });
            window.reach(|output| text_rect(output, "Buscando…"));
            window.draw(vec![Event::PointerGone]);
            let output = window.look();
            check_layout(&window, &output);
        }
    }

    #[test]
    fn weather_themes_without_a_city_lead_to_the_adjustments() {
        const HINT: &str = "Escolha a cidade em Ajustes";
        for size in SIZES {
            let mut window = Window::new(size, Tab::Themes);
            assert!(text_rect(&window.look(), HINT).is_none());
            window.settings.theme = Theme::Boletim;
            let output = window.look();
            check_layout(&window, &output);
            window.click_text(HINT);
            assert_eq!(window.tab, Tab::Adjustments, "{size:?}");
            window.tab = Tab::Themes;
            window.settings.city = Some(cities()[0].clone());
            assert!(text_rect(&window.look(), HINT).is_none());
        }
    }

    #[test]
    fn city_is_searched_by_the_button_and_by_enter() {
        for size in SIZES {
            let mut window = weather_window(size);
            let reach = |window: &mut Window, label: &str| {
                let place = window.reach(|o| text_rect(o, label).filter(|r| r.height() > 8.));
                window.click(place.center());
            };
            reach(&mut window, "Buscar");
            assert!(!window.clicks.search_city, "campo vazio");
            reach(&mut window, "Nome da cidade");
            window.draw(vec![Event::Text("Springfield".into())]);
            assert_eq!(window.search.text, "Springfield");
            window.draw(vec![key(egui::Key::Enter)]);
            assert!(window.clicks.search_city, "{size:?} Enter");
            reach(&mut window, "Buscar");
            assert!(window.clicks.search_city, "{size:?} botão");
        }
    }

    #[test]
    fn picking_a_result_changes_the_city() {
        for size in SIZES {
            let mut window = weather_window(size);
            window.search.text = "Springfield".into();
            window.search.results = Some(Ok(cities()));
            let output = window.look();
            check_layout(&window, &output);
            let label = "Springfield, Massachusetts, EUA";
            let found = window.reach(|output| text_rect(output, label).filter(|r| r.height() > 8.));
            window.click(found.center());
            assert_eq!(window.settings.city, Some(cities()[1].clone()), "{size:?}");
            assert!(window.search.results.is_none() && window.search.text.is_empty());
        }
    }

    #[test]
    fn search_problems_are_explained() {
        for size in SIZES {
            for (results, message) in [
                (Ok(vec![]), "Nenhuma cidade encontrada"),
                (
                    Err("Sem resposta do Open-Meteo: io: timeout"),
                    "Sem resposta",
                ),
            ] {
                let mut window = weather_window(size);
                window.search.results = Some(results.map_err(Into::into));
                window.reach(|output| says(output, message).then_some(Rect::ZERO));
                let output = window.look();
                check_layout(&window, &output);
            }
        }
    }

    #[test]
    fn q_does_not_close_the_window_while_the_city_is_typed() {
        let mut window = weather_window(vec2(760., 600.));
        let field = text_rect(&window.look(), "Nome da cidade").unwrap();
        window.click(field.center());
        window.look();
        let typed = vec![key(egui::Key::Q), Event::Text("q".into())];
        assert!(!closing(&window.draw(typed)));
        assert_eq!(window.search.text, "q");
    }

    #[test]
    fn notice_is_shown_in_the_warning_row() {
        for size in SIZES {
            for (tab, _) in TABS {
                for (transmission, shown, hidden) in [
                    (Transmission::Active, "x.jpg inválida", "Porta ocupada"),
                    (
                        Transmission::Failed("Porta ocupada".into()),
                        "Porta ocupada",
                        "x.jpg inválida",
                    ),
                ] {
                    let mut window = Window::new(size, tab);
                    window.transmission = transmission;
                    window.notice = Some("x.jpg inválida".into());
                    let output = window.look();
                    assert!(text_rect(&output, shown).is_some());
                    assert!(text_rect(&output, hidden).is_none());
                }
            }
        }
    }
}
