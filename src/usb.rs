use std::{
    fs, io,
    path::{Path, PathBuf},
};

#[derive(Debug, PartialEq, Eq)]
pub enum Status {
    Absent,
    MissingPort(PathBuf),
    Present(PathBuf),
}

pub fn status() -> io::Result<Status> {
    inspect(Path::new("/sys/class/tty"), Path::new("/dev"))
}

pub fn detect() -> io::Result<PathBuf> {
    match status()? {
        Status::Absent => Err(io::Error::new(
            io::ErrorKind::NotFound,
            "Tela Turing Rev. A não encontrada no USB",
        )),
        Status::MissingPort(path) | Status::Present(path) => Ok(path),
    }
}

fn inspect(tty_dir: &Path, dev_dir: &Path) -> io::Result<Status> {
    let mut found = None;
    for entry in fs::read_dir(tty_dir)? {
        let tty = entry?;
        let usb = tty.path().join("device/..");
        let matches = |key: &str, expected: &str| {
            fs::read_to_string(usb.join(key)).is_ok_and(|value| value.trim() == expected)
        };
        if matches("serial", "USB35INCHIPSV2")
            || (matches("idVendor", "1a86") && matches("idProduct", "5722"))
        {
            if found.is_some() {
                return Err(io::Error::other("Mais de uma tela Turing conectada"));
            }
            found = Some(dev_dir.join(tty.file_name()));
        }
    }
    // Presence is a metadata check. Opening the device would affect other monitors.
    match found {
        None => Ok(Status::Absent),
        Some(path) if path.try_exists()? => Ok(Status::Present(path)),
        Some(path) => Ok(Status::MissingPort(path)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn follows_attachment_and_removal_without_reserving_port() -> io::Result<()> {
        let dir = tempfile::tempdir()?;
        let tty = dir.path().join("tty");
        let dev = dir.path().join("dev");
        fs::create_dir(&tty)?;
        fs::create_dir(&dev)?;
        let device = tty.join("ttyACM7");
        fs::create_dir_all(device.join("device"))?;
        fs::write(device.join("serial"), "unrelated")?;
        assert_eq!(inspect(&tty, &dev)?, Status::Absent);

        fs::write(device.join("serial"), "USB35INCHIPSV2\n")?;
        let path = dev.join("ttyACM7");
        assert_eq!(inspect(&tty, &dev)?, Status::MissingPort(path.clone()));
        let owner = fs::File::create(&path)?;
        owner.try_lock()?;
        assert_eq!(inspect(&tty, &dev)?, Status::Present(path.clone()));
        assert!(matches!(
            fs::File::open(&path)?.try_lock(),
            Err(fs::TryLockError::WouldBlock)
        ));
        fs::remove_file(&path)?;
        assert_eq!(inspect(&tty, &dev)?, Status::MissingPort(path));
        fs::remove_dir_all(device)?;
        assert_eq!(inspect(&tty, &dev)?, Status::Absent);
        Ok(())
    }

    #[test]
    fn detects_usb_ids_and_reports_ambiguous_devices() -> io::Result<()> {
        let dir = tempfile::tempdir()?;
        let tty = dir.path();
        for name in ["ttyACM0", "ttyACM1"] {
            let device = tty.join(name);
            fs::create_dir_all(device.join("device"))?;
            fs::write(device.join("idVendor"), "1a86")?;
            fs::write(device.join("idProduct"), "5722")?;
            if name == "ttyACM0" {
                assert_eq!(inspect(tty, tty)?, Status::Present(device));
            }
        }
        assert!(
            inspect(tty, tty)
                .unwrap_err()
                .to_string()
                .contains("Mais de uma")
        );
        Ok(())
    }
}
