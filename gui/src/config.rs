//! Window preferences saved as TOML between sessions.

use crate::preview::Settings;
use serde::{Deserialize, Serialize};
use std::{
    fs, io,
    path::{Path, PathBuf},
};
use turing::{palette::Theme, weather::City};

pub use turing::preferences::path;

/// Longest pause the window offers, in seconds.
pub const MAX_INTERVAL: u64 = 3600;

/// Value of `theme` when the window shows only a picture.
const IMAGE: &str = "imagem";

/// Every key is optional, so a partial file keeps the defaults for the rest.
/// Numbers are read as `i64` to report out-of-range values instead of failing the whole file.
#[derive(Default, Deserialize)]
#[serde(default)]
struct Stored {
    theme: Option<String>,
    brightness: Option<i64>,
    interval: Option<i64>,
    image: Option<PathBuf>,
    /// Read apart, so a bad city does not fail the whole file.
    city: Option<toml::Value>,
}

#[derive(Serialize)]
struct Written<'a> {
    theme: &'a str,
    brightness: u8,
    interval: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    image: Option<&'a str>,
    /// A table, so it must come last.
    #[serde(skip_serializing_if = "Option::is_none")]
    city: Option<&'a City>,
}

/// Reads the preferences. A missing file gives the defaults silently.
/// Anything unusable falls back to the defaults and is described in the returned warning.
pub fn load(path: &Path) -> (Settings, Option<String>) {
    let mut settings = Settings::default();
    let text = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return (settings, None),
        Err(error) => {
            return (
                settings,
                Some(format!("Não foi possível ler {}: {error}", path.display())),
            );
        }
    };
    let stored: Stored = match toml::from_str(&text) {
        Ok(stored) => stored,
        Err(error) => {
            return (
                settings,
                Some(format!(
                    "{} inválido, usando os valores padrão: {}",
                    path.display(),
                    error.message()
                )),
            );
        }
    };
    let mut problems = Vec::new();
    let wants_image = stored.theme.as_deref() == Some(IMAGE);
    match stored.image {
        Some(image) if image.is_file() => {
            settings.image = Some(image);
            settings.show_image = wants_image;
        }
        Some(image) => problems.push(format!("Imagem {} não encontrada.", image.display())),
        None if wants_image => problems.push("Tema imagem sem o caminho em image.".into()),
        None => {}
    }
    if let Some(name) = stored.theme.filter(|_| !wants_image) {
        match name.parse::<Theme>() {
            Ok(theme) => settings.theme = theme,
            Err(error) => problems.push(error),
        }
    }
    if let Some(value) = stored.brightness {
        match u8::try_from(value).ok().filter(|n| *n <= 100) {
            Some(percent) => settings.brightness = percent,
            None => problems.push(format!("Brilho {value} fora da faixa de 0 a 100.")),
        }
    }
    if let Some(value) = stored.interval {
        match u64::try_from(value)
            .ok()
            .filter(|n| (1..=MAX_INTERVAL).contains(n))
        {
            Some(seconds) => settings.interval = seconds,
            None => problems.push(format!(
                "Pausa {value} fora da faixa de 1 a {MAX_INTERVAL} s."
            )),
        }
    }
    if let Some(value) = stored.city {
        match value.try_into::<City>().ok().filter(City::is_valid) {
            Some(city) => settings.city = Some(city),
            None => problems.push("Cidade incompleta ou fora do mapa.".into()),
        }
    }
    let warning = (!problems.is_empty()).then(|| {
        format!(
            "{} Usando o padrão nesses itens de {}.",
            problems.join(" "),
            path.display()
        )
    });
    (settings, warning)
}

