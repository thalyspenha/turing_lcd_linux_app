use super::{
    canvas::{Align, Canvas},
    containers::{runs, shortened, size, summary},
};
use crate::{
    metrics::Stats,
    podman::{Container, Podman, State},
};
use cairo::ImageSurface;
use std::f64::consts::PI;

const WIDTH: i32 = super::WIDTH;
const HEIGHT: i32 = super::HEIGHT;
const PLATE: u32 = 0xe6e8e3;
const INK: u32 = 0x20262a;
const FAINT: u32 = 0x4d565b;
const CASE: u32 = 0x30363a;
const COVER: u32 = 0x3d454a;
const SLOT: u32 = 0x15191b;
const PAPER: u32 = 0xfbf8ea;
const NEEDLE: u32 = 0xc4262b;
const WHITE: u32 = 0xffffff;
const MUTED: u32 = 0xb9c2c6;
const YELLOW: u32 = 0xffb21f;
const ALARM: u32 = 0xb3171f;
const ON: u32 = 0xf2f2ee;
const TRIPPED: u32 = 0xf08a1d;
const OFF: u32 = 0x9aa09b;

/// How many breakers fit in the box, and the distance between them.
const BREAKERS: usize = 6;
const STEP: f64 = 47.;

/// Each container is a circuit breaker: on, off, or tripped when it crashed.
pub(super) fn draw(stats: &Stats, podman: &Podman) -> Result<ImageSurface, cairo::Error> {
    let (surface, canvas) = Canvas::new(WIDTH, HEIGHT)?;
    canvas.block([0., 0., f64::from(WIDTH), f64::from(HEIGHT)], 0xcfd3cf)?;
    canvas.round([6., 6., 308., 468.], 8., PLATE)?;
    for (x, y) in [(16., 16.), (304., 16.), (16., 464.), (304., 464.)] {
        canvas.disc(x, y, 5., OFF)?;
        canvas.line((x - 3., y - 3.), (x + 3., y + 3.), 1.5, 0x555555)?;
    }
    let clock = stats.clock.get(..5).unwrap_or(&stats.clock);
    canvas.text((160., 40.), (28., 200.), INK, clock, Align::Center)?;

    let (list, message) = match podman {
        Podman::Ready(list) => (list.as_slice(), None),
        Podman::Waiting => (&[][..], Some("Lendo os contêineres")),
        Podman::Missing => (&[][..], Some("Podman não encontrado")),
        Podman::Silent => (&[][..], Some("Podman não responde")),
    };
    // What is off the screen counts too.
    let (cpu, memory) = if message.is_some() {
        (None, None)
    } else {
        totals(list)
    };
    let share = memory.map(|bytes| bytes as f64 / stats.memory_total.max(1) as f64 * 100.);
    let percent = super::percentage(cpu.map(|cpu| cpu.round() as u64));
    gauge(&canvas, 84., "CPU", cpu, &percent)?;
    let bytes = memory.map_or_else(|| "--".into(), size);
    gauge(&canvas, 236., "Memória", share, &bytes)?;

    for index in 0..BREAKERS {
        breaker(&canvas, 142. + index as f64 * STEP, list.get(index))?;
    }

    if let Some(message) = message {
        let color = if *podman == Podman::Waiting {
            FAINT
        } else {
            ALARM
        };
        canvas.text((160., 453.), (18., 264.), color, message, Align::Center)?;
    } else {
        let (mut running, health, bad) = summary(list);
        if list.len() > BREAKERS {
            running += &format!(" (+{})", list.len() - BREAKERS);
        }
        let health = if list.is_empty() {
            "Quadro livre"
        } else {
            &health
        };
        let color = if bad { ALARM } else { FAINT };
        canvas.text((28., 453.), (18., 132.), INK, &running, Align::Left)?;
        canvas.text((292., 453.), (16., 124.), color, health, Align::Right)?;
    }
    drop(canvas);
    Ok(surface)
}

/// The processor and the memory of all containers. The processor needs a second reading.
fn totals(list: &[Container]) -> (Option<f64>, Option<u64>) {
    let running = || list.iter().filter(|c| runs(c.state));
    let known = running().next().is_none() || running().any(|c| c.cpu.is_some());
    let cpu = known.then(|| running().filter_map(|c| c.cpu).sum::<f64>().min(100.));
    (cpu, Some(running().filter_map(|c| c.memory).sum()))
}

