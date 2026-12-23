//! The animated character: its frames, and the mood that chooses between them.

use cairo::{Format, ImageSurface};
use image::{ImageReader, RgbaImage, imageops};
use std::{
    env,
    ffi::OsString,
    fs,
    path::{Path, PathBuf},
};

/// How much each sheet pixel grows on the LCD.
const SCALE: u32 = 2;
/// Largest frame on the LCD, so the character fits between the clock and the metrics.
const LARGEST: (u32, u32) = (320, 140);
const MAX_FRAMES: i64 = 24;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Mood {
    #[default]
    Calm,
    Walking,
    Furious,
}

impl Mood {
    pub const ALL: [Self; 3] = [Self::Calm, Self::Walking, Self::Furious];

    /// Name of the strip and of its key in `sprites.toml`.
    pub fn name(self) -> &'static str {
        match self {
            Self::Calm => "parado",
            Self::Walking => "andando",
            Self::Furious => "furioso",
        }
    }

    fn of(cpu: u64) -> Self {
        match cpu {
            0..30 => Self::Calm,
            30..=70 => Self::Walking,
            _ => Self::Furious,
        }
    }
}

/// Follows the CPU, but only changes after two readings in a row ask for the same mood.
#[derive(Default)]
pub struct MoodTracker {
    mood: Mood,
    candidate: Option<Mood>,
}

impl MoodTracker {
    pub fn update(&mut self, cpu: Option<u64>) -> Mood {
        let wanted = cpu.map(Mood::of).filter(|wanted| *wanted != self.mood);
        if wanted.is_some() && wanted == self.candidate {
            self.mood = wanted.unwrap_or_default();
            self.candidate = None;
        } else {
            self.candidate = wanted;
        }
        self.mood
    }
}

/// `$XDG_CONFIG_HOME/turing/sprites`, or `~/.config/turing/sprites`.
pub fn folder() -> Option<PathBuf> {
    folder_from(env::var_os("XDG_CONFIG_HOME"), env::var_os("HOME"))
}

fn folder_from(xdg: Option<OsString>, home: Option<OsString>) -> Option<PathBuf> {
    // The XDG spec says relative values must be ignored.
    xdg.map(PathBuf::from)
        .filter(|dir| dir.is_absolute())
        .or_else(|| home.map(|home| PathBuf::from(home).join(".config")))
        .map(|dir| dir.join("turing/sprites"))
}

#[derive(Clone)]
pub struct Sprites {
    /// In `Mood::ALL` order.
    frames: [Vec<ImageSurface>; 3],
}

impl Sprites {
    /// Reads one horizontal strip per mood. `sprites.toml` says how many frames each one has.
    pub fn load(dir: &Path) -> Result<Self, String> {
        let list = dir.join("sprites.toml");
        let text = fs::read_to_string(&list)
            .map_err(|e| format!("Não foi possível ler {}: {e}", list.display()))?;
        let counts: toml::Table = text.parse().map_err(|e: toml::de::Error| {
            format!("{} inválido: {}", list.display(), e.message())
        })?;
        let strip = |mood: Mood| {
            let name = mood.name();
            let count = counts
                .get(name)
                .and_then(toml::Value::as_integer)
                .filter(|count| (1..=MAX_FRAMES).contains(count))
                .ok_or_else(|| {
                    format!(
                        "Em {}, {name} deve ser o número de quadros, de 1 a {MAX_FRAMES}.",
                        list.display()
                    )
                })?;
            split(&dir.join(format!("{name}.png")), count as u32)
        };
        let [calm, walking, furious] = Mood::ALL.map(strip);
        Ok(Self {
            frames: [calm?, walking?, furious?],
        })
    }

    #[cfg(test)]
    pub(crate) fn from_frames(frames: [Vec<ImageSurface>; 3]) -> Self {
        Self { frames }
    }

    pub fn frames(&self, mood: Mood) -> &[ImageSurface] {
        &self.frames[mood as usize]
    }
}

fn split(path: &Path, count: u32) -> Result<Vec<ImageSurface>, String> {
    let name = path.display();
    let strip = ImageReader::open(path)
        .map_err(|e| format!("Não foi possível abrir {name}: {e}"))?
        .decode()
        .map_err(|e| format!("Não foi possível abrir {name}: {e}"))?
        .into_rgba8();
    let (width, height) = (strip.width() / count, strip.height());
    if width == 0 || !strip.width().is_multiple_of(count) {
        return Err(format!(
            "{name} tem {} pixels de largura, que não se dividem em {count} quadros iguais.",
            strip.width()
        ));
    }
    if width * SCALE > LARGEST.0 || height * SCALE > LARGEST.1 {
        return Err(format!(
            "Os quadros de {name} têm {width} × {height}, e o limite é {} × {}.",
            LARGEST.0 / SCALE,
            LARGEST.1 / SCALE
        ));
    }
    (0..count)
        .map(|index| {
            let frame = imageops::crop_imm(&strip, index * width, 0, width, height).to_image();
            to_surface(&frame).map_err(|e| format!("Erro ao preparar {name}: {e}"))
        })
        .collect()
}

