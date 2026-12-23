use super::{HEIGHT, WIDTH, percentage};
use crate::{metrics::Stats, palette::Palette};
use cairo::{Context, FontSlant, FontWeight, Format, ImageSurface, LinearGradient, RadialGradient};
use std::f64::consts::TAU;

fn ink(ctx: &Context, rgb: u32) {
    let [_, r, g, b] = rgb.to_be_bytes();
    ctx.set_source_rgb(r as f64 / 255., g as f64 / 255., b as f64 / 255.);
}

fn gotham(ctx: &Context, gold: u32) -> Result<(), cairo::Error> {
    let sky = RadialGradient::new(109., 98., 40., 109., 98., 185.);
    sky.add_color_stop_rgb(0., 0.36, 0.45, 0.52);
    sky.add_color_stop_rgb(0.5, 0.11, 0.20, 0.31);
    sky.add_color_stop_rgb(1., 0.03, 0.055, 0.095);
    ctx.set_source(&sky)?;
    ctx.paint()?;
    let beam = LinearGradient::new(0., 110., 0., 254.);
    beam.add_color_stop_rgba(0., 1., 0.81, 0.22, 0.48);
    beam.add_color_stop_rgba(1., 1., 0.89, 0.46, 0.08);
    ctx.set_source(&beam)?;
    ctx.move_to(36., 114.);
    ctx.line_to(174., 256.);
    ctx.line_to(182., 89.);
    ctx.fill()?;

    ctx.save()?;
    ctx.translate(109., 98.);
    ctx.rotate(-0.16);
    ctx.save()?;
    ctx.scale(1., 0.64);
    ink(ctx, gold);
    ctx.arc(0., 0., 79., 0., TAU);
    ctx.fill()?;
    ctx.restore()?;
    ink(ctx, 0x050a11);
    // Mirror the two scalloped wings around the head.
    for side in [-1., 1.] {
        ctx.save()?;
        ctx.scale(side, 1.);
        ctx.move_to(-0.5, -15.);
        ctx.line_to(5., -15.);
        ctx.line_to(9., -25.);
        ctx.line_to(11., -9.);
        ctx.curve_to(23., -5., 36., -19., 30., -32.);
        ctx.curve_to(53., -28., 70., -15., 71., 5.);
        ctx.curve_to(62., -2., 48., 1., 46., 16.);
        ctx.curve_to(39., 9., 28., 10., 25., 23.);
        ctx.curve_to(16., 15., 6., 23., -0.5, 39.);
        ctx.fill()?;
        ctx.restore()?;
    }
    ctx.restore()?;

    for (layer, color) in [0x192a40, 0x101b2b, 0x060b13].into_iter().enumerate() {
        let mut x = -8;
        for i in 0..24 {
            if x >= 240 {
                break;
            }
            let seed = (i * 43 + layer * 17) % 73;
            let w = 12 + seed % 17;
            let y = 165 + layer * 39 + seed;
            ink(ctx, color);
            let rect = |x: usize, y: usize, w: usize, h: usize| {
                ctx.rectangle(x as f64, y as f64, w as f64, h as f64)
            };
            ctx.save()?;
            ctx.translate(x as f64, 0.);
            rect(0, y, w, 160);
            rect(3, y - 6, w - 6, 8);
            if i % 3 == 1 {
                rect(6, y - 14, w - 11, 12);
                rect(w / 2, y - 35, 1, 24);
            }
            ctx.fill()?;
            for row in (y + 5..320).step_by(7) {
                for col in (3..w - 2).step_by(5) {
                    let light = (row * 37 + col * 11 + seed) % 19;
                    if light < 6 {
                        ink(ctx, if light == 0 { gold } else { 0x415573 });
                        rect(col, row, 2, 3);
                        ctx.fill()?;
                    }
                }
            }
            ctx.restore()?;
            x += w as i32 + 2;
        }
    }
    Ok(())
}

pub(super) fn draw(stats: &Stats, palette: &Palette) -> Result<ImageSurface, cairo::Error> {
    let surface = ImageSurface::create(Format::Rgb24, HEIGHT, WIDTH)?;
    let ctx = Context::new(&surface)?;
    let gold = palette.accent;
    let white = palette.foreground;
    gotham(&ctx, gold)?;
    ink(&ctx, palette.background);
    ctx.move_to(243., 0.);
    ctx.line_to(480., 0.);
    ctx.line_to(480., 320.);
    ctx.line_to(209., 320.);
    ctx.close_path();
    ctx.fill()?;
    ctx.move_to(243., 0.);
    ctx.line_to(209., 320.);
    ink(&ctx, gold);
    ctx.set_line_width(3.);
    ctx.stroke()?;

    ctx.select_font_face("monospace", FontSlant::Normal, FontWeight::Bold);
    let text = |x: f64, y: f64, size: f64, color, s: &str, right: bool| {
        ink(&ctx, color);
        ctx.set_font_size(size);
        let offset = if right {
            ctx.text_extents(s)?.x_advance()
        } else {
            0.
        };
        ctx.move_to(x - offset, y);
        ctx.show_text(s)
    };
    text(259., 30., 16., gold, "GOTHAM", false)?;
    text(462., 30., 13., 0xa0b4cc, &stats.uptime, true)?;
    text(462., 78., 42., white, &stats.clock, true)?;
    for (i, (name, value, detail)) in [
        ("CPU", stats.cpu, &stats.cpu_temp),
        ("GPU", stats.gpu, &stats.gpu_temp),
        ("RAM", Some(stats.ram), &stats.memory),
    ]
    .into_iter()
    .enumerate()
    {
        let y = 128. + 72. * i as f64;
        let x = 252. - 7. * i as f64;
        text(x, y, 21., gold, name, false)?;
        text(x + 47., y, 14., 0xb5c8de, detail, false)?;
        text(462., y, 28., white, &percentage(value), true)?;
        let step = (462. - x) / 30.;
        for j in 0..30 {
            ink(
                &ctx,
                if j * 100 < value.unwrap_or_default() * 30 {
                    gold
                } else {
                    0x28374a
                },
            );
            ctx.rectangle(x + j as f64 * step, y + 11., step - 2., 11.);
            ctx.fill()?;
        }
    }
    Ok(surface)
}
