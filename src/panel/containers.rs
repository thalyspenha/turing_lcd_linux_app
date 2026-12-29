//! What the drawings of the themes about containers share.

use super::canvas::Canvas;
use crate::podman::{Container, State};

/// The smallest letters of a name before it is cut.
const SMALLEST: f64 = 13.;

pub fn runs(state: State) -> bool {
    matches!(state, State::Running | State::Unhealthy)
}

/// How many run, how they are, and whether something is wrong.
pub fn summary(list: &[Container]) -> (String, String, bool) {
    let count = |wanted: fn(State) -> bool| list.iter().filter(|c| wanted(c.state)).count();
    let running = count(runs);
    let bad = count(|state| matches!(state, State::Crashed(_) | State::Unhealthy));
    let title = match running {
        0 => "Nada rodando".into(),
        _ => format!("{running} rodando"),
    };
    let health = match (bad, running) {
        (0, 0) => "Tudo parado".into(),
        (0, _) => "Tudo certo".into(),
        _ => format!("{bad} com problema"),
    };
    (title, health, bad > 0)
}

/// The name, cut when even the smallest letters would not fit.
pub fn shortened(canvas: &Canvas, name: &str, room: f64) -> Result<String, cairo::Error> {
    canvas.ctx.set_font_size(SMALLEST);
    let mut text = name.to_owned();
    let mut letters: Vec<char> = name.chars().collect();
    while canvas.ctx.text_extents(&text)?.x_advance() > room && letters.pop().is_some() {
        text = letters.iter().chain(&['…']).collect();
    }
    Ok(text)
}

pub fn size(bytes: u64) -> String {
    let megabytes = bytes as f64 / 1024_f64.powi(2);
    if megabytes < 1000. {
        format!("{megabytes:.0} MB")
    } else {
        format!("{:.1} GB", megabytes / 1024.).replace('.', ",")
    }
}

/// What the tests of these drawings share.
#[cfg(test)]
pub mod probe {
    use super::{super::probe::stats, *};
    use crate::{palette::Theme, panel, podman::Podman};

    pub const MB: u64 = 1 << 20;
    /// The memory of the computer.
    pub const TOTAL: u64 = 16 << 30;

    pub fn container(name: &str, state: State) -> Container {
        Container {
            id: name.into(),
            name: name.into(),
            state,
            cpu: runs(state).then_some(12.),
            memory: runs(state).then_some(412 * MB),
        }
    }

    pub fn pixels(clock: &str, podman: &Podman, theme: Theme) -> Vec<u32> {
        let mut stats = stats(clock, None, None, 0);
        stats.memory_total = TOTAL;
        let (usage, weather) = Default::default();
        let mut frame = panel::draw_theme(&stats, &usage, &weather, podman, 0, theme).unwrap();
        let data = frame.data().unwrap();
        let words = data.as_chunks::<4>().0.iter();
        words.map(|p| u32::from_ne_bytes(*p) & 0xffffff).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::{probe::*, *};

    #[test]
    fn header_counts_even_what_is_off_the_screen() {
        let say = |states: &[State]| {
            let list: Vec<_> = states.iter().map(|state| container("a", *state)).collect();
            let (title, health, _) = summary(&list);
            format!("{title}, {health}")
        };
        assert_eq!(say(&[State::Running; 9]), "9 rodando, Tudo certo");
        assert_eq!(say(&[State::Stopped; 2]), "Nada rodando, Tudo parado");
        assert_eq!(
            say(&[State::Crashed(1), State::Unhealthy, State::Running]),
            "2 rodando, 2 com problema"
        );
        assert_eq!(say(&[State::Crashed(1)]), "Nada rodando, 1 com problema");
    }

    #[test]
    fn numbers_are_in_the_format_of_the_screen() {
        assert_eq!(size(412 * MB), "412 MB");
        assert_eq!(size(0), "0 MB");
        assert_eq!(size(1340 * MB), "1,3 GB");
        assert_eq!(size(20 * 1024 * MB), "20,0 GB");
    }

    #[test]
    fn only_names_that_do_not_fit_are_cut() {
        let canvas = Canvas::new(1, 1).unwrap().1;
        assert_eq!(
            shortened(&canvas, "backup-noturno", 148.).unwrap(),
            "backup-noturno"
        );
        let cut = shortened(&canvas, &"ção".repeat(40), 148.).unwrap();
        assert!(cut.starts_with("çãoção") && cut.ends_with('…'), "{cut}");
    }
}
