//! What the drawings of the themes about the weather share.

use crate::{usage, weather::Report};
use cairo::{Context, FontSlant, FontWeight, Format, ImageSurface};
use std::f64::consts::{PI, TAU};

const BRASS: u32 = 0xc99a3e;
const INK: u32 = 0x2a2118;
pub const SIGN: u32 = 0xfff8e6;

#[derive(Clone, Copy)]
pub enum Align {
    Left,
    Center,
    Right,
}

/// The colors of the pictures of the weather.
pub struct Sky {
    /// The sun, the moon and the lightning.
    pub light: u32,
    pub cloud: u32,
    pub water: u32,
    pub snow: u32,
}

pub struct Canvas {
    pub ctx: Context,
}

impl Canvas {
    pub fn new(width: i32, height: i32) -> Result<(ImageSurface, Self), cairo::Error> {
        let surface = ImageSurface::create(Format::Rgb24, width, height)?;
        let ctx = Context::new(&surface)?;
        ctx.select_font_face("Cantarell", FontSlant::Normal, FontWeight::Bold);
        Ok((surface, Self { ctx }))
    }

    pub fn ink(&self, rgb: u32, alpha: f64) {
        let [_, r, g, b] = rgb.to_be_bytes().map(|value| f64::from(value) / 255.);
        self.ctx.set_source_rgba(r, g, b, alpha);
    }

    /// The outline of a box with round corners.
    pub fn outline(&self, [x, y, w, h]: [f64; 4], radius: f64) {
        let ctx = &self.ctx;
        ctx.new_path();
        ctx.arc(x + w - radius, y + radius, radius, -PI / 2., 0.);
        ctx.arc(x + w - radius, y + h - radius, radius, 0., PI / 2.);
        ctx.arc(x + radius, y + h - radius, radius, PI / 2., PI);
        ctx.arc(x + radius, y + radius, radius, PI, PI * 1.5);
        ctx.close_path();
    }

    pub fn round(&self, area: [f64; 4], radius: f64, rgb: u32) -> Result<(), cairo::Error> {
        self.ink(rgb, 1.);
        self.outline(area, radius);
        self.ctx.fill()
    }

    pub fn block(&self, [x, y, w, h]: [f64; 4], rgb: u32) -> Result<(), cairo::Error> {
        self.ink(rgb, 1.);
        self.ctx.rectangle(x, y, w, h);
        self.ctx.fill()
    }

    pub fn disc(&self, x: f64, y: f64, radius: f64, rgb: u32) -> Result<(), cairo::Error> {
        self.ink(rgb, 1.);
        self.ctx.new_path();
        self.ctx.arc(x, y, radius, 0., TAU);
        self.ctx.fill()
    }

    pub fn line(
        &self,
        from: (f64, f64),
        to: (f64, f64),
        width: f64,
        rgb: u32,
    ) -> Result<(), cairo::Error> {
        self.ink(rgb, 1.);
        self.ctx.set_line_width(width);
        self.ctx.move_to(from.0, from.1);
        self.ctx.line_to(to.0, to.1);
        self.ctx.stroke()
    }

    /// Text at most `room` wide. A longer one gets smaller letters.
    pub fn text(
        &self,
        (x, y): (f64, f64),
        (size, room): (f64, f64),
        rgb: u32,
        text: &str,
        align: Align,
    ) -> Result<(), cairo::Error> {
        self.ink(rgb, 1.);
        self.ctx.set_font_size(size);
        let mut width = self.ctx.text_extents(text)?.x_advance();
        if width > room {
            self.ctx.set_font_size((size * room / width).floor());
            width = self.ctx.text_extents(text)?.x_advance();
        }
        let offset = match align {
            Align::Left => 0.,
            Align::Center => width / 2.,
            Align::Right => width,
        };
        self.ctx.move_to(x - offset, y);
        self.ctx.show_text(text)
    }

    fn cloud(&self, (x, y): (f64, f64), scale: f64, rgb: u32) -> Result<(), cairo::Error> {
        for (dx, dy, radius) in [(-13., 0., 9.), (0., -6., 13.), (13., -1., 9.5)] {
            self.disc(x + dx * scale, y + dy * scale, radius * scale, rgb)?;
        }
        let base = [x - 21. * scale, y - scale, 43. * scale, 10. * scale];
        self.round(base, 5. * scale, rgb)
    }

