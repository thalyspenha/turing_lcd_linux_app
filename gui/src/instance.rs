//! One Turing per session. A second launch asks the first to open its window.

use crate::{preview::Repaint, session::Request};
use std::sync::mpsc::Sender;

pub const NAME: &str = "io.github.turing.Gui";
const PATH: &str = "/io/github/turing/Gui";
const INTERFACE: &str = "io.github.turing.Gui";

struct Gui {
    requests: Sender<Request>,
    wake: Repaint,
}

#[zbus::interface(name = "io.github.turing.Gui")]
impl Gui {
    fn abrir(&self) {
        let _ = self.requests.send(Request::Open);
        self.wake.request();
    }
}

/// Holds the bus name while the app runs. Empty when there is no session bus.
pub struct Guard {
    _connection: Option<zbus::blocking::Connection>,
}

pub enum Claim {
    First(Guard),
    Running,
}

pub fn claim(name: &str, requests: Sender<Request>, wake: Repaint) -> Claim {
    let connection = zbus::blocking::connection::Builder::session()
        .and_then(|builder| builder.serve_at(PATH, Gui { requests, wake }))
        .and_then(|builder| builder.name(name.to_string()))
        // zbus lets a newer process take the name by default. The first one must keep it.
        .map(|builder| {
            builder
                .allow_name_replacements(false)
                .replace_existing_names(false)
        })
        .and_then(|builder| builder.build());
    match connection {
        Ok(connection) => Claim::First(Guard {
            _connection: Some(connection),
        }),
        Err(zbus::Error::NameTaken) => Claim::Running,
        Err(error) => {
            // Without the bus, a second launch cannot be detected, but the app still works.
            eprintln!("Sem D-Bus de sessão, a instância única fica desligada: {error}");
            Claim::First(Guard { _connection: None })
        }
    }
}

pub fn ask_open(name: &str) -> Result<(), String> {
    let connection = zbus::blocking::Connection::session().map_err(|error| error.to_string())?;
    connection
        .call_method(Some(name), PATH, Some(INTERFACE), "Abrir", &())
        .map(|_| ())
        .map_err(|error| format!("O Turing já está aberto, mas não respondeu: {error}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{sync::mpsc, time::Duration};

    #[test]
    fn second_instance_asks_the_first_to_open() {
        if std::env::var_os("DBUS_SESSION_BUS_ADDRESS").is_none() {
            eprintln!("sem D-Bus de sessão, teste ignorado");
            return;
        }
        let name = format!("io.github.turing.Teste{}", std::process::id());
        let (ask, requests) = mpsc::channel();
        let first = claim(&name, ask.clone(), Repaint::default());
        assert!(matches!(
            first,
            Claim::First(Guard {
                _connection: Some(_)
            })
        ));
        assert!(matches!(
            claim(&name, ask, Repaint::default()),
            Claim::Running
        ));
        ask_open(&name).unwrap();
        assert_eq!(
            requests.recv_timeout(Duration::from_secs(2)),
            Ok(Request::Open)
        );
        drop(first);
    }
}
