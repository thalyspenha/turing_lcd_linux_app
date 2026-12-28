//! The status line that hands Claude Code's limits to Turing.

use crate::usage::{self, Account, Limit};
use serde_json::{Map, Value, json};
use std::{
    fs, io,
    path::{Path, PathBuf},
};

const BAR: &str = " claude barra";

/// Saves the limits that Claude Code sent and returns the line to show there.
pub fn bar(input: &str, path: &Path, now: i64) -> String {
    let saved = usage::saved_limits(path);
    let known = saved.clone().unwrap_or_default();
    let received: Value = serde_json::from_str(input).unwrap_or_default();
    let mut account = known.clone();
    let mut changed = false;
    for (name, kept) in [
        ("five_hour", &mut account.five_hours),
        ("seven_day", &mut account.week),
    ] {
        let Some(limit) = Limit::parse(&received["rate_limits"][name], "used_percentage") else {
            continue;
        };
        // A session left open can still hold the numbers of a window that already ended.
        if kept
            .as_ref()
            .is_none_or(|kept| limit.resets_at + 60 >= kept.resets_at)
        {
            *kept = Some(limit);
            changed = true;
        }
    }
    if changed {
        account.read_at = Some(now);
        if let Err(error) = save(path, &account) {
            return format!("Turing: não foi possível salvar os limites ({error})");
        }
    }
    let parts: Vec<_> = [("5 h", &account.five_hours), ("semana", &account.week)]
        .into_iter()
        .filter_map(|(name, limit)| Some(format!("{name} {}%", limit.as_ref()?.used_at(now))))
        .collect();
    if parts.is_empty() {
        return "Turing: os limites chegam após a primeira resposta".into();
    }
    parts.join(" | ")
}

fn save(path: &Path, account: &Account) -> io::Result<()> {
    let window = |limit: &Limit| {
        json!({
            "used_percentage": limit.used,
            "resets_at": limit.resets_at,
        })
    };
    let mut saved = Map::new();
    saved.insert("read_at".into(), json!(account.read_at));
    for (name, limit) in [
        ("five_hour", &account.five_hours),
        ("seven_day", &account.week),
    ] {
        if let Some(limit) = limit {
            saved.insert(name.into(), window(limit));
        }
    }
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    replace(path, &Value::Object(saved).to_string())
}

/// Writes beside the file and renames, so nobody reads half of it.
pub(crate) fn replace(path: &Path, text: &str) -> io::Result<()> {
    // Several Claude Code sessions can write at the same time.
    let mut name = path.as_os_str().to_owned();
    name.push(format!(".{}.tmp", std::process::id()));
    let temporary = PathBuf::from(name);
    let written = fs::write(&temporary, text)
        .and_then(|_| match fs::metadata(path) {
            Ok(current) => fs::set_permissions(&temporary, current.permissions()),
            Err(_) => Ok(()),
        })
        .and_then(|_| fs::rename(&temporary, path));
    if written.is_err() {
        let _ = fs::remove_file(&temporary);
    }
    written
}

/// Claude Code's settings, with the text as it is on disk. No file counts as no settings.
fn read_settings(path: &Path) -> Result<(Map<String, Value>, Option<String>), String> {
    let text = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok((Map::new(), None)),
        Err(error) => return Err(format!("Não foi possível ler {}: {error}", path.display())),
    };
    match serde_json::from_str(&text) {
        Ok(Value::Object(settings)) => Ok((settings, Some(text))),
        _ => Err(format!(
            "{} não é um arquivo de configurações válido. Nada foi alterado.",
            path.display()
        )),
    }
}

fn write_settings(path: &Path, settings: Map<String, Value>) -> Result<(), String> {
    let text = format!("{:#}\n", Value::Object(settings));
    // A link keeps pointing to the same place.
    let target = fs::canonicalize(path).unwrap_or_else(|_| path.into());
    replace(&target, &text)
        .map_err(|error| format!("Não foi possível gravar {}: {error}", path.display()))
}

/// Whether the status line is Turing's. Another program's is an error, so it is never lost.
fn is_ours(settings: &Map<String, Value>) -> Result<bool, String> {
    let Some(line) = settings.get("statusLine").filter(|line| !line.is_null()) else {
        return Ok(false);
    };
    match line["command"].as_str() {
        Some(command) if command.ends_with(&format!("/turing'{BAR}")) => Ok(true),
        _ => Err("O Claude Code já usa outra barra de status. Nada foi alterado.".into()),
    }
}

/// Makes Claude Code call `exe` for its status line. Keeps a copy of the settings.
pub fn activate(path: &Path, exe: &Path) -> Result<(), String> {
    let (mut settings, original) = read_settings(path)?;
    is_ours(&settings)?;
    let exe = exe
        .to_str()
        .ok_or("O caminho do Turing tem caracteres inválidos.")?;
    let line = json!({
        "type": "command",
        "command": format!("'{}'{BAR}", exe.replace('\'', r"'\''")),
    });
    if settings.get("statusLine") == Some(&line) {
        return Ok(());
    }
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder).map_err(|error| error.to_string())?;
    }
    if original.is_some() {
        let mut backup = path.as_os_str().to_owned();
        backup.push(".turing-backup");
        fs::copy(path, &backup)
            .map_err(|error| format!("Não foi possível copiar as configurações: {error}"))?;
    }
    settings.insert("statusLine".into(), line);
    write_settings(path, settings)
}

