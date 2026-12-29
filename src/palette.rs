use std::{
    env, fs,
    path::{Path, PathBuf},
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Theme {
    #[default]
    System,
    Terminal,
    Sprite,
    Batman,
    Ampulhetas,
    Cupom,
    Cassete,
    Planta,
    Estacao,
    Linha,
    Boletim,
    Focas,
    Quadro,
}

impl std::str::FromStr for Theme {
    type Err = String;

    fn from_str(name: &str) -> Result<Self, Self::Err> {
        match name {
            // "omarchy" is the old name, still found in saved preferences and scripts.
            "sistema" | "omarchy" => Ok(Self::System),
            "terminal" => Ok(Self::Terminal),
            "batman" => Ok(Self::Batman),
            "sprite" => Ok(Self::Sprite),
            "ampulhetas" => Ok(Self::Ampulhetas),
            "cupom" => Ok(Self::Cupom),
            "cassete" => Ok(Self::Cassete),
            "planta" => Ok(Self::Planta),
            // The window saves the name as it is shown, with accents.
            "estacao" | "estação" => Ok(Self::Estacao),
            "linha" | "linha do dia" => Ok(Self::Linha),
            "boletim" => Ok(Self::Boletim),
            "focas" => Ok(Self::Focas),
            "quadro" | "quadro de luz" => Ok(Self::Quadro),
            _ => Err(format!(
                "Tema desconhecido: {name}. Use sistema, terminal, sprite, batman, ampulhetas, cupom, cassete, planta, estacao, linha, boletim, focas ou quadro."
            )),
        }
    }
}

impl Theme {
    /// Every theme in the order the window shows them.
    pub const ALL: [Self; 13] = [
        Self::System,
        Self::Terminal,
        Self::Sprite,
        Self::Batman,
        Self::Ampulhetas,
        Self::Cupom,
        Self::Cassete,
        Self::Planta,
        Self::Estacao,
        Self::Linha,
        Self::Boletim,
        Self::Focas,
        Self::Quadro,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::System => "Sistema",
            Self::Terminal => "Terminal",
            Self::Sprite => "Sprite",
            Self::Batman => "Batman",
            Self::Ampulhetas => "Ampulhetas",
            Self::Cupom => "Cupom",
            Self::Cassete => "Cassete",
            Self::Planta => "Planta",
            Self::Estacao => "Estação",
            Self::Linha => "Linha do dia",
            Self::Boletim => "Boletim",
            Self::Focas => "Focas",
            Self::Quadro => "Quadro de luz",
        }
    }

    /// Whether the LCD must be turned on its side.
    pub fn landscape(self) -> bool {
        matches!(
            self,
            Self::Batman | Self::Cassete | Self::Planta | Self::Estacao | Self::Linha
        )
    }

    /// Whether the theme is about Claude and Codex, so the usage must be read.
    pub fn shows_usage(self) -> bool {
        matches!(self, Self::Ampulhetas | Self::Cupom)
    }

    /// Whether the theme is about the weather, so the service must be asked.
    pub fn shows_weather(self) -> bool {
        matches!(self, Self::Estacao | Self::Linha | Self::Boletim)
    }

    /// Whether the theme is about containers, so Podman must be asked.
    pub fn shows_containers(self) -> bool {
        matches!(self, Self::Focas | Self::Quadro)
    }

    pub fn palette(self) -> Palette {
        match self {
            // The ones after System have their own colors and only borrow this one as a filler.
            Self::System
            | Self::Sprite
            | Self::Ampulhetas
            | Self::Cupom
            | Self::Cassete
            | Self::Planta
            | Self::Estacao
            | Self::Linha
            | Self::Boletim
            | Self::Focas
            | Self::Quadro => Palette::omarchy(),
            Self::Batman => Palette {
                background: 0x080e18,
                foreground: 0xeaf3ff,
                accent: 0xffce36,
                gpu: 0xffce36,
                ram: 0xffce36,
            },
            Self::Terminal => Palette::TERMINAL,
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub struct Palette {
    pub background: u32,
    pub foreground: u32,
    pub accent: u32,
    pub gpu: u32,
    pub ram: u32,
}

impl Default for Palette {
    fn default() -> Self {
        Self {
            background: 0x10141c,
            foreground: 0xe2e8f0,
            accent: 0x61dafb,
            gpu: 0xc792ea,
            ram: 0xffcb6b,
        }
    }
}

impl Palette {
    pub const TERMINAL: Self = Self {
        background: 0x031108,
        foreground: 0x98ff9d,
        accent: 0x47ff67,
        gpu: 0x32df76,
        ram: 0x83f953,
    };

    pub fn omarchy_path() -> Option<PathBuf> {
        env::var_os("HOME")
            .map(|home| PathBuf::from(home).join(".local/state/omarchy/current/theme/colors.toml"))
    }

    pub fn omarchy() -> Self {
        Self::omarchy_path()
            .as_deref()
            .map(Self::load)
            .unwrap_or_default()
    }

    pub fn load(path: &Path) -> Self {
        let mut colors = Self::default();
        let Ok(theme) = fs::read_to_string(path) else {
            return colors;
        };
        for line in theme.lines() {
            let Some((key, value)) = line.split_once('=') else {
                continue;
            };
            let value = value.trim().trim_start_matches(['"', '\'', '#']);
            let Some(rgb) = value.get(..6).and_then(|s| u32::from_str_radix(s, 16).ok()) else {
                continue;
            };
            match key.trim() {
                "background" => colors.background = rgb,
                "foreground" => colors.foreground = rgb,
                "accent" => colors.accent = rgb,
                "magenta" => colors.gpu = rgb,
                "yellow" => colors.ram = rgb,
                _ => {}
            }
        }
        colors
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_theme_is_listed_once_with_a_name_that_parses_back() {
        assert_eq!(Theme::ALL[0], Theme::default());
        for theme in Theme::ALL {
            assert_eq!(theme.name().to_lowercase().parse::<Theme>(), Ok(theme));
        }
        assert_ne!(Theme::ALL[0], Theme::ALL[1]);
    }

    #[test]
    fn default_theme_is_sistema_and_the_old_name_still_works() {
        assert_eq!(Theme::default().name(), "Sistema");
        assert_eq!("sistema".parse(), Ok(Theme::default()));
        assert_eq!("omarchy".parse(), Ok(Theme::default()));
    }

    fn load_theme(contents: &str) -> Palette {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("colors.toml");
        fs::write(&path, contents).unwrap();
        Palette::load(&path)
    }

    #[test]
    fn light_theme() {
        let colors = load_theme(
            r##"
            background = "#ffffff"
            foreground = "#222222"
            accent = "#0066CC" # blue
            magenta = "#990099"
            yellow = "#996600"
        "##,
        );
        assert_eq!(
            colors,
            Palette {
                background: 0xffffff,
                foreground: 0x222222,
                accent: 0x0066cc,
                gpu: 0x990099,
                ram: 0x996600,
            }
        );
    }

    #[test]
    fn dark_theme() {
        let colors = load_theme(
            "
            background = '#161616'
            foreground = '#eeeeee'
            accent = #7daea3
            magenta = #d3869b
            yellow = #d8a657
        ",
        );
        assert_eq!(
            colors,
            Palette {
                background: 0x161616,
                foreground: 0xeeeeee,
                accent: 0x7daea3,
                gpu: 0xd3869b,
                ram: 0xd8a657,
            }
        );
    }

    #[test]
    fn incomplete_theme_keeps_defaults_for_missing_and_invalid_colors() {
        let colors = load_theme("accent = #123456\nforeground = #xyzxyz\nyellow = #12");
        assert_eq!(
            colors,
            Palette {
                accent: 0x123456,
                ..Palette::default()
            }
        );
    }

    #[test]
    fn missing_theme_uses_defaults() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(
            Palette::load(&dir.path().join("colors.toml")),
            Palette::default()
        );
    }
}
