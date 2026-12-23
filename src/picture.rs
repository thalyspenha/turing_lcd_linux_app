//! A picture of the user's choice, framed to fill the whole display.

use crate::panel::{HEIGHT, WIDTH};
use cairo::{Format, ImageSurface};
use image::{
    DynamicImage, ImageDecoder, ImageFormat, ImageReader, RgbaImage,
    imageops::{self, FilterType},
    metadata::Orientation,
};
use std::{fs, io::Cursor, path::Path};

/// Opens a PNG or JPEG and frames it at the panel size, centred, cropping what does not fit.
/// Phone photos are turned upright from their EXIF orientation. Transparency shows black.
pub fn load(path: &Path) -> Result<ImageSurface, String> {
    let name = path.display();
    let bytes = fs::read(path).map_err(|e| format!("Não foi possível abrir {name}: {e}"))?;
    let reader = ImageReader::new(Cursor::new(bytes.as_slice()))
        .with_guessed_format()
        .map_err(|e| format!("Não foi possível abrir {name}: {e}"))?;
    if reader.format() == Some(ImageFormat::Jpeg) && !jpeg_is_complete(&bytes) {
        return Err(format!(
            "Não foi possível abrir {name}: o arquivo JPEG está incompleto."
        ));
    }
    let mut decoder = reader
        .into_decoder()
        .map_err(|e| format!("Formato não suportado em {name}: {e}"))?;
    let orientation = decoder.orientation().unwrap_or(Orientation::NoTransforms);
    let mut image = DynamicImage::from_decoder(decoder)
        .map_err(|e| format!("Não foi possível abrir {name}: {e}"))?;
    image.apply_orientation(orientation);
    to_surface(&frame(&image.into_rgba8())).map_err(|e| format!("Erro ao preparar {name}: {e}"))
}

/// The JPEG decoder fills a truncated file with grey instead of failing.
/// A complete file has an end marker after its last scan; bytes inside a scan never form one,
/// and an EXIF thumbnail ends before the main picture starts.
fn jpeg_is_complete(bytes: &[u8]) -> bool {
    let last_scan = bytes.windows(2).rposition(|pair| pair == [0xff, 0xda]);
    last_scan.is_some_and(|at| bytes[at..].windows(2).any(|pair| pair == [0xff, 0xd9]))
}

/// Scales `image` to cover the panel, keeping its proportions, and crops the centre.
fn frame(image: &RgbaImage) -> RgbaImage {
    let (width, height) = image.dimensions();
    let (target_w, target_h) = (WIDTH as u32, HEIGHT as u32);
    let scale = f64::max(
        f64::from(target_w) / f64::from(width),
        f64::from(target_h) / f64::from(height),
    );
    let scaled_w = ((f64::from(width) * scale).round() as u32).max(target_w);
    let scaled_h = ((f64::from(height) * scale).round() as u32).max(target_h);
    let scaled = if (scaled_w, scaled_h) == (width, height) {
        image.clone()
    } else {
        imageops::resize(image, scaled_w, scaled_h, FilterType::CatmullRom)
    };
    let (x, y) = ((scaled_w - target_w) / 2, (scaled_h - target_h) / 2);
    imageops::crop_imm(&scaled, x, y, target_w, target_h).to_image()
}