/// Enlarges `frame` without smoothing it, into a premultiplied ARGB32 surface.
fn to_surface(frame: &RgbaImage) -> Result<ImageSurface, cairo::Error> {
    let (width, height) = (frame.width() * SCALE, frame.height() * SCALE);
    let mut surface = ImageSurface::create(Format::ARgb32, width as i32, height as i32)?;
    let stride = surface.stride() as usize;
    {
        let mut data = surface.data().map_err(|_| cairo::Error::SurfaceFinished)?;
        for y in 0..height {
            for x in 0..width {
                let [r, g, b, a] = frame.get_pixel(x / SCALE, y / SCALE).0.map(u32::from);
                let blend = |c: u32| (c * a + 127) / 255;
                let word = a << 24 | blend(r) << 16 | blend(g) << 8 | blend(b);
                let at = y as usize * stride + x as usize * 4;
                data[at..at + 4].copy_from_slice(&word.to_ne_bytes());
            }
        }
    }
    surface.mark_dirty();
    Ok(surface)
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{Rgba, RgbaImage};

    const CLEAR: Rgba<u8> = Rgba([0, 0, 0, 0]);

    /// Three strips of `count` frames, each frame in its own colour with a clear corner.
    fn folder_with(count: u32, size: (u32, u32), toml: &str) -> tempfile::TempDir {
        let colors = [[255, 0, 0, 255], [0, 255, 0, 255], [0, 0, 255, 255]].map(Rgba);
        let dir = tempfile::tempdir().unwrap();
        for mood in Mood::ALL {
            RgbaImage::from_fn(count * size.0, size.1, |x, y| {
                if x % size.0 == 0 && y == 0 {
                    CLEAR
                } else {
                    colors[(x / size.0) as usize % 3]
                }
            })
            .save(dir.path().join(format!("{}.png", mood.name())))
            .unwrap();
        }
        std::fs::write(dir.path().join("sprites.toml"), toml).unwrap();
        dir
    }

    const THREE: &str = "parado = 3\nandando = 3\nfurioso = 3\n";

    #[test]
    fn frames_are_split_and_doubled() {
        let dir = folder_with(3, (10, 12), THREE);
        let mut sprites = Sprites::load(dir.path()).unwrap();
        for frames in &mut sprites.frames {
            assert_eq!(frames.len(), 3);
            for (surface, color) in frames.iter_mut().zip([0xffff0000, 0xff00ff00, 0xff0000ff]) {
                assert_eq!((surface.width(), surface.height()), (20, 24));
                let stride = surface.stride() as usize;
                let data = surface.data().unwrap();
                let pixel = |x: usize, y: usize| {
                    let at = y * stride + x * 4;
                    u32::from_ne_bytes(data[at..at + 4].try_into().unwrap())
                };
                // One sheet pixel becomes a sharp 2 x 2 block.
                assert_eq!([pixel(0, 0), pixel(1, 1)], [0, 0]);
                assert_eq!([pixel(2, 0), pixel(0, 2), pixel(19, 23)], [color; 3]);
            }
        }
        assert_eq!(sprites.frames(Mood::Walking).len(), 3);
    }

    #[test]
    fn bad_folders_are_explained() {
        let error = |dir: &Path| Sprites::load(dir).err().unwrap();
        assert!(error(Path::new("/nao/existe/sprites")).contains("/nao/existe/sprites"));
        let check = |size, toml: &str, expected: &str| {
            let dir = folder_with(3, size, toml);
            let message = error(dir.path());
            assert!(message.contains(expected), "{message}");
        };
        check((10, 12), "parado = 0\nandando = 3\nfurioso = 3", "parado");
        check((10, 12), "parado = 25\nandando = 3\nfurioso = 3", "parado");
        check((10, 12), "parado = 3\nfurioso = 3", "andando");
        check((10, 12), "parado = [", "sprites.toml");
        // 30 pixels do not split into 4 equal frames.
        check(
            (10, 12),
            "parado = 3\nandando = 4\nfurioso = 3",
            "andando.png",
        );
        check((200, 90), THREE, "parado.png");
        check((100, 100), THREE, "parado.png");
        let dir = folder_with(3, (10, 12), THREE);
        std::fs::write(dir.path().join("furioso.png"), "não é imagem").unwrap();
        assert!(error(dir.path()).contains("furioso.png"));
    }

    #[test]
    fn mood_needs_two_readings_in_a_row() {
        use Mood::*;
        let mut tracker = MoodTracker::default();
        let moods = [10, 50, 10, 50, 50, 71, 71].map(|cpu| tracker.update(Some(cpu)));
        assert_eq!(moods, [Calm, Calm, Calm, Calm, Walking, Walking, Furious]);
        for (cpu, expected) in [(29, Calm), (30, Walking), (70, Walking), (71, Furious)] {
            let mut tracker = MoodTracker::default();
            tracker.update(Some(cpu));
            assert_eq!(tracker.update(Some(cpu)), expected, "{cpu}%");
        }
        // Two different new bands in a row do not add up, and a gap starts the count again.
        let mut tracker = MoodTracker::default();
        let moods =
            [Some(50), Some(90), Some(50), None, Some(50), Some(50)].map(|cpu| tracker.update(cpu));
        assert_eq!(moods, [Calm, Calm, Calm, Calm, Calm, Walking]);
    }

    #[test]
    fn folder_follows_xdg_and_falls_back_to_home() {
        let home = || Some("/home/u".into());
        assert_eq!(
            folder_from(Some("/xdg".into()), home()),
            Some("/xdg/turing/sprites".into())
        );
        for xdg in [None, Some("relativo".into())] {
            assert_eq!(
                folder_from(xdg, home()),
                Some("/home/u/.config/turing/sprites".into())
            );
        }
        assert_eq!(folder_from(None, None), None);
    }
}
