//! Acceso al teclado por hidraw y las operaciones de alto nivel.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::os::fd::AsRawFd;
use std::path::{Path, PathBuf};
use std::thread::sleep;
use std::time::Duration;

use crate::protocol::{self, *};

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("No encuentro el AK820 Pro conectado por cable USB")]
    NotFound,
    #[error("El teclado está conectado solo por el receptor 2.4G; conéctalo por cable USB")]
    DongleOnly,
    #[error("Sin permiso para abrir {0}: instala la regla de udev (70-ajazz-ak820.rules)")]
    Permission(PathBuf),
    #[error("Error de comunicación con el teclado: {0}")]
    Io(#[from] io::Error),
    #[error("Subida cancelada")]
    Cancelled,
}

pub type Result<T> = std::result::Result<T, Error>;

/// Canal hacia el teclado. Existe para poder probar la lógica sin hardware.
pub trait Transport {
    /// Envía un feature report por la interfaz de control (bytes tal como viajan).
    fn set_feature(&mut self, wire: &[u8]) -> io::Result<()>;
    /// Lee el feature report de respuesta (eco del comando).
    fn get_feature(&mut self) -> io::Result<Vec<u8>>;
    /// Escribe un bloque de 4096 B por la interfaz de datos.
    fn write_chunk(&mut self, chunk: &[u8]) -> io::Result<()>;
    /// Espera el ACK de un bloque; `None` si no llegó a tiempo.
    fn read_ack(&mut self, timeout_ms: i32) -> io::Result<Option<Vec<u8>>>;
}

/// Dónde está el teclado según el sistema.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Presence {
    Wired { control: PathBuf, data: PathBuf },
    DongleOnly,
    Absent,
}

fn usage_page(descriptor: &[u8]) -> Option<u16> {
    let mut i = 0;
    while i < descriptor.len() {
        let b = descriptor[i];
        let size = match b & 0x03 { 3 => 4, s => s as usize };
        if b & 0xFC == 0x04 {
            return match size {
                1 => descriptor.get(i + 1).map(|v| *v as u16),
                2 => Some(u16::from_le_bytes([*descriptor.get(i + 1)?, *descriptor.get(i + 2)?])),
                _ => None,
            };
        }
        i += 1 + size;
    }
    None
}

fn hid_id(uevent: &str) -> Option<(u16, u16)> {
    let line = uevent.lines().find(|l| l.starts_with("HID_ID="))?;
    let mut parts = line[7..].split(':');
    parts.next()?;
    let vid = u32::from_str_radix(parts.next()?, 16).ok()? as u16;
    let pid = u32::from_str_radix(parts.next()?, 16).ok()? as u16;
    Some((vid, pid))
}

/// Busca el teclado en /sys/class/hidraw.
pub fn detect() -> Presence {
    detect_in(Path::new("/sys/class/hidraw"), Path::new("/dev"))
}

pub fn detect_in(sys: &Path, dev: &Path) -> Presence {
    let (mut control, mut data, mut dongle) = (None, None, false);
    let Ok(entries) = fs::read_dir(sys) else { return Presence::Absent };
    for e in entries.flatten() {
        let d = e.path().join("device");
        let Ok(uevent) = fs::read_to_string(d.join("uevent")) else { continue };
        let Some((vid, pid)) = hid_id(&uevent) else { continue };
        if vid != VENDOR_ID {
            continue;
        }
        if pid == PRODUCT_ID_DONGLE {
            dongle = true;
            continue;
        }
        if pid != PRODUCT_ID_WIRED {
            continue;
        }
        let page = fs::read(d.join("report_descriptor")).ok().and_then(|r| usage_page(&r));
        let node = dev.join(e.file_name());
        match page {
            Some(USAGE_PAGE_CONTROL) => control = Some(node),
            Some(USAGE_PAGE_DATA) => data = Some(node),
            _ => {}
        }
    }
    match (control, data) {
        (Some(control), Some(data)) => Presence::Wired { control, data },
        _ if dongle => Presence::DongleOnly,
        _ => Presence::Absent,
    }
}

