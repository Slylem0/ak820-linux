//! Galería: copias de los archivos importados en ~/.local/share/ak820-linux/galeria.

use std::fs;
use std::path::{Path, PathBuf};

use ak820_core::media::{self, Adjust};
use image::imageops::FilterType;
use image::RgbImage;

/// ~/.local/share/ak820-linux
pub fn data_dir() -> PathBuf {
    let base = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".local/share"));
    base.join("ak820-linux")
}

pub fn dir() -> PathBuf {
    data_dir().join("galeria")
}

const EXTS: &[&str] = &["png", "jpg", "jpeg", "gif", "webp", "bmp", "mp4", "mkv", "webm", "mov", "avi", "m4v"];

pub fn is_supported(p: &Path) -> bool {
    p.extension()
        .and_then(|e| e.to_str())
        .map(|e| EXTS.contains(&e.to_ascii_lowercase().as_str()))
        .unwrap_or(false)
}

/// Archivos de la galería, el más nuevo primero.
pub fn list() -> Vec<PathBuf> {
    let Ok(rd) = fs::read_dir(dir()) else { return Vec::new() };
    let mut v: Vec<(std::time::SystemTime, PathBuf)> = rd
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_file() && is_supported(p))
        .map(|p| (fs::metadata(&p).and_then(|m| m.modified()).unwrap_or(std::time::UNIX_EPOCH), p))
        .collect();
    v.sort_by(|a, b| b.0.cmp(&a.0));
    v.into_iter().map(|(_, p)| p).collect()
}

/// Copia un archivo a la galería (si no estaba ya) y devuelve la ruta de la copia.
pub fn import(src: &Path) -> std::io::Result<PathBuf> {
    let d = dir();
    if src.starts_with(&d) {
        return Ok(src.to_path_buf());
    }
    fs::create_dir_all(&d)?;
    let name = src.file_name().unwrap_or_default().to_string_lossy().to_string();
    let mut dst = d.join(&name);
    let mut n = 1;
    while dst.exists() {
        if fs::metadata(&dst)?.len() == fs::metadata(src)?.len() {
            return Ok(dst);
        }
        dst = d.join(format!("{n}-{name}"));
        n += 1;
    }
    fs::copy(src, &dst)?;
    Ok(dst)
}

/// Miniatura cuadrada del primer cuadro.
pub fn thumbnail(p: &Path) -> Option<RgbImage> {
    let src = media::load(p, 0.2, 5).ok()?;
    Some(media::render_frame(&src.frames[0], &Adjust::default(), FilterType::Triangle))
}