/// Writes the preferences through a temporary file, so a crash never leaves half a file.
pub fn save(path: &Path, settings: &Settings) -> io::Result<()> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    // TOML holds only UTF-8, so a path in another encoding is not remembered.
    let image = settings.image.as_deref().and_then(Path::to_str);
    let name = if settings.show_image && image.is_some() {
        IMAGE.to_owned()
    } else {
        settings.theme.name().to_lowercase()
    };
    let body = toml::to_string(&Written {
        theme: &name,
        brightness: settings.brightness,
        interval: settings.interval,
        image,
        city: settings.city.as_ref(),
    })
    .map_err(io::Error::other)?;
    let temporary = path.with_extension("toml.tmp");
    fs::write(
        &temporary,
        format!("# Preferências da janela Turing, salvas automaticamente.\n{body}"),
    )?;
    fs::rename(temporary, path)
}

/// Remembers what is on disk, so the file is written only when a preference changes.
pub struct Store {
    path: Option<PathBuf>,
    saved: Settings,
    /// Whether this session has already replaced the file.
    written: bool,
    /// Whether the window left the Sprite theme by itself, because the character did not open.
    pub theme_rejected: bool,
}

impl Store {
    /// Loads the file at `path`. Returns the store, the settings to apply and any warning.
    pub fn open(path: Option<PathBuf>) -> (Self, Settings, Option<String>) {
        let (settings, warning) = path.as_deref().map(load).unwrap_or_default();
        (
            Self {
                path,
                saved: settings.clone(),
                written: false,
                theme_rejected: false,
            },
            settings,
            warning,
        )
    }