/// A needle from zero to the whole computer.
fn gauge(
    canvas: &Canvas,
    x: f64,
    name: &str,
    percent: Option<f64>,
    text: &str,
) -> Result<(), cairo::Error> {
    canvas.round([x - 68., 50., 136., 84.], 6., CASE)?;
    canvas.round([x - 63., 55., 126., 74.], 3., PAPER)?;
    let at = |share: f64, radius: f64| {
        let (sin, cos) = (PI * (1.17 + share * 0.66)).sin_cos();
        (x + cos * radius, 118. + sin * radius)
    };
    for mark in 0..=10 {
        let share = f64::from(mark) / 10.;
        let inner = if mark % 5 == 0 { 41. } else { 45. };
        let color = if mark > 8 { NEEDLE } else { INK };
        canvas.line(at(share, 50.), at(share, inner), 2., color)?;
    }
    // Whole percentages, so the needle does not tremble at every reading.
    let share = percent.unwrap_or(0.).clamp(0., 100.).round() / 100.;
    canvas.line((x, 112.), at(share, 44.), 2.5, NEEDLE)?;
    canvas.text((x - 58., 125.), (13., 56.), INK, name, Align::Left)?;
    canvas.text((x + 58., 125.), (14., 56.), INK, text, Align::Right)
}

