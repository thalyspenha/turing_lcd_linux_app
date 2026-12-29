use std::{fs, process::Command};

#[test]
fn preview_creates_png_and_preserves_existing_file() -> Result<(), Box<dyn std::error::Error>> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("painel.png");
    let mut command = Command::new(env!("CARGO_BIN_EXE_turing"));
    command
        .current_dir(dir.path())
        .env_remove("WAYLAND_DISPLAY")
        .env_remove("DISPLAY")
        .args(["preview", "painel.png"]);

    let first = command.output()?;
    assert!(
        first.status.success(),
        "{}",
        String::from_utf8_lossy(&first.stderr)
    );
    let original = fs::read(&path)?;
    let image = cairo::ImageSurface::create_from_png(&mut original.as_slice())?;
    assert_eq!((image.width(), image.height()), (320, 480));

    let second = command.output()?;
    assert_eq!(second.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&second.stderr).contains("painel.png"));
    assert_eq!(fs::read(path)?, original);
    Ok(())
}

#[test]
fn preview_theme_selection() -> Result<(), Box<dyn std::error::Error>> {
    let dir = tempfile::tempdir()?;
    let theme = dir.path().join(".local/state/omarchy/current/theme");
    fs::create_dir_all(&theme)?;
    fs::write(theme.join("colors.toml"), "background = '#123456'")?;

    for (args, file, expected) in [
        (vec!["default.png"], "default.png", 0x123456),
        (
            vec!["--theme", "terminal", "teste.png"],
            "teste.png",
            0x031108,
        ),
        (vec!["--theme", "sistema"], "preview.png", 0x123456),
        // The name this theme had before still works.
        (
            vec!["--theme", "omarchy", "antigo.png"],
            "antigo.png",
            0x123456,
        ),
    ] {
        let result = Command::new(env!("CARGO_BIN_EXE_turing"))
            .current_dir(dir.path())
            .env("HOME", dir.path())
            .arg("preview")
            .args(args)
            .output()?;
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        let mut image =
            cairo::ImageSurface::create_from_png(&mut fs::File::open(dir.path().join(file))?)?;
        assert_eq!((image.width(), image.height()), (320, 480));
        let data = image.data()?;
        let corner = u32::from_ne_bytes(data[..4].try_into()?);
        assert_eq!(corner & 0xffffff, expected);
    }
    Ok(())
}

#[test]
fn invalid_preview_theme_creates_no_file() -> std::io::Result<()> {
    let dir = tempfile::tempdir()?;
    for args in [vec!["--theme"], vec!["--theme", "xyz", "teste.png"]] {
        let result = Command::new(env!("CARGO_BIN_EXE_turing"))
            .current_dir(dir.path())
            .arg("preview")
            .args(args)
            .output()?;
        assert_eq!(result.status.code(), Some(1));
        assert!(String::from_utf8_lossy(&result.stderr).contains("terminal"));
        assert_eq!(fs::read_dir(dir.path())?.count(), 0);
    }
    Ok(())
}

#[test]
fn preview_with_image_writes_the_cropped_picture() -> Result<(), Box<dyn std::error::Error>> {
    let dir = tempfile::tempdir()?;
    // Blue in the middle, red on the far edges that the crop removes.
    let photo = image::RgbImage::from_fn(960, 480, |x, _| {
        if (320..640).contains(&x) {
            image::Rgb([0, 0, 255])
        } else {
            image::Rgb([255, 0, 0])
        }
    });
    photo.save(dir.path().join("foto com espaço.png"))?;
    let result = Command::new(env!("CARGO_BIN_EXE_turing"))
        .current_dir(dir.path())
        .args(["preview", "--image", "foto com espaço.png", "saida.png"])
        .output()?;
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let mut image =
        cairo::ImageSurface::create_from_png(&mut fs::File::open(dir.path().join("saida.png"))?)?;
    assert_eq!((image.width(), image.height()), (320, 480));
    let stride = image.stride() as usize;
    let data = image.data()?;
    for (x, y) in [(10, 10), (309, 469)] {
        let at = y * stride + x * 4;
        let pixel = u32::from_ne_bytes(data[at..at + 4].try_into()?);
        assert_eq!(pixel & 0xffffff, 0x0000ff, "({x}, {y})");
    }
    Ok(())
}