    /// Saves `current` when it differs from the last saved value.
    /// An invalid file stays untouched until the user changes something.
    pub fn keep(&mut self, current: Settings) -> Option<String> {
        if current == self.saved {
            return None;
        }
        // What the window could not open on its own stays in the file until the user changes
        // something. The picture cannot be cleared by hand, so its absence is enough to tell.
        if !self.written {
            let mut kept = current.clone();
            if kept.image.is_none() {
                kept.image.clone_from(&self.saved.image);
                kept.show_image = self.saved.show_image;
            }
            if self.theme_rejected && self.saved.theme == Theme::Sprite {
                kept.theme = Theme::Sprite;
            }
            if kept == self.saved {
                return None;
            }
        }
        self.written = true;
        // Remember the attempt even on failure, so a read-only folder is not retried every frame.
        self.saved = current;
        let path = self.path.as_deref()?;
        save(path, &self.saved)
            .err()
            .map(|error| format!("Não foi possível salvar {}: {error}", path.display()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(contents: &str) -> (tempfile::TempDir, PathBuf) {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.toml");
        fs::write(&path, contents).unwrap();
        (dir, path)
    }

    #[test]
    fn missing_file_gives_defaults_without_warning() {
        let dir = tempfile::tempdir().unwrap();
        let (settings, warning) = load(&dir.path().join("turing/config.toml"));
        assert_eq!(settings, Settings::default());
        assert_eq!(warning, None);
    }

    #[test]
    fn saved_preferences_come_back() {
        let dir = tempfile::tempdir().unwrap();
        // The folder does not exist yet, as on a first run.
        let path = dir.path().join("turing/config.toml");
        let chosen = Settings {
            theme: Theme::Terminal,
            brightness: 0,
            interval: MAX_INTERVAL,
            ..Settings::default()
        };
        save(&path, &chosen).unwrap();
        assert_eq!(load(&path), (chosen.clone(), None));
        let text = fs::read_to_string(&path).unwrap();
        assert!(text.contains("theme = \"terminal\""), "{text}");
        assert_eq!(fs::read_dir(path.parent().unwrap()).unwrap().count(), 1);
        let again = Settings {
            brightness: 100,
            ..chosen
        };
        save(&path, &again).unwrap();
        assert_eq!(load(&path).0, again);
    }

    #[test]
    fn invalid_toml_keeps_defaults_and_warns() {
        for contents in ["theme = ", "brightness = \"alto\"", "[[[", "interval = 1.5"] {
            let (_dir, path) = file(contents);
            let (settings, warning) = load(&path);
            assert_eq!(settings, Settings::default(), "{contents}");
            assert!(warning.unwrap().contains("inválido"), "{contents}");
        }
    }

    #[test]
    fn out_of_range_values_fall_back_one_by_one() {
        let (_dir, path) = file("theme = \"matrix\"\nbrightness = 101\ninterval = 0\n");
        let (settings, warning) = load(&path);
        assert_eq!(settings, Settings::default());
        let warning = warning.unwrap();
        for part in ["matrix", "Brilho 101", "Pausa 0"] {
            assert!(warning.contains(part), "{warning}");
        }
        let (_dir, path) = file("brightness = -5\ninterval = 3601\ntheme = \"terminal\"\n");
        let (settings, warning) = load(&path);
        assert_eq!(settings.theme, Theme::Terminal);
        assert_eq!(settings.brightness, Settings::default().brightness);
        assert_eq!(settings.interval, 1);
        assert!(warning.unwrap().contains("Brilho -5"));
    }

    #[test]
    fn partial_file_and_unknown_keys_keep_the_rest() {
        let (_dir, path) = file("brightness = 55\nfuture = true\n");
        let (settings, warning) = load(&path);
        assert_eq!(warning, None);
        assert_eq!(
            settings,
            Settings {
                brightness: 55,
                ..Settings::default()
            }
        );
    }

    #[test]
    fn store_writes_only_after_a_change() {
        let (_dir, path) = file("brightness = 101\n");
        let (mut store, settings, warning) = Store::open(Some(path.clone()));
        assert!(warning.is_some());
        assert_eq!(store.keep(settings.clone()), None);
        assert_eq!(fs::read_to_string(&path).unwrap(), "brightness = 101\n");
        let changed = Settings {
            interval: 5,
            ..settings
        };
        assert_eq!(store.keep(changed.clone()), None);
        assert_eq!(load(&path), (changed.clone(), None));
        // Without a home folder there is nowhere to save, and nothing fails.
        let (mut nowhere, settings, warning) = Store::open(None);
        assert_eq!((settings, warning), (Settings::default(), None));
        assert_eq!(nowhere.keep(changed), None);
    }

    /// A stand-in for a picture: loading the preferences only checks that the file is there.
    fn picture(dir: &Path) -> PathBuf {
        let path = dir.join("minhas fotos").join("praia \"ção\".jpg");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, "").unwrap();
        path
    }

    fn city() -> City {
        City {
            name: "Springfield".into(),
            region: "Ilinóis, EUA".into(),
            latitude: 39.80172,
            longitude: -89.64371,
        }
    }

    #[test]
    fn city_round_trips() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.toml");
        let chosen = Settings {
            theme: Theme::Estacao,
            // The picture comes before the city in the file.
            image: Some(picture(dir.path())),
            city: Some(city()),
            ..Settings::default()
        };
        save(&path, &chosen).unwrap();
        assert_eq!(load(&path), (chosen, None));
        // The command line reads the same file.
        assert_eq!(City::saved(&path), Some(city()));
    }

    #[test]
    fn invalid_city_keeps_the_rest() {
        for city in [
            "city = 3",
            "[city]\nname = \"X\"",
            "[city]\nname = \"X\"\nregion = \"\"\nlatitude = 139.0\nlongitude = 0.0",
        ] {
            let (_dir, path) = file(&format!("brightness = 55\n{city}\n"));
            let (settings, warning) = load(&path);
            assert_eq!((settings.brightness, settings.city), (55, None), "{city}");
            assert!(warning.unwrap().contains("Cidade"), "{city}");
        }
    }

    #[test]
    fn image_choice_round_trips() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.toml");
        let shown = Settings {
            image: Some(picture(dir.path())),
            show_image: true,
            ..Settings::default()
        };
        save(&path, &shown).unwrap();
        assert_eq!(load(&path), (shown.clone(), None));
        assert!(
            fs::read_to_string(&path)
                .unwrap()
                .contains("theme = \"imagem\"")
        );
        // With a panel on display, the picture is only remembered.
        let remembered = Settings {
            theme: Theme::Terminal,
            show_image: false,
            ..shown
        };
        save(&path, &remembered).unwrap();
        assert_eq!(load(&path), (remembered, None));
    }

