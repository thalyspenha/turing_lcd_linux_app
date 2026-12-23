use crate::{
    panel::{HEIGHT, WIDTH},
    partial::{FULL, Rect},
};
use nix::sys::termios::*;
use std::{
    fs::{File, TryLockError},
    io::{self, Write},
    path::Path,
};

fn configure(port: &File) -> io::Result<()> {
    let mut settings = tcgetattr(port)?;
    cfmakeraw(&mut settings);
    settings.control_flags.remove(ControlFlags::CSTOPB);
    settings
        .control_flags
        .insert(ControlFlags::CLOCAL | ControlFlags::CREAD | ControlFlags::CRTSCTS);
    cfsetspeed(&mut settings, BaudRate::B115200)?;
    tcsetattr(port, SetArg::TCSANOW, &settings)?;
    Ok(())
}

pub const DEFAULT_BRIGHTNESS: u8 = 20;

fn brightness_command(percent: u8) -> io::Result<[u8; 6]> {
    if percent > 100 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "O brilho deve estar entre 0 e 100%.",
        ));
    }
    // Rev. A uses an inverted scale and splits the value across two bytes.
    let level = (u16::from(100 - percent) * 255 / 100) as u8;
    Ok([level >> 2, (level & 3) << 6, 0, 0, 0, 110])
}

pub fn set_brightness(out: &mut impl Write, percent: u8) -> io::Result<()> {
    out.write_all(&brightness_command(percent)?)
}

fn initialize(out: &mut impl Write, percent: u8) -> io::Result<()> {
    let brightness = brightness_command(percent)?;
    out.write_all(&[0, 0, 0, 0, 0, 109])?;
    out.write_all(&brightness)?;
    let mut portrait = [0; 16];
    portrait[5..7].copy_from_slice(&[121, 100]);
    portrait[7..9].copy_from_slice(&(WIDTH as u16).to_be_bytes());
    portrait[9..11].copy_from_slice(&(HEIGHT as u16).to_be_bytes());
    out.write_all(&portrait)
}

fn busy_port(path: &Path) -> io::Error {
    io::Error::new(
        io::ErrorKind::ResourceBusy,
        format!(
            "Porta {} ocupada. Pressione Ctrl+C no terminal onde o turing run está ativo ou feche o programa que usa a tela. Depois, tente novamente.",
            path.display()
        ),
    )
}

fn open_port(path: &Path) -> io::Result<File> {
    let port = File::options()
        .read(true)
        .write(true)
        .open(path)
        .map_err(|e| {
            if e.kind() == io::ErrorKind::ResourceBusy {
                return busy_port(path);
            }
            io::Error::new(
                e.kind(),
                format!(
                    "Tela detectada, mas não foi possível abrir {}: {e}",
                    path.display()
                ),
            )
        })?;
    // Reserve the port before changing settings used by another monitor.
    port.try_lock().map_err(|e| match e {
        TryLockError::WouldBlock => busy_port(path),
        TryLockError::Error(err) => io::Error::new(
            err.kind(),
            format!("Falha ao reservar a porta {}: {err}", path.display()),
        ),
    })?;
    configure(&port)?;
    Ok(port)
}

pub fn open(percent: u8) -> io::Result<File> {
    open_at(&crate::usb::detect()?, percent)
}

pub fn open_at(path: &Path, percent: u8) -> io::Result<File> {
    let mut port = open_port(path)?;
    initialize(&mut port, percent)?;
    Ok(port)
}

/// Waits until everything written has left for the LCD.
pub fn drain(port: &File) -> io::Result<()> {
    Ok(tcdrain(port)?)
}

pub fn off() -> io::Result<()> {
    open_port(&crate::usb::detect()?)?.write_all(&[0, 0, 0, 0, 0, 108])
}

pub(crate) fn rgb565(rgb: u32) -> u16 {
    (((rgb >> 8) & 0xf800) | ((rgb >> 5) & 0x7e0) | ((rgb >> 3) & 31)) as u16
}