fn breaker(canvas: &Canvas, y: f64, container: Option<&Container>) -> Result<(), cairo::Error> {
    canvas.round([14., y, 292., 43.], 4., CASE)?;
    let Some(container) = container else {
        canvas.round([20., y + 5., 280., 33.], 3., COVER)?;
        return canvas.line((28., y + 21.5), (292., y + 21.5), 3., CASE);
    };
    let state = container.state;
    let (left, handle, lamp) = match state {
        State::Running => (54., ON, 0x3ddc6d),
        State::Unhealthy => (54., ON, YELLOW),
        State::Crashed(_) => (38., TRIPPED, 0xff3b30),
        State::Stopped => (23., OFF, 0x586066),
    };
    canvas.round([20., y + 5., 68., 33.], 3., SLOT)?;
    canvas.round([left, y + 8., 31., 27.], 3., handle)?;
    for ridge in 0..3 {
        let x = left + 9. + f64::from(ridge) * 5.;
        canvas.block([x, y + 14., 2., 15.], FAINT)?;
    }
    match state {
        State::Stopped => canvas.text((71., y + 27.), (15., 20.), OFF, "O", Align::Center)?,
        State::Crashed(_) => {}
        _ => canvas.text((38., y + 28.), (17., 20.), WHITE, "I", Align::Center)?,
    }
    canvas.disc(102., y + 21.5, 6., lamp)?;

    let room = match state {
        State::Stopped => 126.,
        State::Crashed(_) => 98.,
        _ => 108.,
    };
    let name = shortened(canvas, &container.name, room)?;
    canvas.text((116., y + 27.), (17., room), WHITE, &name, Align::Left)?;
    let single =
        |color, text: &str| canvas.text((298., y + 27.), (15., 78.), color, text, Align::Right);
    match state {
        State::Crashed(code) => single(0xff8078, &format!("Caiu ({code})")),
        State::Stopped => single(MUTED, "Parado"),
        _ => {
            let color = if state == State::Unhealthy {
                YELLOW
            } else {
                WHITE
            };
            let cpu = super::percentage(container.cpu.map(|cpu| cpu.round() as u64));
            let memory = container.memory.map_or_else(|| "--".into(), size);
            canvas.text((298., y + 19.), (16., 66.), color, &cpu, Align::Right)?;
            canvas.text((298., y + 36.), (14., 66.), MUTED, &memory, Align::Right)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::{containers::probe::*, probe::count};
    use super::*;
    use crate::palette::Theme;

    fn image_at(clock: &str, podman: &Podman) -> Vec<u32> {
        pixels(clock, podman, Theme::Quadro)
    }

    fn image(list: Vec<Container>) -> Vec<u32> {
        image_at("14:20:10", &Podman::Ready(list))
    }

    /// Where the needle of a gauge crosses the height just below the marks, from its left.
    fn needle(image: &[u32], left: usize) -> usize {
        let row = 92 * 320;
        let hit = |x: &usize| image[row + x] == NEEDLE;
        (left..left + 126).find(hit).expect("no needle") - left
    }

    #[test]
    fn switch_and_lamp_follow_the_state() {
        let states = [
            (State::Running, 54, ON, 0x3ddc6d),
            (State::Unhealthy, 54, ON, YELLOW),
            (State::Crashed(137), 38, TRIPPED, 0xff3b30),
            (State::Stopped, 23, OFF, 0x586066),
        ];
        for (state, left, handle, lamp) in states {
            let image = image(vec![container("a", state)]);
            assert!(count(&image, 320, [left, 150, 31, 27], handle) > 600);
            assert!(count(&image, 320, [94, 155, 16, 16], lamp) > 80);
        }
    }

    #[test]
    fn free_places_are_covered() {
        for number in 0..=7 {
            let image = image(vec![container("a", State::Running); number]);
            for index in 0..BREAKERS {
                let area = [200, 147 + index * 47, 20, 33];
                let covered = count(&image, 320, area, COVER) > 400;
                assert_eq!(covered, index >= number, "{number}, {index}");
            }
        }
    }

    #[test]
    fn totals_count_what_is_off_the_screen() {
        let list = vec![container("a", State::Running); 9];
        assert_eq!(totals(&list), (Some(100.), Some(9 * 412 * MB)));
        assert_eq!(totals(&list[..2]), (Some(24.), Some(824 * MB)));
        assert_eq!(totals(&[]), (Some(0.), Some(0)));
        assert_eq!(
            totals(&[container("a", State::Stopped)]),
            (Some(0.), Some(0))
        );
        let mut first = container("a", State::Running);
        first.cpu = None;
        assert_eq!(totals(&[first]).0, None);
    }

    #[test]
    fn needles_go_from_zero_to_the_whole_computer() {
        let with = |cpu, share: f64| {
            let mut one = container("a", State::Running);
            one.cpu = Some(cpu);
            one.memory = Some((TOTAL as f64 * share) as u64);
            let image = image(vec![one]);
            [needle(&image, 21), needle(&image, 173)]
        };
        let [low, middle, high] = [with(30., 0.3), with(50., 0.5), with(70., 0.7)];
        for gauge in 0..2 {
            assert!(low[gauge] + 8 < middle[gauge] && middle[gauge] + 8 < high[gauge]);
            assert!((60..=64).contains(&middle[gauge]), "{middle:?}");
        }
        // Each one has its own number.
        let mixed = with(30., 0.7);
        assert_eq!(mixed, [low[0], high[1]]);
        // Readings above the computer stop at the end of the scale.
        let mut one = container("a", State::Running);
        (one.cpu, one.memory) = (Some(250.), Some(TOTAL * 3));
        let gauge = |image: &[u32]| count(image, 320, [173, 60, 126, 50], NEEDLE);
        let above = image(vec![one.clone()]);
        one.memory = Some(TOTAL);
        assert_eq!(gauge(&above), gauge(&image(vec![one])));
    }

    #[test]
    fn long_names_do_not_touch_the_lamp_or_the_numbers() {
        for (state, end) in [
            (State::Running, 226),
            (State::Crashed(137), 216),
            (State::Stopped, 243),
        ] {
            let image = image(vec![container(&"W".repeat(80), state)]);
            for x in [109, end] {
                let empty = count(&image, 320, [x, 147, 4, 33], CASE);
                assert_eq!(empty, 4 * 33, "{state:?}, {x}");
            }
        }
    }

    #[test]
    fn every_situation_without_containers_has_its_own_message() {
        let images: Vec<_> = [
            Podman::Ready(vec![]),
            Podman::Waiting,
            Podman::Missing,
            Podman::Silent,
        ]
        .iter()
        .map(|podman| image_at("14:20:10", podman))
        .collect();
        for (index, image) in images.iter().enumerate() {
            assert!(images[..index].iter().all(|other| other != image));
            // Clear of the screws.
            for x in [22, 294] {
                assert_eq!(count(image, 320, [x, 436, 4, 24], PLATE), 4 * 24);
            }
        }
    }

    #[test]
    fn widest_footer_keeps_its_two_texts_apart() {
        let image = image(vec![container("a", State::Unhealthy); 88]);
        assert_eq!(count(&image, 320, [161, 436, 6, 24], PLATE), 6 * 24);
    }

    #[test]
    fn seconds_do_not_change_the_drawing() {
        let podman = Podman::Ready(vec![container("a", State::Running)]);
        assert!(image_at("14:20:00", &podman) == image_at("14:20:59", &podman));
        assert!(image_at("14:20:00", &podman) != image_at("14:21:00", &podman));
    }
}
