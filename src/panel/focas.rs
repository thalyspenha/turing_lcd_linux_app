use super::{
    canvas::{Align, Canvas},
    containers::{runs, shortened, size, summary},
};
use crate::podman::{Container, Podman, State};
use cairo::{ImageSurface, LinearGradient};
use std::f64::consts::PI;

const WIDTH: i32 = super::WIDTH;
const HEIGHT: i32 = super::HEIGHT;
const SEA: u32 = 0x2a9bb5;
const DEEP: u32 = 0x0b4a68;
const WAVE: u32 = 0x1f86a3;
const ICE: u32 = 0xe9f4f6;
const INK: u32 = 0x12313d;
const WHITE: u32 = 0xffffff;
const FOAM: u32 = 0xd0ecf3;
const SICK: u32 = 0xd97a12;
const RED: u32 = 0xef5a55;
const ALARM: u32 = 0xd3222a;
const DARK: u32 = 0x1b252b;

/// How many seals fit on the screen.
const SEALS: usize = 6;
/// The letters and the room of a name.
const NAME: (f64, f64) = (18., 148.);

/// Each container is a seal: swimming while it runs, sleeping on the ice while it does not.
pub(super) fn draw(clock: &str, podman: &Podman) -> Result<ImageSurface, cairo::Error> {
    let (surface, canvas) = Canvas::new(WIDTH, HEIGHT)?;
    let (width, height) = (f64::from(WIDTH), f64::from(HEIGHT));
    let water = LinearGradient::new(0., 62., 0., height);
    for (offset, color) in [(0., SEA), (1., DEEP)] {
        let [_, r, g, b] = color.to_be_bytes().map(|value| f64::from(value) / 255.);
        water.add_color_stop_rgb(offset, r, g, b);
    }
    canvas.ctx.set_source(&water)?;
    canvas.ctx.paint()?;
    canvas.ink(ICE, 1.);
    for (x, y) in [
        (0., 0.),
        (0., 74.),
        (44., 70.),
        (90., 78.),
        (150., 70.),
        (210., 77.),
        (262., 69.),
        (width, 75.),
        (width, 0.),
    ] {
        canvas.ctx.line_to(x, y);
    }
    canvas.ctx.fill()?;

    let clock = clock.get(..5).unwrap_or(clock);
    canvas.text((14., 46.), (36., 110.), INK, clock, Align::Left)?;
    let (title, note) = match podman {
        Podman::Ready(list) if !list.is_empty() => {
            let (running, health, bad) = summary(list);
            let color = if bad { 0xb3171f } else { 0x3c6370 };
            canvas.text((306., 29.), (20., 170.), INK, &running, Align::Right)?;
            canvas.text((306., 52.), (16., 170.), color, &health, Align::Right)?;
            for (index, container) in list.iter().take(SEALS).enumerate() {
                let x = 80. + (index % 2) as f64 * 160.;
                let y = 116. + (index / 2) as f64 * 128.;
                cell(&canvas, (x, y), container)?;
            }
            if list.len() > SEALS {
                let more = format!("e mais {}", list.len() - SEALS);
                canvas.text((160., 474.), (14., 200.), WHITE, &more, Align::Center)?;
            }
            drop(canvas);
            return Ok(surface);
        }
        Podman::Ready(_) => ("Nenhum contêiner", "Nada rodando no Podman"),
        Podman::Waiting => ("Um momento", "Lendo os contêineres"),
        Podman::Missing => ("Podman não encontrado", "Instale o Podman neste computador"),
        Podman::Silent => ("Podman não responde", "Tentando de novo"),
    };
    canvas.text((306., 42.), (22., 170.), INK, "Podman", Align::Right)?;
    canvas.round([70., 282., 180., 30.], 14., ICE)?;
    seal(&canvas, (160., 230.), 1.9, State::Stopped, 286.)?;
    canvas.text((222., 176.), (28., 90.), WHITE, "z z z", Align::Left)?;
    canvas.text((160., 364.), (27., 296.), WHITE, title, Align::Center)?;
    canvas.text((160., 392.), (17., 296.), FOAM, note, Align::Center)?;
    drop(canvas);
    Ok(surface)
}

