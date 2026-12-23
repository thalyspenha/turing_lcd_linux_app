//! Cuts the character's three strips out of the Donkey Kong sheet, once.
//! `cargo run --release --example recortar_folha -- FOLHA.png PASTA`

use image::{Rgba, RgbaImage, imageops};
use std::{error::Error, fs, path::Path};

const BACKGROUND: Rgba<u8> = Rgba([0, 255, 255, 255]);
/// Smaller shapes are loose pixels or pieces of text.
const SMALLEST: usize = 200;

/// The breathing goes up and back down, since the last frame does not lead into the first.
/// Name, left, right, top and bottom of the row, then the frames used, counting from 0.
type Row = (&'static str, [u32; 4], &'static [usize]);

const ROWS: [Row; 3] = [
    ("parado", [0, 490, 20, 72], &[0, 3, 5, 8, 10, 8, 5, 3]),
    ("andando", [0, 950, 195, 248], &[0, 3, 7, 10, 13, 17]),
    ("furioso", [0, 640, 1275, 1342], &[3, 4, 5, 6, 7, 8]),
];

type Shape = Vec<(u32, u32)>;

/// Every connected shape of the sheet. Rows overlap, so a plain crop would catch neighbours.
fn shapes(sheet: &RgbaImage) -> Vec<Shape> {
    let (width, height) = sheet.dimensions();
    let mut seen = vec![false; (width * height) as usize];
    let mut found = Vec::new();
    for start in 0..width * height {
        let mut pending = vec![(start % width, start / width)];
        let mut shape = Shape::new();
        while let Some((x, y)) = pending.pop() {
            let at = (y * width + x) as usize;
            if seen[at] || *sheet.get_pixel(x, y) == BACKGROUND {
                continue;
            }
            seen[at] = true;
            shape.push((x, y));
            for ny in y.saturating_sub(1)..=(y + 1).min(height - 1) {
                for nx in x.saturating_sub(1)..=(x + 1).min(width - 1) {
                    pending.push((nx, ny));
                }
            }
        }
        if shape.len() >= SMALLEST {
            found.push(shape);
        }
    }
    found
}

fn span(values: impl Iterator<Item = u32> + Clone) -> (u32, u32) {
    (values.clone().min().unwrap_or(0), values.max().unwrap_or(0))
}

fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let [sheet, folder] = args.as_slice() else {
        return Err("Use recortar_folha FOLHA.png PASTA".into());
    };
    let folder = Path::new(folder);
    for (name, ..) in ROWS {
        if folder.join(format!("{name}.png")).exists() {
            return Err(format!("{} já tem os sprites.", folder.display()).into());
        }
    }
    let sheet = image::open(sheet)?.into_rgba8();
    let shapes = shapes(&sheet);
    let mut strips = Vec::new();
    let mut list = String::new();
    for (name, [left, right, top, bottom], used) in ROWS {
        let mut row: Vec<&Shape> = shapes
            .iter()
            .filter(|shape| {
                let (x0, x1) = span(shape.iter().map(|p| p.0));
                let (y0, y1) = span(shape.iter().map(|p| p.1));
                (left..right).contains(&((x0 + x1) / 2)) && (top..bottom).contains(&((y0 + y1) / 2))
            })
            .collect();
        row.sort_by_key(|shape| span(shape.iter().map(|p| p.0)).0);
        let frames = used
            .iter()
            .map(|index| row.get(*index).copied())
            .collect::<Option<Vec<_>>>()
            .ok_or_else(|| format!("{name}: só {} quadros encontrados.", row.len()))?;
        let offset = frames.first().map(|shape| {
            let base = span(shape.iter().map(|p| p.1)).1;
            let feet = shape.iter().filter(|p| p.1 + 2 >= base).map(|p| p.0);
            let (x0, x1) = span(shape.iter().map(|p| p.0));
            ((x0 + x1) / 2).saturating_sub(span(feet).0)
        });
        // Planted feet must not slide. Only the walk moves them, so it follows the centre of mass.
        let middle = |shape: &Shape| {
            if name == "andando" {
                let sum: u64 = shape.iter().map(|p| u64::from(p.0)).sum();
                return (sum / shape.len() as u64) as u32;
            }
            let base = span(shape.iter().map(|p| p.1)).1;
            let feet = shape.iter().filter(|p| p.1 + 2 >= base).map(|p| p.0);
            let (x0, x1) = span(shape.iter().map(|p| p.0));
            // Keeps the distance between the left foot and the middle of the first frame.
            span(feet).0 + offset.unwrap_or(0).min(x1 - x0)
        };
        let half = frames
            .iter()
            .map(|shape| {
                let (x0, x1) = span(shape.iter().map(|p| p.0));
                (middle(shape) - x0).max(x1 - middle(shape)) + 1
            })
            .max()
            .unwrap_or(1);
        let height = frames
            .iter()
            .map(|shape| {
                let (y0, y1) = span(shape.iter().map(|p| p.1));
                y1 - y0 + 1
            })
            .max()
            .unwrap_or(1);
        let mut strip = RgbaImage::new(half * 2 * frames.len() as u32, height);
        for (index, shape) in frames.iter().enumerate() {
            let base = span(shape.iter().map(|p| p.1)).1;
            let mut frame = RgbaImage::new(half * 2, height);
            for (x, y) in shape.iter() {
                frame.put_pixel(
                    x + half - middle(shape),
                    y + height - 1 - base,
                    *sheet.get_pixel(*x, *y),
                );
            }
            imageops::replace(&mut strip, &frame, (index as u32 * half * 2).into(), 0);
        }
        println!(
            "{name}: {} de {} quadros, {} × {height} cada",
            frames.len(),
            row.len(),
            half * 2
        );
        list += &format!("{name} = {}\n", frames.len());
        strips.push((name, strip));
    }
    fs::create_dir_all(folder)?;
    for (name, strip) in strips {
        strip.save(folder.join(format!("{name}.png")))?;
    }
    fs::write(folder.join("sprites.toml"), list)?;
    turing::sprite::Sprites::load(folder)?;
    println!("Sprites prontos em {}", folder.display());
    Ok(())
}
