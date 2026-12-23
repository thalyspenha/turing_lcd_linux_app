//! The icon in the desktop's tray (StatusNotifierItem), for KDE, Waybar and others.

use crate::{
    preview::{Repaint, Transmission},
    session::Request,
};
use ksni::{
    MenuItem,
    blocking::{Handle, TrayMethods},
    menu::StandardItem,
};
use std::sync::mpsc::Sender;

/// The menu, in order. An item without a request is information only.
pub fn menu(state: &Transmission) -> Vec<(String, Option<Request>)> {
    let mut items = vec![("Abrir".to_string(), Some(Request::Open))];
    let toggle = match state {
        Transmission::Idle => ("Iniciar", Some(Request::Toggle)),
        Transmission::Starting => ("Iniciando…", None),
        Transmission::Active => ("Parar", Some(Request::Toggle)),
        Transmission::Stopping => ("Parando…", None),
        Transmission::Failed(error) => {
            items.push((error.clone(), None));
            ("Iniciar", Some(Request::Toggle))
        }
    };
    items.push((toggle.0.to_string(), toggle.1));
    items.push(("Sair".to_string(), Some(Request::Quit)));
    items
}

pub struct Icon {
    state: Transmission,
    requests: Sender<Request>,
    wake: Repaint,
}

impl Icon {
    fn ask(&self, request: Request) {
        let _ = self.requests.send(request);
        // An open window reads requests when it repaints.
        self.wake.request();
    }
}

impl ksni::Tray for Icon {
    fn id(&self) -> String {
        "turing".into()
    }

    fn title(&self) -> String {
        "Turing".into()
    }

    fn icon_name(&self) -> String {
        "turing".into()
    }

    fn activate(&mut self, _x: i32, _y: i32) {
        self.ask(Request::Open);
    }

    fn menu(&self) -> Vec<MenuItem<Self>> {
        menu(&self.state)
            .into_iter()
            .map(|(label, request)| {
                StandardItem {
                    label,
                    enabled: request.is_some(),
                    activate: Box::new(move |icon: &mut Self| {
                        if let Some(request) = request {
                            icon.ask(request);
                        }
                    }),
                    ..Default::default()
                }
                .into()
            })
            .collect()
    }
}

/// The icon, kept in step with the transmission.
pub struct Link {
    handle: Handle<Icon>,
    shown: Transmission,
}

impl Link {
    /// Without a tray on the desktop or a session bus, there is no icon, and the window opens.
    pub fn spawn(requests: Sender<Request>, wake: Repaint) -> Option<Self> {
        let icon = Icon {
            state: Transmission::Idle,
            requests,
            wake,
        };
        match icon.spawn() {
            Ok(handle) => Some(Self {
                handle,
                shown: Transmission::Idle,
            }),
            Err(error) => {
                eprintln!("Ícone na bandeja indisponível: {error}");
                None
            }
        }
    }

    pub fn sync(&mut self, state: &Transmission) {
        if self.shown != *state {
            self.shown = state.clone();
            self.handle.update(|icon| icon.state = state.clone());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn labels(state: Transmission) -> Vec<(String, bool)> {
        menu(&state)
            .into_iter()
            .map(|(label, request)| (label, request.is_some()))
            .collect()
    }

    fn enabled(list: &[&str]) -> Vec<(String, bool)> {
        list.iter()
            .map(|label| ((*label).to_string(), true))
            .collect()
    }

    #[test]
    fn menu_follows_transmission() {
        assert_eq!(
            labels(Transmission::Idle),
            enabled(&["Abrir", "Iniciar", "Sair"])
        );
        assert_eq!(
            labels(Transmission::Active),
            enabled(&["Abrir", "Parar", "Sair"])
        );
        for (state, waiting) in [
            (Transmission::Starting, "Iniciando…"),
            (Transmission::Stopping, "Parando…"),
        ] {
            let mut expected = enabled(&["Abrir", waiting, "Sair"]);
            expected[1].1 = false;
            assert_eq!(labels(state), expected);
        }
        let mut expected = enabled(&["Abrir", "Porta ocupada", "Iniciar", "Sair"]);
        expected[1].1 = false;
        assert_eq!(
            labels(Transmission::Failed("Porta ocupada".into())),
            expected
        );
        let requests: Vec<_> = menu(&Transmission::Active)
            .into_iter()
            .map(|(_, request)| request)
            .collect();
        assert_eq!(
            requests,
            [
                Some(Request::Open),
                Some(Request::Toggle),
                Some(Request::Quit)
            ]
        );
    }
}