/// The seal of one container, its name and its numbers.
fn cell(canvas: &Canvas, (x, y): (f64, f64), container: &Container) -> Result<(), cairo::Error> {
    let state = container.state;
    // More memory, bigger seal. In steps, so it does not change at every reading.
    let gigabytes = container.memory.unwrap_or(0) as f64 / 1024_f64.powi(3);
    let scale = 0.8 + ((gigabytes / 7. * 20.).round() / 20.).min(0.25);
    seal(canvas, (x, y), scale, state, y + 34.)?;
    let ctx = &canvas.ctx;
    if runs(state) {
        // The whole computer at 40% already makes the roughest water.
        let rough = 1. + (container.cpu.unwrap_or(0.).round() / 8.).min(5.);
        let color = if state == State::Unhealthy {
            SICK
        } else {
            WAVE
        };
        canvas.ink(color, 1.);
        ctx.move_to(x - 64., y + 28.);
        for step in -16..=16 {
            let along = f64::from(step) * 4.;
            ctx.line_to(x + along, y + 24. + (along / 9.).sin() * rough);
        }
        // The same curve as a quadratic one through (x, y + 60).
        ctx.curve_to(x + 21., y + 49., x - 21., y + 49., x - 64., y + 28.);
        ctx.fill()?;
    } else {
        let color = if state == State::Stopped { ICE } else { RED };
        canvas.round([x - 60., y + 22., 120., 18.], 8., color)?;
    }
    let badge = match state {
        State::Crashed(_) => Some(ALARM),
        State::Unhealthy => Some(SICK),
        _ => None,
    };
    if let Some(color) = badge {
        canvas.disc(x + 44., y - 20., 13., color)?;
        canvas.text((x + 44., y - 13.), (20., 20.), WHITE, "!", Align::Center)?;
    }
    if state == State::Stopped {
        canvas.text((x + 34., y - 22.), (20., 40.), WHITE, "z z", Align::Left)?;
    }
    let name = shortened(canvas, &container.name, NAME.1)?;
    canvas.text((x, y + 59.), NAME, WHITE, &name, Align::Center)?;
    let (color, numbers) = match state {
        State::Crashed(code) => (0xffc9c6, format!("Caiu ({code})")),
        State::Stopped => (FOAM, "Parado".into()),
        _ => {
            let cpu = container.cpu.map(|cpu| cpu.round() as u64);
            let memory = container.memory.map_or_else(|| "--".into(), size);
            let cpu = super::percentage(cpu);
            (FOAM, format!("{cpu}   {memory}"))
        }
    };
    canvas.text((x, y + 77.), (15., NAME.1), color, &numbers, Align::Center)
}

/// A seal looking ahead, hidden by the water or the ice from `bottom` down.
fn seal(
    canvas: &Canvas,
    (x, y): (f64, f64),
    scale: f64,
    state: State,
    bottom: f64,
) -> Result<(), cairo::Error> {
    let ctx = &canvas.ctx;
    let at = |dx: f64, dy: f64| (x + dx * scale, y + dy * scale);
    let oval = |dy: f64, a: f64, b: f64, color| {
        ctx.save()?;
        let (x, y) = at(0., dy);
        ctx.translate(x, y);
        ctx.scale(a / b, 1.);
        canvas.disc(0., 0., b * scale, color)?;
        ctx.restore()
    };
    let arc = |(x, y): (f64, f64), radius: f64, from: f64, to: f64, width: f64| {
        canvas.ink(DARK, 1.);
        ctx.set_line_width(width * scale);
        ctx.new_path();
        ctx.arc(x, y, radius * scale, from, to);
        ctx.stroke()
    };
    ctx.save()?;
    ctx.rectangle(x - 80., 0., 160., bottom);
    ctx.clip();
    let fur = if state == State::Stopped {
        0x8d9aa3
    } else {
        0x66757f
    };
    oval(22., 31., 24., fur)?;
    oval(0., 26., 26., fur)?;
    oval(10., 18., 12., 0xd5dde0)?;
    oval(4., 5., 3.5, DARK)?;
    for side in [-1., 1.] {
        for (from, to) in [(10., 6.), (13., 15.)] {
            let (start, end) = (at(side * 10., from), at(side * 29., to));
            canvas.line(start, end, 1.3, 0xf4f7f8)?;
        }
        let eye = at(side * 11., -6.);
        match state {
            State::Stopped => arc(eye, 4., 0.3, PI - 0.3, 2.5)?,
            State::Crashed(_) => {
                for slope in [-4., 4.] {
                    let (start, end) = (
                        at(side * 11. - 4., -6. - slope),
                        at(side * 11. + 4., -6. + slope),
                    );
                    canvas.line(start, end, 3. * scale, DARK)?;
                }
            }
            _ => {
                canvas.disc(eye.0, eye.1, 4.5 * scale, DARK)?;
                let (x, y) = at(side * 11. + 1.5, -7.5);
                canvas.disc(x, y, 1.5 * scale, WHITE)?;
                if state == State::Unhealthy {
                    // Worried eyebrows, higher near the middle.
                    canvas.line(at(side * 6., -17.), at(side * 16., -13.), 3. * scale, DARK)?;
                }
            }
        }
    }
    match state {
        State::Running => arc(at(0., 9.), 5., 0.3, PI - 0.3, 2.)?,
        State::Stopped => {}
        _ => arc(at(0., 18.), 5., PI + 0.4, -0.4, 2.)?,
    }
    ctx.restore()
}

