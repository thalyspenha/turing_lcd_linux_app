//! Where the window keeps its preferences. The command line reads the city from there.

use std::{env, ffi::OsString, path::PathBuf};

/// `$XDG_CONFIG_HOME/turing/config.toml`, or `~/.config/turing/config.toml`.
pub fn path() -> Option<PathBuf> {
    path_from(env::var_os("XDG_CONFIG_HOME"), env::var_os("HOME"))
}

fn path_from(xdg: Option<OsString>, home: Option<OsString>) -> Option<PathBuf> {
    // The XDG spec says relative values must be ignored.
    xdg.map(PathBuf::from)
        .filter(|dir| dir.is_absolute())
        .or_else(|| home.map(|home| PathBuf::from(home).join(".config")))
        .map(|dir| dir.join("turing").join("config.toml"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn path_follows_xdg_and_falls_back_to_home() {
        let expected = |dir: &str| Some(Path::new(dir).join("turing/config.toml"));
        assert_eq!(
            path_from(Some("/xdg".into()), Some("/home/u".into())),
            expected("/xdg")
        );
        assert_eq!(
            path_from(Some("relativo".into()), Some("/home/u".into())),
            expected("/home/u/.config")
        );
        assert_eq!(
            path_from(None, Some("/home/u".into())),
            expected("/home/u/.config")
        );
        assert_eq!(path_from(None, None), None);
    }
}
