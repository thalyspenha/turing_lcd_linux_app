use std::{fs, process::Command};

#[test]
fn gui_launch_is_explicit_and_replaces_cli_process() -> std::io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir()?;
    let cli = dir.path().join("turing");
    let gui = dir.path().join("turing-gui");
    fs::copy(env!("CARGO_BIN_EXE_turing"), &cli)?;
    let mut cmd = Command::new(&cli);
    cmd.env_remove("DISPLAY").env_remove("WAYLAND_DISPLAY");
    let help = cmd.arg("--help").output()?;
    assert!(help.status.success());
    assert!(String::from_utf8_lossy(&help.stdout).contains("turing gui"));

    let mut launch = Command::new(&cli);
    launch.arg("gui");
    let missing = launch.output()?;
    assert_eq!(missing.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&missing.stderr).contains("./bin/build"));

    fs::write(&gui, "#!/bin/sh\necho $$\n")?;
    fs::set_permissions(&gui, fs::Permissions::from_mode(0o700))?;
    let child = launch.stdout(std::process::Stdio::piped()).spawn()?;
    let pid = child.id();
    let result = child.wait_with_output()?;
    assert!(result.status.success());
    assert_eq!(
        String::from_utf8_lossy(&result.stdout).trim(),
        pid.to_string()
    );
    Ok(())
}