const fn ioc(nr: u64, len: usize) -> u64 {
    // _IOC(_IOC_WRITE | _IOC_READ, 'H', nr, len)
    (3u64 << 30) | ((len as u64) << 16) | ((b'H' as u64) << 8) | nr
}

/// Transporte real sobre /dev/hidrawN.
pub struct Hidraw {
    control: File,
    data: File,
}

impl Hidraw {
    pub fn open() -> Result<Self> {
        match detect() {
            Presence::Wired { control, data } => Self::open_paths(&control, &data),
            Presence::DongleOnly => Err(Error::DongleOnly),
            Presence::Absent => Err(Error::NotFound),
        }
    }

    pub fn open_paths(control: &Path, data: &Path) -> Result<Self> {
        let open = |p: &Path| {
            OpenOptions::new().read(true).write(true).open(p).map_err(|e| match e.kind() {
                io::ErrorKind::PermissionDenied => Error::Permission(p.to_path_buf()),
                _ => Error::Io(e),
            })
        };
        Ok(Hidraw { control: open(control)?, data: open(data)? })
    }
}

impl Transport for Hidraw {
    fn set_feature(&mut self, wire: &[u8]) -> io::Result<()> {
        // Byte 0 = report ID 0: el kernel no lo envía, el teclado recibe `wire` tal cual.
        let mut buf = vec![0u8; wire.len() + 1];
        buf[1..].copy_from_slice(wire);
        let r = unsafe { libc::ioctl(self.control.as_raw_fd(), ioc(0x06, buf.len()) as _, buf.as_ptr()) };
        if r < 0 { Err(io::Error::last_os_error()) } else { Ok(()) }
    }

    fn get_feature(&mut self) -> io::Result<Vec<u8>> {
        let mut buf = vec![0u8; PACKET_LEN + 1];
        let r = unsafe { libc::ioctl(self.control.as_raw_fd(), ioc(0x07, buf.len()) as _, buf.as_mut_ptr()) };
        if r < 0 { Err(io::Error::last_os_error()) } else { Ok(buf[1..].to_vec()) }
    }

    fn write_chunk(&mut self, chunk: &[u8]) -> io::Result<()> {
        // hidraw quita un 0x00 inicial (lo toma como report ID): se antepone uno propio.
        let mut buf = Vec::with_capacity(chunk.len() + 1);
        buf.push(0);
        buf.extend_from_slice(chunk);
        self.data.write_all(&buf)
    }

    fn read_ack(&mut self, timeout_ms: i32) -> io::Result<Option<Vec<u8>>> {
        let mut pfd = libc::pollfd { fd: self.data.as_raw_fd(), events: libc::POLLIN, revents: 0 };
        let r = unsafe { libc::poll(&mut pfd, 1, timeout_ms) };
        if r < 0 {
            return Err(io::Error::last_os_error());
        }
        if r == 0 {
            return Ok(None);
        }
        let mut buf = [0u8; PACKET_LEN];
        let n = self.data.read(&mut buf)?;
        Ok(Some(buf[..n].to_vec()))
    }
}

/// Pausa entre comandos (el programa oficial usa 35 ms).
const CMD_DELAY: Duration = Duration::from_millis(40);

/// El teclado, con las operaciones que ofrece.
pub struct Keyboard<T: Transport = Hidraw> {
    t: T,
    delay: Duration,
}

impl Keyboard<Hidraw> {
    pub fn open() -> Result<Self> {
        Ok(Keyboard { t: Hidraw::open()?, delay: CMD_DELAY })
    }
}

impl<T: Transport> Keyboard<T> {
    pub fn with_transport(t: T) -> Self {
        Keyboard { t, delay: Duration::ZERO }
    }

    pub fn into_transport(self) -> T {
        self.t
    }