#[cfg(test)]
mod tests {
    use super::super::{containers::probe::*, probe::count};
    use super::*;
    use crate::palette::Theme;

    fn image_at(clock: &str, podman: &Podman) -> Vec<u32> {
        pixels(clock, podman, Theme::Focas)
    }

    fn image(list: Vec<Container>) -> Vec<u32> {
        image_at("14:20:10", &Podman::Ready(list))
    }

    #[test]
    fn each_state_has_its_own_ground() {
        let states = [
            (State::Crashed(137), RED),
            (State::Unhealthy, SICK),
            (State::Running, WAVE),
            (State::Stopped, ICE),
        ];
        for (state, ground) in states {
            let image = image(vec![container("a", state)]);
            // Below the seal, above the name.
            let area = [20, 140, 120, 22];
            for (_, other) in states {
                let found = count(&image, 320, area, other);
                assert_eq!(found > 400, other == ground, "{state:?}: {found}");
            }
        }
    }

    #[test]
    fn every_place_is_used_and_the_others_are_counted() {
        let seals = |number| image(vec![container("a", State::Stopped); number]);
        let ice = |image: &[u32], index: usize| {
            let area = [index % 2 * 160 + 20, 138 + index / 2 * 128, 120, 18];
            count(image, 320, area, ICE) > 1500
        };
        for number in 1..=6 {
            let image = seals(number);
            for index in 0..6 {
                assert_eq!(ice(&image, index), index < number, "{number}, {index}");
            }
        }
        let footer = |number| seals(number)[320 * 460..].to_vec();
        // Without a text, every row of the water has a single color.
        assert!(
            footer(6)
                .chunks(320)
                .all(|row| row.iter().all(|p| *p == row[0]))
        );
        assert!(footer(7) != footer(6) && footer(8) != footer(7));
    }

    #[test]
    fn long_names_stay_in_their_column() {
        let long = "W".repeat(80);
        let pair = |name: &str| {
            let list = [name, name].map(|name| container(name, State::Running));
            image(list.to_vec())
        };
        let (long, short) = (pair(&long), pair("a"));
        for x in [0, 157, 316] {
            for y in 155..200 {
                let row = y * 320 + x;
                assert!(long[row..row + 4] == short[row..row + 4], "{x}, {y}");
            }
        }
    }

    #[test]
    fn processor_moves_the_water_and_the_first_reading_works_without_it() {
        let with = |cpu| {
            let mut one = container("a", State::Running);
            one.cpu = cpu;
            // Only the waves, not the numbers.
            image(vec![one])[320 * 110..320 * 160].to_vec()
        };
        assert!(with(Some(0.)) != with(Some(40.)));
        assert!(with(None) == with(Some(0.)));
        assert!(with(Some(100.)) == with(Some(41.)));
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
            assert!(count(image, 320, [0, 340, 320, 30], WHITE) > 200);
            // Nothing touches the edges.
            for x in [0, 316] {
                assert_eq!(count(image, 320, [x, 340, 4, 60], WHITE), 0);
            }
            assert!(images[..index].iter().all(|other| other != image));
        }
    }

    #[test]
    fn seconds_do_not_change_the_drawing() {
        let podman = Podman::Ready(vec![container("a", State::Running)]);
        assert!(image_at("14:20:00", &podman) == image_at("14:20:59", &podman));
        assert!(image_at("14:20:00", &podman) != image_at("14:21:00", &podman));
    }
}