/// Four packed 10-bit coordinates, including both endpoints, then the bitmap command.
fn bitmap_header(rect: Rect) -> [u8; 6] {
    let (end_x, end_y) = (rect.x + rect.w - 1, rect.y + rect.h - 1);
    let packed = [rect.x, rect.y, end_x, end_y]
        .iter()
        .fold(0, |packed, value| packed << 10 | *value as u64);
    let [_, _, _, a, b, c, d, e] = packed.to_be_bytes();
    [a, b, c, d, e, 197]
}

/// Sends one rectangle of `pixels`, the whole screen in RGB565.
pub fn send_rect(out: &mut impl Write, pixels: &[u16], rect: Rect) -> io::Result<()> {
    let width = WIDTH as usize;
    // The LCD waits for every pixel the header announces, so check before writing anything.
    if rect.w == 0
        || rect.h == 0
        || rect.x + rect.w > width
        || rect.y + rect.h > HEIGHT as usize
        || pixels.len() != width * HEIGHT as usize
    {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("Retângulo fora da tela: {rect:?}."),
        ));
    }
    let mut bytes = Vec::with_capacity(rect.w * rect.h * 2);
    for row in pixels.chunks(width).skip(rect.y).take(rect.h) {
        for pixel in &row[rect.x..rect.x + rect.w] {
            bytes.extend(pixel.to_le_bytes());
        }
    }
    // The header needs its own USB packet. The LCD throws away pixels that arrive with it, which
    // shifts the picture and later makes it read pixels as commands until it is unplugged.
    out.write_all(&bitmap_header(rect))?;
    out.write_all(&bytes)
}

/// A landscape drawing turned to portrait, or `None` if it already is. The controller stays in
/// portrait mode even when switching live to landscape.
pub(crate) fn turned(
    frame: &cairo::ImageSurface,
) -> Result<Option<cairo::ImageSurface>, Box<dyn std::error::Error>> {
    match (frame.width(), frame.height()) {
        (WIDTH, HEIGHT) => Ok(None),
        (HEIGHT, WIDTH) => {
            let rotated = cairo::ImageSurface::create(cairo::Format::Rgb24, WIDTH, HEIGHT)?;
            let ctx = cairo::Context::new(&rotated)?;
            ctx.translate(f64::from(WIDTH), 0.);
            ctx.rotate(std::f64::consts::FRAC_PI_2);
            ctx.set_source_surface(frame, 0., 0.)?;
            ctx.paint()?;
            drop(ctx);
            Ok(Some(rotated))
        }
        _ => Err("Dimensões de quadro inválidas".into()),
    }
}

