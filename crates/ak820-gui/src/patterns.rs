//! Plantillas para el modo «Por tecla» y su guardado en disco.

use std::path::PathBuf;

use ak820_core::LED_COUNT;

use crate::keyboard_view::{hsv, keys, KeyInfo};

pub type Bank = [[u8; 3]; LED_COUNT];

fn file() -> PathBuf {
    crate::gallery::data_dir().join("por-tecla.rgb")
}

pub fn load() -> Option<Bank> {
    let bytes = std::fs::read(file()).ok()?;
    if bytes.len() != LED_COUNT * 3 {
        return None;
    }
    let mut b = [[0u8; 3]; LED_COUNT];
    for (i, c) in bytes.chunks(3).enumerate() {
        b[i] = [c[0], c[1], c[2]];
    }
    Some(b)
}

pub fn save(b: &Bank) {
    let _ = std::fs::create_dir_all(crate::gallery::data_dir());
    let _ = std::fs::write(file(), b.concat());
}

pub fn default_custom() -> Bank {
    apply(Pattern::Sunset, [255, 143, 87])
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Pattern {
    Rainbow,
    Sunset,
    Ocean,
    Fire,
    Aurora,
    Sakura,
    Gamer,
    Coder,
    Solid,
    Clear,
}

impl Pattern {
    pub const ALL: [Pattern; 10] = [
        Pattern::Rainbow,
        Pattern::Sunset,
        Pattern::Ocean,
        Pattern::Fire,
        Pattern::Aurora,
        Pattern::Sakura,
        Pattern::Gamer,
        Pattern::Coder,
        Pattern::Solid,
        Pattern::Clear,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Pattern::Rainbow => "Arcoíris",
            Pattern::Sunset => "Atardecer",
            Pattern::Ocean => "Océano",
            Pattern::Fire => "Fuego",
            Pattern::Aurora => "Aurora",
            Pattern::Sakura => "Sakura",
            Pattern::Gamer => "Gamer (WASD)",
            Pattern::Coder => "Programador",
            Pattern::Solid => "Todo del pincel",
            Pattern::Clear => "Borrar",
        }
    }
}

fn lerp(a: [f64; 3], b: [f64; 3], t: f64) -> [f64; 3] {
    let t = t.clamp(0.0, 1.0);
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]
}

/// Degradado por varios colores (`t` en 0..=1).
fn ramp(stops: &[[f64; 3]], t: f64) -> [f64; 3] {
    let t = t.clamp(0.0, 1.0) * (stops.len() - 1) as f64;
    let i = (t.floor() as usize).min(stops.len() - 2);
    lerp(stops[i], stops[i + 1], t - i as f64)
}

fn to8(c: [f64; 3]) -> [u8; 3] {
    [(c[0] * 255.0).round() as u8, (c[1] * 255.0).round() as u8, (c[2] * 255.0).round() as u8]
}

const MODS: [&str; 12] = ["Esc", "Tab", "Caps Lock", "Shift", "Ctrl", "Win", "Alt", "Fn", "Enter", "Backspace", "Delete", ""];

fn color_for(p: Pattern, k: &KeyInfo, brush: [u8; 3]) -> [u8; 3] {
    let (x, y) = (k.cx, k.cy);
    let b = [brush[0] as f64 / 255.0, brush[1] as f64 / 255.0, brush[2] as f64 / 255.0];
    let c = match p {
        Pattern::Rainbow => hsv(x * 330.0, 1.0, 1.0),
        Pattern::Sunset => ramp(&[[1.0, 0.75, 0.1], [1.0, 0.35, 0.2], [0.85, 0.1, 0.45], [0.35, 0.1, 0.75]], x * 0.8 + y * 0.2),
        Pattern::Ocean => ramp(&[[0.4, 1.0, 0.95], [0.0, 0.6, 1.0], [0.05, 0.15, 0.8]], y * 0.7 + x * 0.3),
        Pattern::Fire => ramp(&[[1.0, 0.9, 0.2], [1.0, 0.45, 0.0], [0.9, 0.05, 0.0]], 1.0 - y),
        Pattern::Aurora => ramp(&[[0.1, 1.0, 0.5], [0.0, 0.8, 0.8], [0.45, 0.25, 1.0], [0.9, 0.2, 0.9]], x * 0.75 + (1.0 - y) * 0.25),
        Pattern::Sakura => ramp(&[[1.0, 0.85, 0.9], [1.0, 0.45, 0.7], [0.75, 0.2, 0.55]], (x + y) / 2.0),
        Pattern::Gamer => {
            if ["W", "A", "S", "D", "↑", "←", "↓", "→"].contains(&k.label) {
                [1.0, 0.1, 0.15]
            } else if ["Q", "E", "R", "F", "Shift", "Ctrl", "Esc", "Tab", "1", "2", "3", "4"].contains(&k.label) {
                [1.0, 0.55, 0.0]
            } else {
                [0.15, 0.05, 0.4]
            }
        }
        Pattern::Coder => {
            if k.cy < 1.0 / 6.0 {
                [0.6, 0.3, 1.0]
            } else if MODS.contains(&k.label) {
                [0.0, 0.85, 0.9]
            } else {
                [0.75, 0.8, 0.85]
            }
        }
        Pattern::Solid => b,
        Pattern::Clear => [0.0, 0.0, 0.0],
    };
    to8(c)
}

pub fn apply(p: Pattern, brush: [u8; 3]) -> Bank {
    let mut bank = [[0u8; 3]; LED_COUNT];
    for k in keys() {
        bank[k.led as usize] = color_for(p, &k, brush);
    }
    bank
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gamer_marks_wasd() {
        let b = apply(Pattern::Gamer, [0, 0, 0]);
        let w = keys().into_iter().find(|k| k.label == "W").unwrap();
        assert_eq!(b[w.led as usize], [255, 26, 38]);
    }
}
