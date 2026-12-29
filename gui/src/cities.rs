//! The search for a city, answered in its own thread so the window never waits for the network.

use eframe::egui;
use std::{
    sync::mpsc::{self, Receiver, TryRecvError},
    thread,
};
use turing::weather::City;

type Answer = Result<Vec<City>, String>;

#[derive(Default)]
pub struct CitySearch {
    /// Whether the field is shown in place of the city already chosen.
    pub open: bool,
    /// What is written in the field.
    pub text: String,
    /// The last answer, until a city is chosen or another search starts.
    pub results: Option<Answer>,
    pending: Option<Receiver<Answer>>,
}

impl CitySearch {
    pub fn waiting(&self) -> bool {
        self.pending.is_some()
    }

    /// Starts one search for the text in the field.
    pub fn ask(
        &mut self,
        ctx: &egui::Context,
        search: impl FnOnce(&str) -> Answer + Send + 'static,
    ) {
        if self.waiting() {
            return;
        }
        let (text, ctx) = (self.text.trim().to_owned(), ctx.clone());
        let (reply, answer) = mpsc::channel();
        self.results = None;
        self.pending = Some(answer);
        thread::spawn(move || {
            let _ = reply.send(search(&text));
            ctx.request_repaint();
        });
    }

    /// Collects the answer, if it has arrived.
    pub fn poll(&mut self) {
        let Some(pending) = &self.pending else { return };
        self.results = match pending.try_recv() {
            Ok(answer) => Some(answer),
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => Some(Err("A busca foi interrompida.".into())),
        };
        self.pending = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    #[test]
    fn search_runs_apart_and_one_at_a_time() {
        let ctx = egui::Context::default();
        let (release, blocked) = mpsc::channel::<()>();
        let mut search = CitySearch {
            text: "  São Paulo ".into(),
            ..Default::default()
        };
        search.ask(&ctx, move |text| {
            blocked.recv().unwrap();
            Err(format!("[{text}]"))
        });
        search.ask(&ctx, |_| panic!("duas buscas juntas"));
        search.poll();
        assert!(search.waiting() && search.results.is_none());
        release.send(()).unwrap();
        let limit = Instant::now() + Duration::from_secs(5);
        while search.waiting() {
            assert!(Instant::now() < limit);
            thread::sleep(Duration::from_millis(5));
            search.poll();
        }
        assert_eq!(search.results, Some(Err("[São Paulo]".into())));
    }
}