#[test]
fn preview_rejects_bad_images_without_creating_output() -> std::io::Result<()> {
    let dir = tempfile::tempdir()?;
    fs::write(dir.path().join("texto.jpg"), "não é imagem")?;
    for args in [
        vec!["--image", "texto.jpg", "saida.png"],
        vec!["--image", "sumiu.png", "saida.png"],
        vec!["--image", "texto.jpg", "--theme", "terminal", "saida.png"],
    ] {
        let result = Command::new(env!("CARGO_BIN_EXE_turing"))
            .current_dir(dir.path())
            .arg("preview")
            .args(&args)
            .output()?;
        assert_eq!(result.status.code(), Some(1), "{args:?}");
        let stderr = String::from_utf8_lossy(&result.stderr);
        assert!(
            stderr.contains(args[1]) || stderr.contains("--theme"),
            "{args:?}: {stderr}"
        );
        assert!(!dir.path().join("saida.png").exists(), "{args:?}");
    }
    Ok(())
}

#[test]
fn sprite_theme_preview() -> Result<(), Box<dyn std::error::Error>> {
    let dir = tempfile::tempdir()?;
    let sprites = dir.path().join("turing/sprites");
    let run = || {
        Command::new(env!("CARGO_BIN_EXE_turing"))
            .current_dir(dir.path())
            .env("XDG_CONFIG_HOME", dir.path())
            .args(["preview", "--theme", "sprite", "saida.png"])
            .output()
    };
    let missing = run()?;
    assert_eq!(missing.status.code(), Some(1));
    let error = String::from_utf8_lossy(&missing.stderr);
    assert!(error.contains(sprites.to_str().unwrap()), "{error}");
    assert!(!dir.path().join("saida.png").exists());

    fs::create_dir_all(&sprites)?;
    // The first calm frame is blue and the second one red.
    for name in ["parado", "andando", "furioso"] {
        let strip = image::RgbaImage::from_fn(40, 20, |x, _| {
            image::Rgba(if x < 20 {
                [0, 0, 255, 255]
            } else {
                [255, 0, 0, 255]
            })
        });
        strip.save(sprites.join(format!("{name}.png")))?;
    }
    fs::write(
        sprites.join("sprites.toml"),
        "parado = 2\nandando = 2\nfurioso = 2\n",
    )?;
    let result = run()?;
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let mut image =
        cairo::ImageSurface::create_from_png(&mut fs::File::open(dir.path().join("saida.png"))?)?;
    assert_eq!((image.width(), image.height()), (320, 480));
    let at = 140 * image.stride() as usize + 160 * 4;
    let pixel = u32::from_ne_bytes(image.data()?[at..at + 4].try_into()?);
    assert_eq!(pixel & 0xffffff, 0x0000ff);
    Ok(())
}

#[test]
fn batman_preview_is_landscape() -> Result<(), Box<dyn std::error::Error>> {
    let dir = tempfile::tempdir()?;
    let result = Command::new(env!("CARGO_BIN_EXE_turing"))
        .current_dir(dir.path())
        .args(["preview", "--theme", "batman", "gotham.png"])
        .output()?;
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert_eq!(
        image::image_dimensions(dir.path().join("gotham.png"))?,
        (480, 320)
    );
    Ok(())
}

#[test]
fn hourglass_preview_reads_the_records_of_this_computer() -> Result<(), Box<dyn std::error::Error>>
{
    let dir = tempfile::tempdir()?;
    let preview = |file: &str| -> Result<image::RgbImage, Box<dyn std::error::Error>> {
        let result = Command::new(env!("CARGO_BIN_EXE_turing"))
            .current_dir(dir.path())
            .env("HOME", dir.path())
            .env_remove("CLAUDE_CONFIG_DIR")
            .env_remove("CODEX_HOME")
            .env_remove("XDG_STATE_HOME")
            .args(["preview", "--theme", "ampulhetas", file])
            .output()?;
        let error = String::from_utf8_lossy(&result.stderr);
        assert!(result.status.success(), "{error}");
        Ok(image::open(dir.path().join(file))?.to_rgb8())
    };
    // Without records, the glasses are empty but the theme still works.
    let sand = |image: &image::RgbImage| {
        let sand = image::Rgb([0x3f, 0xd0, 0xc9]);
        image.pixels().filter(|pixel| **pixel == sand).count()
    };
    let empty = preview("vazia.png")?;
    assert_eq!(empty.dimensions(), (320, 480));
    assert_eq!(sand(&empty), 0);
    let sessions = dir.path().join(".codex/sessions/2026/12/22");
    fs::create_dir_all(&sessions)?;
    fs::write(
        sessions.join("a.jsonl"),
        r#"{"timestamp":"2026-12-22T12:00:00Z","payload":{"type":"token_count","rate_limits":{"limit_id":"codex","primary":{"used_percent":50,"window_minutes":300,"resets_at":99999999999}}}}
"#,
    )?;
    assert!(sand(&preview("cheia.png")?) > 1000);
    Ok(())
}