/// Copies pixels into a Cairo RGB24 surface, blending transparency over black.
fn to_surface(image: &RgbaImage) -> Result<ImageSurface, cairo::Error> {
    let mut surface = ImageSurface::create(Format::Rgb24, WIDTH, HEIGHT)?;
    let stride = surface.stride() as usize;
    {
        let mut data = surface.data().map_err(|_| cairo::Error::SurfaceFinished)?;
        for (x, y, pixel) in image.enumerate_pixels() {
            let [r, g, b, a] = pixel.0.map(u32::from);
            let blend = |c: u32| (c * a + 127) / 255;
            // Cairo RGB24 stores each pixel as a native-endian 0x00RRGGBB word.
            let word = blend(r) << 16 | blend(g) << 8 | blend(b);
            let at = y as usize * stride + x as usize * 4;
            data[at..at + 4].copy_from_slice(&word.to_ne_bytes());
        }
    }
    surface.mark_dirty();
    Ok(surface)
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{Rgb, RgbImage, Rgba, RgbaImage};
    use std::{fs, path::PathBuf};

    const RED: u32 = 0xff0000;
    const GREEN: u32 = 0x00ff00;
    const BLUE: u32 = 0x0000ff;

    fn rgb(color: u32) -> Rgb<u8> {
        let [_, r, g, b] = color.to_be_bytes();
        Rgb([r, g, b])
    }

    /// Bands of colors across `width` (vertical stripes) or down `height` (horizontal ones).
    fn bands(width: u32, height: u32, across: bool, colors: &[u32]) -> RgbImage {
        RgbImage::from_fn(width, height, |x, y| {
            let (pos, size) = if across { (x, width) } else { (y, height) };
            rgb(colors[(pos * colors.len() as u32 / size) as usize])
        })
    }

    fn save(dir: &Path, name: &str, image: &RgbImage) -> PathBuf {
        let path = dir.join(name);
        image.save(&path).unwrap();
        path
    }

    fn pixel(surface: &mut ImageSurface, x: i32, y: i32) -> u32 {
        let stride = surface.stride() as usize;
        let data = surface.data().unwrap();
        let at = y as usize * stride + x as usize * 4;
        u32::from_ne_bytes(data[at..at + 4].try_into().unwrap()) & 0xffffff
    }

    /// The strongest channel, so JPEG noise does not matter.
    fn dominant(color: u32) -> u32 {
        let [_, r, g, b] = color.to_be_bytes();
        match (r > 128, g > 128, b > 128) {
            (true, false, false) => RED,
            (false, true, false) => GREEN,
            (false, false, true) => BLUE,
            _ => color,
        }
    }

    #[test]
    fn wide_image_is_cropped_in_the_center() {
        let dir = tempfile::tempdir().unwrap();
        let path = save(
            dir.path(),
            "larga.png",
            &bands(960, 480, true, &[RED, GREEN, BLUE]),
        );
        let mut surface = load(&path).unwrap();
        assert_eq!((surface.width(), surface.height()), (WIDTH, HEIGHT));
        for (x, y) in [(5, 240), (314, 240), (160, 5), (160, 474)] {
            assert_eq!(pixel(&mut surface, x, y), GREEN, "({x}, {y})");
        }
    }

    #[test]
    fn tall_image_is_cropped_in_the_center() {
        let dir = tempfile::tempdir().unwrap();
        let path = save(
            dir.path(),
            "alta.png",
            &bands(320, 1440, false, &[RED, GREEN, BLUE]),
        );
        let mut surface = load(&path).unwrap();
        for (x, y) in [(160, 5), (160, 474), (5, 240), (314, 240)] {
            assert_eq!(pixel(&mut surface, x, y), GREEN, "({x}, {y})");
        }
    }

    #[test]
    fn small_image_is_enlarged_to_cover() {
        let dir = tempfile::tempdir().unwrap();
        let path = save(dir.path(), "pequena.png", &bands(32, 48, true, &[BLUE]));
        let mut surface = load(&path).unwrap();
        assert_eq!((surface.width(), surface.height()), (WIDTH, HEIGHT));
        for (x, y) in [(0, 0), (319, 0), (0, 479), (319, 479)] {
            assert_eq!(pixel(&mut surface, x, y), BLUE, "({x}, {y})");
        }
    }

    #[test]
    fn transparent_png_is_drawn_over_black() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("vazia.png");
        let mut image = RgbaImage::from_pixel(64, 96, Rgba([255, 255, 255, 0]));
        // Half-transparent red in the middle shows the blend, not just the background.
        for y in 40..56 {
            for x in 24..40 {
                image.put_pixel(x, y, Rgba([255, 0, 0, 128]));
            }
        }
        image.save(&path).unwrap();
        let mut surface = load(&path).unwrap();
        assert_eq!(pixel(&mut surface, 5, 5), 0x000000);
        let [_, r, g, b] = pixel(&mut surface, 160, 240).to_be_bytes();
        assert!((120..=136).contains(&r) && g == 0 && b == 0, "{r} {g} {b}");
    }

    /// Inserts an EXIF APP1 segment with the given orientation right after the JPEG SOI marker.
    fn jpeg_with_orientation(jpeg: &[u8], orientation: u8) -> Vec<u8> {
        let mut tiff = b"MM\0\x2a\0\0\0\x08".to_vec();
        tiff.extend([0, 1]); // one IFD entry
        tiff.extend([0x01, 0x12, 0, 3, 0, 0, 0, 1, 0, orientation, 0, 0]);
        tiff.extend([0, 0, 0, 0]); // no next IFD
        let mut app1 = b"Exif\0\0".to_vec();
        app1.extend(tiff);
        let length = (app1.len() + 2) as u16;
        let mut out = jpeg[..2].to_vec();
        out.extend([0xff, 0xe1]);
        out.extend(length.to_be_bytes());
        out.extend(app1);
        out.extend(&jpeg[2..]);
        out
    }

    #[test]
    fn exif_orientation_is_applied() {
        let dir = tempfile::tempdir().unwrap();
        let plain = save(dir.path(), "plana.jpg", &bands(48, 32, true, &[RED, BLUE]));
        let rotated = dir.path().join("celular.jpg");
        fs::write(
            &rotated,
            jpeg_with_orientation(&fs::read(plain).unwrap(), 6),
        )
        .unwrap();
        let mut surface = load(&rotated).unwrap();
        // Orientation 6 turns the picture 90° clockwise: the left half ends on top.
        assert_eq!(dominant(pixel(&mut surface, 160, 40)), RED);
        assert_eq!(dominant(pixel(&mut surface, 160, 440)), BLUE);
    }

    #[test]
    fn jpeg_with_data_after_the_end_is_accepted() {
        let dir = tempfile::tempdir().unwrap();
        let plain = save(dir.path(), "base.jpg", &bands(64, 96, true, &[GREEN]));
        let mut bytes = fs::read(plain).unwrap();
        // Some phones append extra records after the end marker.
        bytes.extend(b"\xff\xdaTRAILER sem fim");
        bytes.extend(b"\xff\xd9");
        let path = dir.path().join("celular.jpg");
        fs::write(&path, bytes).unwrap();
        let mut surface = load(&path).unwrap();
        assert_eq!(dominant(pixel(&mut surface, 160, 240)), GREEN);
    }

    #[test]
    fn large_photo_loads_quickly_enough() {
        let dir = tempfile::tempdir().unwrap();
        let path = save(
            dir.path(),
            "grande.jpg",
            &bands(4000, 3000, true, &[RED, GREEN, BLUE]),
        );
        let started = std::time::Instant::now();
        let mut surface = load(&path).unwrap();
        eprintln!("4000 × 3000 em {:?}", started.elapsed());
        assert_eq!(dominant(pixel(&mut surface, 160, 240)), GREEN);
    }

    #[test]
    fn missing_or_invalid_file_is_reported() {
        let dir = tempfile::tempdir().unwrap();
        let missing = dir.path().join("sumiu.png");
        let text = dir.path().join("foto.jpg");
        fs::write(&text, "não é imagem").unwrap();
        let whole = save(
            dir.path(),
            "inteira.jpg",
            &bands(320, 480, true, &[RED, BLUE]),
        );
        let bytes = fs::read(&whole).unwrap();
        let truncated = dir.path().join("cortada.jpg");
        fs::write(&truncated, &bytes[..bytes.len() / 2]).unwrap();
        for path in [missing, text, truncated] {
            let name = path.file_name().unwrap().to_str().unwrap().to_owned();
            let error = load(&path)
                .err()
                .unwrap_or_else(|| panic!("{name} foi aceito"));
            assert!(error.contains(&name), "{error}");
        }
    }
}