/// Takes Turing's status line out and leaves everything else.
pub fn deactivate(path: &Path) -> Result<(), String> {
    let (mut settings, _) = read_settings(path)?;
    if !is_ours(&settings)? {
        return Ok(());
    }
    settings.shift_remove("statusLine");
    write_settings(path, settings)
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: i64 = 1_797_940_800;
    const EXE: &str = "/opt/meu app's/turing";

    fn input(five_hours: Option<(f64, i64)>, week: Option<(f64, i64)>) -> String {
        let window = |(used, at): (f64, i64)| json!({"used_percentage": used, "resets_at": at});
        let mut limits = Map::new();
        for (name, value) in [("five_hour", five_hours), ("seven_day", week)] {
            if let Some(value) = value {
                limits.insert(name.into(), window(value));
            }
        }
        json!({"model": {"id": "x"}, "rate_limits": limits}).to_string()
    }

    #[test]
    fn bar_saves_limits_and_prints_them() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("turing/claude.json");
        let text = input(Some((67.6, NOW + 60)), Some((41., NOW + 9000)));
        assert_eq!(bar(&text, &path, NOW), "5 h 68% | semana 41%");
        let saved = usage::saved_limits(&path).unwrap();
        let limit = |used, resets_at| Some(Limit { used, resets_at });
        assert_eq!(saved.five_hours, limit(68, NOW + 60));
        assert_eq!(saved.week, limit(41, NOW + 9000));
        assert_eq!(saved.read_at, Some(NOW));
        // No temporary file stays behind.
        let folder = path.parent().unwrap();
        assert_eq!(fs::read_dir(folder).unwrap().count(), 1);
    }

    #[test]
    fn bar_keeps_old_limits_when_none_come() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("claude.json");
        for text in ["{}", "isto não é JSON", ""] {
            assert!(bar(text, &path, NOW).contains("primeira resposta"));
            assert!(!path.exists());
        }
        bar(
            &input(Some((68., NOW + 60)), Some((41., NOW + 9000))),
            &path,
            NOW,
        );
        let before = fs::read(&path).unwrap();
        assert_eq!(bar("{}", &path, NOW + 5), "5 h 68% | semana 41%");
        assert_eq!(fs::read(&path).unwrap(), before);
        // Claude Code leaves out a window that has just renewed.
        let week = input(None, Some((42., NOW + 9000)));
        assert_eq!(bar(&week, &path, NOW + 61), "5 h 0% | semana 42%");
    }

    #[test]
    fn idle_session_does_not_bring_back_an_older_window() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("claude.json");
        let hours = 18_000;
        bar(&input(Some((5., NOW + hours)), None), &path, NOW);
        let old = input(Some((94., NOW - 10)), None);
        assert_eq!(bar(&old, &path, NOW + 1), "5 h 5%");
        let saved = usage::saved_limits(&path).unwrap();
        assert_eq!(saved.five_hours.unwrap().used, 5);
        assert_eq!(saved.read_at, Some(NOW));
    }

    #[test]
    fn activation_keeps_the_other_settings() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        let original = "{\n  \"zeta\": 1,\n  \"alfa\": {\"b\": [1, 2]}\n}\n";
        fs::write(&path, original).unwrap();
        activate(&path, Path::new(EXE)).unwrap();
        let backup = dir.path().join("settings.json.turing-backup");
        assert_eq!(fs::read_to_string(&backup).unwrap(), original);
        let active = fs::read_to_string(&path).unwrap();
        let settings: Value = serde_json::from_str(&active).unwrap();
        assert_eq!(settings["alfa"]["b"], json!([1, 2]));
        assert!(active.find("zeta") < active.find("alfa"), "{active}");
        assert_eq!(settings["statusLine"]["type"], "command");
        assert_eq!(
            settings["statusLine"]["command"],
            r"'/opt/meu app'\''s/turing' claude barra"
        );
        // Again: nothing changes, and the backup is still the original.
        activate(&path, Path::new(EXE)).unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), active);
        assert_eq!(fs::read_to_string(&backup).unwrap(), original);
        deactivate(&path).unwrap();
        let settings: Value = serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(settings, serde_json::from_str::<Value>(original).unwrap());
    }

    #[test]
    fn activation_works_without_settings_and_through_links() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("claude/settings.json");
        deactivate(&path).unwrap();
        assert!(!path.exists());
        activate(&path, Path::new(EXE)).unwrap();
        assert!(fs::read_to_string(&path).unwrap().contains("claude barra"));
        // Settings kept in a dotfiles folder stay a link.
        let link = dir.path().join("link.json");
        std::os::unix::fs::symlink(&path, &link).unwrap();
        deactivate(&link).unwrap();
        assert!(fs::symlink_metadata(&link).unwrap().is_symlink());
        assert_eq!(fs::read_to_string(&path).unwrap().trim(), "{}");
    }

    #[test]
    fn activation_refuses_what_it_cannot_keep() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        for contents in [
            "{ quebrado",
            "[]",
            r#"{"statusLine": {"type": "command", "command": "minha-barra.sh"}}"#,
        ] {
            fs::write(&path, contents).unwrap();
            assert!(activate(&path, Path::new(EXE)).is_err(), "{contents}");
            assert!(deactivate(&path).is_err(), "{contents}");
            assert_eq!(fs::read_to_string(&path).unwrap(), contents);
        }
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
    }
}