    fn send(&mut self, wire: &[u8]) -> Result<()> {
        self.t.set_feature(wire)?;
        sleep(self.delay);
        Ok(())
    }

    /// Envía y lee el eco. El eco no siempre existe: si falla no es un error.
    fn send_ack(&mut self, wire: &[u8]) -> Result<()> {
        self.send(wire)?;
        let _ = self.t.get_feature();
        sleep(self.delay);
        Ok(())
    }

    /// Pone en hora el reloj de la pantalla.
    pub fn sync_time(&mut self, now: DateTime) -> Result<()> {
        self.send(&control(CMD_START, 0, 1))?;
        self.send_ack(&control(CMD_TIME, 0, 1))?;
        self.send(&time_data(now))?;
        self.send_ack(&control(CMD_SAVE, 0, 0))
    }

    /// Cambia el efecto de luces.
    pub fn set_lighting(&mut self, l: &Lighting) -> Result<()> {
        self.send_ack(&control(CMD_START, 0, 1))?;
        self.send_ack(&control(CMD_MODE, 0, 1))?;
        self.send_ack(&lighting_data(l))?;
        self.send_ack(&control(CMD_COMMIT, 0, 0))?;
        self.send_ack(&control(CMD_FINISH, 0, 1))
    }

    /// Guarda un color por tecla (índices de LED del firmware) y activa el modo por tecla.
    pub fn set_custom(&mut self, colors: &[[u8; 3]; LED_COUNT], brightness: u8) -> Result<()> {
        self.send_ack(&control(CMD_START, 0, 0))?;
        self.send_ack(&control(CMD_RGB_BANK, 0, 9))?;
        for p in rgb_bank(colors) {
            self.send_ack(&p)?;
        }
        self.send_ack(&control(CMD_COMMIT, 0, 0))?;
        self.send_ack(&control(CMD_FINISH, 0, 0))?;
        let l = Lighting { effect: Effect::Custom, brightness, ..Lighting::default() };
        self.set_lighting(&l)
    }

    /// Cambia el tiempo de suspensión de las luces.
    pub fn set_sleep(&mut self, s: Sleep) -> Result<()> {
        self.send_ack(&control(CMD_START, 0, 1))?;
        self.send_ack(&control(CMD_SLEEP, 1, 1))?;
        self.send_ack(&protocol::sleep_data(s))
    }

    /// Sube una animación ya convertida (ver [`crate::media`]).
    ///
    /// `progress(hechos, total)` devuelve `false` para cancelar entre bloques.
    /// Devuelve cuántos bloques no recibieron ACK.
    pub fn upload(
        &mut self,
        frames_rgb565: &[Vec<u8>],
        delays_ms: &[u16],
        mut progress: impl FnMut(usize, usize) -> bool,
    ) -> Result<usize> {
        let payload = animation_payload(frames_rgb565, delays_ms);
        let chunks = payload.len() / CHUNK_LEN;
        self.send_ack(&control(CMD_START, 0, 0))?;
        self.send_ack(&image_config(chunks))?;
        let mut missing = 0;
        for (i, chunk) in payload.chunks(CHUNK_LEN).enumerate() {
            self.t.write_chunk(chunk)?;
            if self.t.read_ack(300)?.is_none() {
                missing += 1;
            }
            if !progress(i + 1, chunks) {
                // Se guarda igual lo que llegó para no dejar el reproductor a medias.
                self.send_ack(&control(CMD_SAVE, 0, 0))?;
                return Err(Error::Cancelled);
            }
        }
        self.send_ack(&control(CMD_SAVE, 0, 0))?;
        Ok(missing)
    }
}