    /// A picture of the condition around a point. An unknown one has none.
    pub fn sky(
        &self,
        (x, y): (f64, f64),
        scale: f64,
        code: u8,
        daylight: bool,
        colors: &Sky,
    ) -> Result<(), cairo::Error> {
        let at = |dx: f64, dy: f64| (x + dx * scale, y + dy * scale);
        let width = 3. * scale;
        let drops = |places: &[f64]| {
            places.iter().try_for_each(|drop| {
                self.line(at(*drop, 9.), at(drop - 5., 20.), width, colors.water)
            })
        };
        match code {
            0 | 1 if daylight => {
                self.disc(x, y, 13. * scale, colors.light)?;
                for ray in 0..8 {
                    let (sin, cos) = (f64::from(ray) * TAU / 8.).sin_cos();
                    let end = |radius: f64| at(cos * radius, sin * radius);
                    self.line(end(18.), end(24.), width, colors.light)?;
                }
                Ok(())
            }
            0 | 1 => {
                // Everything but a second disc, which leaves the crescent over any background.
                self.ctx.save()?;
                self.ctx.new_path();
                let reach = 40. * scale;
                self.ctx
                    .rectangle(x - reach, y - reach, reach * 2., reach * 2.);
                let bite = at(8., -7.);
                self.ctx.new_sub_path();
                self.ctx.arc_negative(bite.0, bite.1, 16. * scale, TAU, 0.);
                self.ctx.close_path();
                self.ctx.clip();
                self.disc(x, y, 18. * scale, colors.light)?;
                self.ctx.restore()
            }
            2 | 3 => self.cloud(at(0., 2.), scale, colors.cloud),
            45 | 48 => {
                self.cloud(at(0., -5.), scale, colors.cloud)?;
                self.line(at(-21., 11.), at(16., 11.), width, colors.cloud)?;
                self.line(at(-14., 18.), at(22., 18.), width, colors.cloud)
            }
            51..=67 | 80..=82 => {
                self.cloud(at(0., -5.), scale, colors.cloud)?;
                drops(&[-11., 1., 13.])
            }
            95..=99 => {
                self.cloud(at(0., -5.), scale, colors.cloud)?;
                drops(&[-11., 16.])?;
                self.ink(colors.light, 1.);
                for (dx, dy) in [
                    (4., 5.),
                    (-4., 15.),
                    (1., 15.),
                    (-3., 25.),
                    (8., 12.),
                    (3., 12.),
                ] {
                    let (x, y) = at(dx, dy);
                    self.ctx.line_to(x, y);
                }
                self.ctx.fill()
            }
            71..=77 | 85 | 86 => {
                self.cloud(at(0., -5.), scale, colors.cloud)?;
                [-12., 0., 12.].iter().try_for_each(|flake| {
                    let (x, y) = at(*flake, 14.);
                    self.disc(x, y, 2.5 * scale, colors.snow)
                })
            }
            _ => Ok(()),
        }
    }

    /// Covers the middle of the screen while there is no city to ask about.
    pub fn sign(&self, (x, y): (f64, f64)) -> Result<(), cairo::Error> {
        self.round([x - 152., y - 30., 304., 60.], 10., BRASS)?;
        self.round([x - 148., y - 26., 296., 52.], 7., SIGN)?;
        let place = (x, y + 9.);
        self.text(place, (26., 270.), INK, "Escolha a cidade", Align::Center)
    }
}

/// Whole degrees, never `-0°`.
pub fn degrees(temperature: f64) -> String {
    format!("{}°", temperature.round() as i64)
}

/// The point of the compass, in Portuguese.
pub fn compass(from: f64) -> &'static str {
    const POINTS: [&str; 8] = ["N", "NE", "L", "SE", "S", "SO", "O", "NO"];
    POINTS[(from / 45.).round().rem_euclid(8.) as usize]
}

/// When an old reading was made. The day matters if it was not today.
pub fn read_at(report: &Report, now: i64) -> String {
    if usage::date(report.read_at) == usage::date(now) {
        format!("às {}", usage::time(report.read_at))
    } else {
        usage::day_time(report.read_at)
    }
}