pub fn send(
    out: &mut impl Write,
    frame: &mut cairo::ImageSurface,
) -> Result<(), Box<dyn std::error::Error>> {
    let mut turned = turned(frame)?;
    let frame = turned.as_mut().unwrap_or(frame);
    let pixels = frame.data()?;
    out.write_all(&bitmap_header(FULL))?;
    let mut chunk = Vec::with_capacity(WIDTH as usize * 8);
    for rows in pixels.chunks(WIDTH as usize * 16) {
        chunk.clear();
        for pixel in rows.as_chunks::<4>().0 {
            chunk.extend_from_slice(&rgb565(u32::from_ne_bytes(*pixel)).to_le_bytes());
        }
        out.write_all(&chunk)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn brightness_packets() {
        for (percent, expected) in [
            (0, [63, 192, 0, 0, 0, 110]),
            (20, [51, 0, 0, 0, 0, 110]),
            (50, [31, 192, 0, 0, 0, 110]),
            (100, [0, 0, 0, 0, 0, 110]),
        ] {
            assert_eq!(brightness_command(percent).unwrap(), expected, "{percent}%");
        }
    }

    #[test]
    fn custom_brightness_at_startup() {
        let mut output = Vec::new();
        initialize(&mut output, 15).unwrap();
        assert_eq!(&output[6..12], &[54, 0, 0, 0, 0, 110]);
    }

    #[test]
    fn two_frames_share_one_brightness_command() -> Result<(), Box<dyn std::error::Error>> {
        let mut output = Vec::new();
        let mut frame = cairo::ImageSurface::create(cairo::Format::Rgb24, WIDTH, HEIGHT)?;
        initialize(&mut output, 15)?;
        send(&mut output, &mut frame)?;
        send(&mut output, &mut frame)?;

        let frame_bytes = 6 + (WIDTH * HEIGHT * 2) as usize;
        assert_eq!(output.len(), 28 + 2 * frame_bytes);
        let brightness = [54, 0, 0, 0, 0, 110];
        assert_eq!(output.windows(6).filter(|w| *w == brightness).count(), 1);
        Ok(())
    }

    #[test]
    fn invalid_brightness_writes_nothing() {
        for percent in [101, u8::MAX] {
            let mut output = Vec::new();
            let error = initialize(&mut output, percent).unwrap_err();
            assert_eq!(error.kind(), io::ErrorKind::InvalidInput);
            assert!(output.is_empty());
        }
    }

    #[test]
    fn busy_port_preserves_first_connection() -> Result<(), Box<dyn std::error::Error>> {
        use std::{io::Read, os::fd::AsRawFd};
        let pair = nix::pty::openpty(None, None)?;
        let path = std::fs::read_link(format!("/proc/self/fd/{}", pair.slave.as_raw_fd()))?;
        let mut master = File::from(pair.master);
        let mut first = open_port(&path)?;
        let error = open_port(&path).unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::ResourceBusy);
        let message = error.to_string();
        assert!(message.contains(&path.display().to_string()));
        assert!(message.contains("ocupada") && message.contains("Ctrl+C"));

        first.write_all(&brightness_command(20)?)?;
        let mut received = [0; 6];
        master.read_exact(&mut received)?;
        assert_eq!(received, [51, 0, 0, 0, 0, 110]);
        drop(first);
        open_port(&path)?;
        Ok(())
    }

    #[test]
    fn missing_port_is_not_busy() {
        let dir = tempfile::tempdir().unwrap();
        let error = open_port(&dir.path().join("ttyACM0")).unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::NotFound);
    }

    #[test]
    fn serial_init() -> Result<(), Box<dyn std::error::Error>> {
        use std::io::Read;
        let pair = nix::pty::openpty(None, None)?;
        let mut port = File::from(pair.slave);
        configure(&port)?;
        initialize(&mut port, DEFAULT_BRIGHTNESS)?;
        let mut data = [0; 28];
        File::from(pair.master).read_exact(&mut data)?;
        assert_eq!(
            data,
            [
                0, 0, 0, 0, 0, 109, 51, 0, 0, 0, 0, 110, 0, 0, 0, 0, 0, 121, 100, 1, 64, 1, 224, 0,
                0, 0, 0, 0
            ]
        );
        Ok(())
    }
    #[test]
    fn bitmap() -> Result<(), Box<dyn std::error::Error>> {
        let mut surface = cairo::ImageSurface::create(cairo::Format::Rgb24, 320, 480)?;
        for (dst, c) in
            surface
                .data()?
                .as_chunks_mut::<4>()
                .0
                .iter_mut()
                .zip([0xff0000u32, 0xff00, 0xff])
        {
            dst.copy_from_slice(&c.to_ne_bytes());
        }
        let pair = nix::pty::openpty(None, None)?;
        let mut port = File::from(pair.slave);
        configure(&port)?;
        let reader = std::thread::spawn(move || {
            use std::io::Read;
            let mut data = vec![0; 307206];
            File::from(pair.master).read_exact(&mut data).unwrap();
            data
        });
        send(&mut port, &mut surface)?;
        let data = reader.join().unwrap();
        assert_eq!(data.len(), 307206);
        assert_eq!(
            &data[..12],
            &[0, 0, 4, 253, 223, 197, 0, 248, 224, 7, 31, 0]
        );
        Ok(())
    }
}