    #[test]
    fn sprite_theme_round_trips() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.toml");
        let chosen = Settings {
            theme: Theme::Sprite,
            ..Settings::default()
        };
        save(&path, &chosen).unwrap();
        let text = fs::read_to_string(&path).unwrap();
        assert!(text.contains("theme = \"sprite\""), "{text}");
        assert_eq!(load(&path), (chosen, None));
    }

    #[test]
    fn rejected_saved_sprite_stays_in_the_file_until_a_change() {
        let contents = "theme = \"sprite\"\n";
        let (_dir, path) = file(contents);
        let (mut store, _, _) = Store::open(Some(path.clone()));
        // The folder of the character is missing, so the window went back to the first theme.
        store.theme_rejected = true;
        assert_eq!(store.keep(Settings::default()), None);
        assert_eq!(fs::read_to_string(&path).unwrap(), contents);
        // The same theme chosen by the user is a change like any other.
        store.theme_rejected = false;
        assert_eq!(store.keep(Settings::default()), None);
        assert_eq!(load(&path), (Settings::default(), None));
        // Choosing a character that does not open must not leave it on disk.
        let sprite = Settings {
            theme: Theme::Sprite,
            ..Settings::default()
        };
        assert_eq!(store.keep(sprite), None);
        store.theme_rejected = true;
        assert_eq!(store.keep(Settings::default()), None);
        assert_eq!(load(&path), (Settings::default(), None));
    }

    #[test]
    fn image_theme_without_path_falls_back() {
        let (_dir, path) = file("theme = \"imagem\"\nbrightness = 55\n");
        let (settings, warning) = load(&path);
        assert_eq!(
            settings,
            Settings {
                brightness: 55,
                ..Settings::default()
            }
        );
        assert!(warning.unwrap().contains("sem o caminho"));
    }

    #[test]
    fn missing_saved_image_falls_back_without_rewriting() {
        let contents = "theme = \"imagem\"\nimage = \"/nao/existe/foto.jpg\"\n";
        let (_dir, path) = file(contents);
        let (mut store, settings, warning) = Store::open(Some(path.clone()));
        assert_eq!(settings, Settings::default());
        // The row is narrow, so the reason comes before the name of the preferences file.
        assert!(
            warning
                .unwrap()
                .starts_with("Imagem /nao/existe/foto.jpg não encontrada.")
        );
        assert_eq!(store.keep(settings), None);
        assert_eq!(fs::read_to_string(&path).unwrap(), contents);
    }

    #[test]
    fn rejected_saved_image_stays_in_the_file_until_a_change() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.toml");
        let saved = Settings {
            image: Some(picture(dir.path())),
            show_image: true,
            ..Settings::default()
        };
        save(&path, &saved).unwrap();
        let before = fs::read_to_string(&path).unwrap();
        let (mut store, _, _) = Store::open(Some(path.clone()));
        // The worker could not decode the file, so the window went back to the panel.
        assert_eq!(store.keep(Settings::default()), None);
        assert_eq!(fs::read_to_string(&path).unwrap(), before);
        let changed = Settings {
            brightness: 50,
            ..Settings::default()
        };
        assert_eq!(store.keep(changed.clone()), None);
        assert_eq!(load(&path), (changed.clone(), None));
        // A bad picture chosen now may already be on disk, and must not stay there.
        let bad = Settings {
            image: saved.image,
            show_image: true,
            ..changed.clone()
        };
        assert_eq!(store.keep(bad), None);
        assert_eq!(store.keep(changed.clone()), None);
        assert_eq!(load(&path), (changed, None));
    }

    #[test]
    fn store_reports_a_failed_write_once() {
        let (_dir, blocker) = file("");
        // A regular file where the folder should be makes every write fail.
        let (mut store, settings, _) = Store::open(Some(blocker.join("config.toml")));
        let changed = Settings {
            brightness: 50,
            ..settings
        };
        assert!(
            store
                .keep(changed.clone())
                .unwrap()
                .contains("Não foi possível salvar")
        );
        assert_eq!(store.keep(changed), None);
    }
}
