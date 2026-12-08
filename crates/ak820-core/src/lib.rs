//! Control del teclado AJAZZ AK820 Pro en Linux.
//!
//! - [`protocol`]: bytes exactos de cada comando (sin hardware).
//! - [`device`]: hidraw y las operaciones (hora, luces, suspensión, subir animaciones).
//! - [`media`]: imágenes, GIF y videos → cuadros de 128×128.

pub mod device;
pub mod media;
pub mod protocol;

pub use device::{detect, Error, Keyboard, Presence};
pub use protocol::{ColorMode, DateTime, Direction, Effect, Lighting, Sleep, LED_COUNT};

/// Hora local del sistema.
pub fn local_now() -> DateTime {
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    unsafe {
        let t = libc::time(std::ptr::null_mut());
        libc::localtime_r(&t, &mut tm);
    }
    DateTime {
        year: (tm.tm_year + 1900) as u16,
        month: (tm.tm_mon + 1) as u8,
        day: tm.tm_mday as u8,
        hour: tm.tm_hour as u8,
        minute: tm.tm_min as u8,
        second: tm.tm_sec as u8,
    }
}