#[test]
fn claude_limits_reach_the_hourglass() -> Result<(), Box<dyn std::error::Error>> {
    use std::{io::Write, process::Stdio};
    let dir = tempfile::tempdir()?;
    let turing = |args: &[&str]| {
        let mut command = Command::new(env!("CARGO_BIN_EXE_turing"));
        command
            .current_dir(dir.path())
            .env("HOME", dir.path())
            .env_remove("CLAUDE_CONFIG_DIR")
            .env_remove("CODEX_HOME")
            .env_remove("XDG_STATE_HOME")
            .args(args);
        command
    };
    assert!(turing(&["claude", "ativar"]).status()?.success());
    let settings: serde_json::Value =
        serde_json::from_slice(&fs::read(dir.path().join(".claude/settings.json"))?)?;
    // Runs the very command that Claude Code would run.
    let line = settings["statusLine"]["command"].as_str().unwrap();
    let mut bar = Command::new("sh")
        .args(["-c", line])
        .env("HOME", dir.path())
        .env_remove("XDG_STATE_HOME")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()?;
    bar.stdin.take().unwrap().write_all(
        br#"{"rate_limits":{"five_hour":{"used_percentage":50,"resets_at":99999999999}}}"#,
    )?;
    let output = bar.wait_with_output()?;
    assert_eq!(String::from_utf8_lossy(&output.stdout), "5 h 50%\n");
    let preview = turing(&["preview", "--theme", "ampulhetas", "a.png"]).status()?;
    assert!(preview.success());
    let image = image::open(dir.path().join("a.png"))?.to_rgb8();
    let sand = image::Rgb([0xff, 0x9a, 0x4d]);
    assert!(image.pixels().filter(|pixel| **pixel == sand).count() > 1000);
    assert!(turing(&["claude", "desativar"]).status()?.success());
    Ok(())
}

/// Without a chosen city nothing is asked, so this test does not use the internet.
#[test]
fn preview_of_the_weather_themes_works_without_a_city() -> Result<(), Box<dyn std::error::Error>> {
    let dir = tempfile::tempdir()?;
    for (name, file, size) in [
        ("estacao", "a.png", (480, 320)),
        ("estação", "b.png", (480, 320)),
        ("linha", "c.png", (480, 320)),
        ("boletim", "d.png", (320, 480)),
    ] {
        let result = Command::new(env!("CARGO_BIN_EXE_turing"))
            .current_dir(dir.path())
            .env("HOME", dir.path())
            .env_remove("XDG_CONFIG_HOME")
            .env_remove("XDG_STATE_HOME")
            .args(["preview", "--theme", name, file])
            .output()?;
        let stderr = String::from_utf8_lossy(&result.stderr);
        assert!(result.status.success(), "{stderr}");
        assert!(stderr.contains("Nenhuma cidade"), "{stderr}");
        let image =
            cairo::ImageSurface::create_from_png(&mut fs::File::open(dir.path().join(file))?)?;
        assert_eq!((image.width(), image.height()), size);
    }
    Ok(())
}

/// A script takes the place of Podman, so this test does not depend on the containers of the PC.
#[test]
fn preview_of_focas_reads_the_containers() -> Result<(), Box<dyn std::error::Error>> {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir()?;
    let bin = dir.path().join("bin");
    fs::create_dir(&bin)?;
    let script = bin.join("podman");
    fs::write(
        &script,
        r#"#!/bin/sh
case $1 in
ps) echo '[{"Id":"a","Names":["db"],"State":"exited","Status":"Exited (3)","ExitCode":3}]' ;;
inspect) echo "a false false" ;;
*) exit 1 ;;
esac
"#,
    )?;
    fs::set_permissions(&script, fs::Permissions::from_mode(0o755))?;
    let red = image::Rgb([0xef, 0x5a, 0x55]);
    for (path, file, crashed) in [
        (bin, "a.png", true),
        (dir.path().join("vazia"), "b.png", false),
    ] {
        let result = Command::new(env!("CARGO_BIN_EXE_turing"))
            .current_dir(dir.path())
            .env("PATH", path)
            .args(["preview", "--theme", "focas", file])
            .output()?;
        let stderr = String::from_utf8_lossy(&result.stderr);
        assert!(result.status.success(), "{stderr}");
        let image = image::open(dir.path().join(file))?.to_rgb8();
        assert_eq!(image.dimensions(), (320, 480));
        let found = image.pixels().filter(|pixel| **pixel == red).count();
        assert_eq!(found > 1000, crashed, "{file}: {found}");
    }
    Ok(())
}