/// Tiempo aproximado de subida, medido en el teclado real (~122 ms por bloque).
pub fn estimated_upload_secs(frames: usize) -> f32 {
    let bytes = HEADER_LEN + frames.min(MAX_FRAMES) * FRAME_BYTES;
    bytes.div_ceil(CHUNK_LEN) as f32 * 0.122
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Mock {
        features: Vec<Vec<u8>>,
        chunks: Vec<usize>,
    }

    impl Transport for Mock {
        fn set_feature(&mut self, wire: &[u8]) -> io::Result<()> {
            self.features.push(wire.to_vec());
            Ok(())
        }
        fn get_feature(&mut self) -> io::Result<Vec<u8>> {
            Ok(vec![0; 64])
        }
        fn write_chunk(&mut self, chunk: &[u8]) -> io::Result<()> {
            self.chunks.push(chunk.len());
            Ok(())
        }
        fn read_ack(&mut self, _: i32) -> io::Result<Option<Vec<u8>>> {
            Ok(Some(vec![0x01, 0x5A, 0x02, 0x00]))
        }
    }

    #[test]
    fn upload_sequence_matches_verified_flow() {
        let mut kb = Keyboard::with_transport(Mock::default());
        let frames = vec![vec![0u8; FRAME_BYTES]; 2];
        let mut seen = 0;
        let missing = kb.upload(&frames, &[83, 83], |d, _| { seen = d; true }).unwrap();
        let m = kb.into_transport();
        assert_eq!(missing, 0);
        assert_eq!(m.chunks.len(), 17);
        assert!(m.chunks.iter().all(|n| *n == CHUNK_LEN));
        assert_eq!(seen, 17);
        let cmds: Vec<u8> = m.features.iter().map(|f| f[1]).collect();
        assert_eq!(cmds, vec![CMD_START, CMD_IMAGE, CMD_SAVE]);
        assert_eq!(m.features[1][2], 0x03);
    }

    #[test]
    fn upload_can_be_cancelled() {
        let mut kb = Keyboard::with_transport(Mock::default());
        let frames = vec![vec![0u8; FRAME_BYTES]; 1];
        let r = kb.upload(&frames, &[0], |d, _| d < 3);
        assert!(matches!(r, Err(Error::Cancelled)));
        assert_eq!(kb.into_transport().chunks.len(), 3);
    }

    #[test]
    fn time_sequence() {
        let mut kb = Keyboard::with_transport(Mock::default());
        kb.sync_time(DateTime { year: 2026, month: 1, day: 2, hour: 3, minute: 4, second: 5 }).unwrap();
        let f = kb.into_transport().features;
        assert_eq!(f.len(), 4);
        assert_eq!((f[0][1], f[1][1], f[2][2], f[3][1]), (CMD_START, CMD_TIME, 0x5A, CMD_SAVE));
    }

    #[test]
    fn usage_page_parsing() {
        assert_eq!(usage_page(&[0x06, 0x13, 0xFF, 0x09, 0x01]), Some(0xFF13));
        assert_eq!(usage_page(&[0x05, 0x01, 0x09, 0x06]), Some(0x0001));
    }

    #[test]
    fn detect_with_fake_sysfs() {
        let root = std::env::temp_dir().join(format!("ak820-test-{}", std::process::id()));
        let mk = |name: &str, id: &str, desc: &[u8]| {
            let d = root.join("sys").join(name).join("device");
            fs::create_dir_all(&d).unwrap();
            fs::write(d.join("uevent"), format!("HID_ID=0003:{id}\n")).unwrap();
            fs::write(d.join("report_descriptor"), desc).unwrap();
        };
        mk("hidraw1", "00000C45:0000800A", &[0x05, 0x01]);
        mk("hidraw3", "00000C45:0000800A", &[0x06, 0x68, 0xFF]);
        mk("hidraw4", "00000C45:0000800A", &[0x06, 0x13, 0xFF]);
        let p = detect_in(&root.join("sys"), Path::new("/dev"));
        assert_eq!(p, Presence::Wired { control: "/dev/hidraw4".into(), data: "/dev/hidraw3".into() });
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn estimate_matches_measurement() {
        let s = estimated_upload_secs(48);
        assert!((s - 47.0).abs() < 1.0, "{s}");
    }
}
