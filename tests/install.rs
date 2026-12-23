//! Runs `bin/install` and `bin/uninstall` against a temporary home folder.

use std::{
    fs,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    process::{Command, Output},
};

fn script(name: &str, home: &Path, build: &Path, args: &[&str]) -> Output {
    Command::new("sh")
        .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join("bin").join(name))
        .args(args)
        .env_clear()
        .env("PATH", std::env::var_os("PATH").unwrap())
        .env("HOME", home)
        .env("TURING_BUILD_DIR", build)
        .output()
        .unwrap()
}

fn fake_build(dir: &Path) -> PathBuf {
    let build = dir.join("release");
    fs::create_dir_all(&build).unwrap();
    for name in ["turing", "turing-gui"] {
        fs::write(build.join(name), format!("#!/bin/sh\necho {name}\n")).unwrap();
    }
    build
}

#[test]
fn install_places_launcher_files_and_uninstall_removes_only_them() {
    let dir = tempfile::tempdir().unwrap();
    let home = dir.path().join("casa com espaço");
    let build = fake_build(dir.path());
    let applications = home.join(".local/share/applications");
    fs::create_dir_all(&applications).unwrap();
    fs::write(applications.join("outro.desktop"), "preservar").unwrap();
    let autostart = home.join(".config/autostart");
    fs::create_dir_all(&autostart).unwrap();
    fs::write(autostart.join("outro.desktop"), "preservar").unwrap();

    for _ in 0..2 {
        let output = script("install", &home, &build, &["--no-build"]);
        assert!(output.status.success(), "{output:?}");
    }
    let bin = home.join(".local/bin");
    for name in ["turing", "turing-gui"] {
        let mode = fs::metadata(bin.join(name)).unwrap().permissions().mode();
        assert_eq!(mode & 0o755, 0o755, "{name}");
    }
    let entry = fs::read_to_string(applications.join("turing.desktop")).unwrap();
    let gui = bin.join("turing-gui");
    // Launchers do not read the shell PATH, so the entry names the binary in full.
    assert!(
        entry.contains(&format!("Exec=\"{}\"\n", gui.display())),
        "{entry}"
    );
    for line in [
        "Name=Turing\n",
        "Icon=turing\n",
        "Terminal=false\n",
        "StartupWMClass=turing\n",
    ] {
        assert!(entry.contains(line), "{line}");
    }
    if let Ok(check) = Command::new("desktop-file-validate")
        .arg(applications.join("turing.desktop"))
        .output()
    {
        assert!(check.status.success(), "{check:?}");
        assert!(check.stdout.is_empty(), "{check:?}");
    }
    let icon = home.join(".local/share/icons/hicolor/scalable/apps/turing.svg");
    assert!(fs::read_to_string(&icon).unwrap().starts_with("<svg"));
    // The session opens the same entry at login, so the app starts in the tray.
    assert_eq!(
        fs::read_to_string(autostart.join("turing.desktop")).unwrap(),
        entry
    );

    let output = script("uninstall", &home, &build, &[]);
    assert!(output.status.success(), "{output:?}");
    assert!(!bin.join("turing").exists());
    assert!(!bin.join("turing-gui").exists());
    assert!(!applications.join("turing.desktop").exists());
    assert!(!autostart.join("turing.desktop").exists());
    assert!(!icon.exists());
    for folder in [&applications, &autostart] {
        assert_eq!(
            fs::read_to_string(folder.join("outro.desktop")).unwrap(),
            "preservar"
        );
    }
    // Uninstalling twice is harmless.
    assert!(script("uninstall", &home, &build, &[]).status.success());
}

/// KDE turns an entry off by writing `Hidden=true` into the user's copy.
#[test]
fn install_keeps_autostart_turned_off_by_the_user() {
    let dir = tempfile::tempdir().unwrap();
    let home = dir.path().join("casa");
    let build = fake_build(dir.path());
    let entry = home.join(".config/autostart/turing.desktop");
    fs::create_dir_all(entry.parent().unwrap()).unwrap();
    let off = "[Desktop Entry]\nExec=turing-gui\nHidden=true\n";
    fs::write(&entry, off).unwrap();
    let output = script("install", &home, &build, &["--no-build"]);
    assert!(output.status.success(), "{output:?}");
    assert_eq!(fs::read_to_string(&entry).unwrap(), off);
    assert!(
        String::from_utf8_lossy(&output.stdout).contains("desligada"),
        "{output:?}"
    );
}

#[test]
fn install_stops_before_copying_when_a_binary_is_missing() {
    let dir = tempfile::tempdir().unwrap();
    let home = dir.path().join("casa");
    let build = fake_build(dir.path());
    fs::remove_file(build.join("turing-gui")).unwrap();
    let output = script("install", &home, &build, &["--no-build"]);
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("turing-gui"));
    assert!(!home.join(".local/bin/turing").exists());
}

#[test]
fn unknown_options_are_rejected() {
    let dir = tempfile::tempdir().unwrap();
    let build = fake_build(dir.path());
    for name in ["install", "uninstall"] {
        let output = script(name, dir.path(), &build, &["--xyz"]);
        assert!(!output.status.success(), "{name}");
        assert!(String::from_utf8_lossy(&output.stderr).contains("--xyz"));
    }
    assert!(!dir.path().join(".local").exists());
}

#[test]
fn udev_rule_matches_the_display_detection() {
    let rule =
        fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("packaging/70-turing.rules"))
            .unwrap();
    // Same identifiers as usb::detect, tagged for the logged-in user on any distro.
    assert!(rule.contains("ATTRS{idVendor}==\"1a86\", ATTRS{idProduct}==\"5722\""));
    assert!(rule.contains("ATTRS{serial}==\"USB35INCHIPSV2\""));
    for line in rule.lines().filter(|l| l.starts_with("SUBSYSTEM")) {
        assert!(line.ends_with("TAG+=\"uaccess\""), "{line}");
    }
}

#[test]
fn paths_the_launcher_cannot_quote_are_refused() {
    let dir = tempfile::tempdir().unwrap();
    let home = dir.path().join("casa$x");
    let build = fake_build(dir.path());
    let output = script("install", &home, &build, &["--no-build"]);
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("não aceita"));
    assert!(!home.exists());
}

#[test]
fn desktop_template_is_valid_for_the_appimage() {
    let template = Path::new(env!("CARGO_MANIFEST_DIR")).join("packaging/turing.desktop");
    let entry = fs::read_to_string(&template).unwrap();
    // Inside the AppImage the binary sits on the PATH that AppRun sets up.
    assert!(entry.contains("\nExec=turing-gui\n"));
    if let Ok(check) = Command::new("desktop-file-validate")
        .arg(&template)
        .output()
    {
        assert!(check.status.success(), "{check:?}");
        assert!(check.stdout.is_empty(), "{check:?}");
    }
}
