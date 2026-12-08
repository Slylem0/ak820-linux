//! Carga de imágenes, GIF y videos, y conversión a cuadros de la pantalla.

use std::io::{BufReader, Read};
use std::path::Path;
use std::process::{Command, Stdio};

use image::codecs::gif::GifDecoder;
use image::imageops::{self, FilterType};
use image::{AnimationDecoder, ImageReader, Rgba, RgbaImage, RgbImage};

use crate::protocol::{rgb565, MAX_FRAMES, SCREEN_H, SCREEN_W};

#[derive(Debug, thiserror::Error)]
pub enum MediaError {
    #[error("No pude abrir el archivo: {0}")]
    Io(#[from] std::io::Error),
    #[error("Formato de imagen no soportado o archivo dañado: {0}")]
    Image(#[from] image::ImageError),
    #[error("Para usar videos instala ffmpeg")]
    NoFfmpeg,
    #[error("ffmpeg no pudo leer el video")]
    Ffmpeg,
    #[error("El archivo no tiene cuadros")]
    Empty,
}

/// Lado del cuadrado en el que se guardan los cuadros de videos (luego se recorta).
const VIDEO_SIDE: u32 = 384;

/// Fuente ya decodificada: cuadros a su tamaño original y su duración.
#[derive(Clone)]
pub struct Source {
    pub frames: Vec<RgbaImage>,
    pub delays_ms: Vec<u16>,
}

impl Source {
    pub fn width(&self) -> u32 {
        self.frames[0].width()
    }
    pub fn height(&self) -> u32 {
        self.frames[0].height()
    }
    pub fn is_animated(&self) -> bool {
        self.frames.len() > 1
    }
    pub fn duration_ms(&self) -> u32 {
        self.delays_ms.iter().map(|d| *d as u32).sum()
    }
}

/// Ajustes que el usuario controla en la pestaña Pantalla.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Adjust {
    /// 1.0 = el cuadrado más grande posible; 3.0 = acercar ×3.
    pub zoom: f32,
    /// -1.0..=1.0 desde el centro.
    pub offset_x: f32,
    pub offset_y: f32,
    /// -1.0..=1.0 (0 = igual).
    pub brightness: f32,
    /// 0.0..=3.0 (1 = igual).
    pub contrast: f32,
    pub saturation: f32,
    /// Multiplica la duración de cada cuadro (2.0 = el doble de lento).
    pub speed_factor: f32,
}

impl Default for Adjust {
    fn default() -> Self {
        Adjust { zoom: 1.0, offset_x: 0.0, offset_y: 0.0, brightness: 0.0, contrast: 1.0, saturation: 1.0, speed_factor: 1.0 }
    }
}

fn is_video(path: &Path) -> bool {
    matches!(
        path.extension().and_then(|e| e.to_str()).map(|e| e.to_ascii_lowercase()).as_deref(),
        Some("mp4" | "mkv" | "webm" | "mov" | "avi" | "m4v")
    )
}

/// Abre una imagen, GIF animado o video. Los videos se leen con ffmpeg
/// (`max_video_secs` segundos a `video_fps` cuadros por segundo).
pub fn load(path: &Path, max_video_secs: f32, video_fps: u32) -> Result<Source, MediaError> {
    let src = if is_video(path) {
        load_video(path, max_video_secs, video_fps)?
    } else {
        let reader = ImageReader::open(path)?.with_guessed_format()?;
        if reader.format() == Some(image::ImageFormat::Gif) {
            load_gif(path)?
        } else {
            let img = reader.decode()?.to_rgba8();
            Source { frames: vec![img], delays_ms: vec![0] }
        }
    };
    if src.frames.is_empty() {
        return Err(MediaError::Empty);
    }
    Ok(limit_frames(src, MAX_FRAMES))
}

fn load_gif(path: &Path) -> Result<Source, MediaError> {
    let dec = GifDecoder::new(BufReader::new(std::fs::File::open(path)?))?;
    let mut frames = Vec::new();
    let mut delays = Vec::new();
    for f in dec.into_frames() {
        let f = f?;
        let (n, d) = f.delay().numer_denom_ms();
        let ms = if d == 0 { 100 } else { n / d };
        delays.push(ms.clamp(20, 5000) as u16);
        frames.push(f.into_buffer());
    }
    Ok(Source { frames, delays_ms: delays })
}

fn load_video(path: &Path, secs: f32, fps: u32) -> Result<Source, MediaError> {
    let filter = format!(
        "fps={fps},scale={s}:{s}:force_original_aspect_ratio=increase,crop={s}:{s}",
        s = VIDEO_SIDE
    );
    let child = Command::new("ffmpeg")
        .args(["-v", "error", "-i"])
        .arg(path)
        .args(["-t", &format!("{secs}"), "-vf", &filter, "-pix_fmt", "rgba", "-f", "rawvideo", "-"])
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn();
    let mut child = match child {
        Ok(c) => c,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Err(MediaError::NoFfmpeg),
        Err(e) => return Err(e.into()),
    };
    let mut raw = Vec::new();
    child.stdout.take().unwrap().read_to_end(&mut raw)?;
    if !child.wait()?.success() && raw.is_empty() {
        return Err(MediaError::Ffmpeg);
    }
    let size = (VIDEO_SIDE * VIDEO_SIDE * 4) as usize;
    let frames: Vec<RgbaImage> = raw
        .chunks_exact(size)
        .map(|c| RgbaImage::from_raw(VIDEO_SIDE, VIDEO_SIDE, c.to_vec()).unwrap())
        .collect();
    let delay = (1000 / fps.max(1)) as u16;
    let delays_ms = vec![delay; frames.len()];
    Ok(Source { frames, delays_ms })
}

/// Si hay más de `max` cuadros, toma muestras repartidas y suma sus duraciones.
pub fn limit_frames(src: Source, max: usize) -> Source {
    let n = src.frames.len();
    if n <= max {
        return src;
    }
    let mut frames = Vec::with_capacity(max);
    let mut delays = Vec::with_capacity(max);
    for i in 0..max {
        let a = i * n / max;
        let b = (i + 1) * n / max;
        frames.push(src.frames[a].clone());
        let total: u32 = src.delays_ms[a..b].iter().map(|d| *d as u32).sum();
        delays.push(total.min(u16::MAX as u32) as u16);
    }
    Source { frames, delays_ms: delays }
}

/// Rectángulo cuadrado que se recorta de la fuente: (x, y, lado).
pub fn crop_rect(w: u32, h: u32, a: &Adjust) -> (u32, u32, u32) {
    let side = ((w.min(h) as f32) / a.zoom.max(1.0)).round().max(1.0) as u32;
    let free_x = (w - side) as f32;
    let free_y = (h - side) as f32;
    let x = (free_x / 2.0 * (1.0 + a.offset_x.clamp(-1.0, 1.0))).round() as u32;
    let y = (free_y / 2.0 * (1.0 + a.offset_y.clamp(-1.0, 1.0))).round() as u32;
    (x.min(w - side), y.min(h - side), side)
}

fn tone(px: &mut Rgba<u8>, a: &Adjust) -> [u8; 3] {
    let alpha = px[3] as f32 / 255.0;
    let mut c = [0f32; 3];
    for i in 0..3 {
        c[i] = px[i] as f32 / 255.0 * alpha; // sobre fondo negro
    }
    let luma = 0.299 * c[0] + 0.587 * c[1] + 0.114 * c[2];
    let mut out = [0u8; 3];
    for i in 0..3 {
        let s = luma + (c[i] - luma) * a.saturation;
        let v = (s - 0.5) * a.contrast + 0.5 + a.brightness;
        out[i] = (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    }
    out
}

/// Un cuadro listo para la pantalla (128×128).
pub fn render_frame(img: &RgbaImage, a: &Adjust, filter: FilterType) -> RgbImage {
    let (x, y, side) = crop_rect(img.width(), img.height(), a);
    let cropped = imageops::crop_imm(img, x, y, side, side).to_image();
    let mut small = imageops::resize(&cropped, SCREEN_W, SCREEN_H, filter);
    let mut out = RgbImage::new(SCREEN_W, SCREEN_H);
    for (o, p) in out.pixels_mut().zip(small.pixels_mut()) {
        o.0 = tone(p, a);
    }
    out
}

/// Todos los cuadros con sus duraciones ajustadas.
pub fn render(src: &Source, a: &Adjust) -> (Vec<RgbImage>, Vec<u16>) {
    let frames = src.frames.iter().map(|f| render_frame(f, a, FilterType::Lanczos3)).collect();
    let delays = src
        .delays_ms
        .iter()
        .map(|d| ((*d as f32) * a.speed_factor).round().clamp(0.0, u16::MAX as f32) as u16)
        .collect();
    (frames, delays)
}

/// Cuadro de 128×128 → 32 768 B RGB565 LE.
pub fn to_rgb565(img: &RgbImage) -> Vec<u8> {
    let mut out = Vec::with_capacity((SCREEN_W * SCREEN_H * 2) as usize);
    for p in img.pixels() {
        out.extend_from_slice(&rgb565(p[0], p[1], p[2]));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn solid(w: u32, h: u32, c: [u8; 4]) -> RgbaImage {
        RgbaImage::from_pixel(w, h, Rgba(c))
    }

    #[test]
    fn crop_is_centered_square() {
        assert_eq!(crop_rect(1920, 1080, &Adjust::default()), (420, 0, 1080));
        let a = Adjust { zoom: 2.0, offset_x: 1.0, offset_y: -1.0, ..Default::default() };
        assert_eq!(crop_rect(1920, 1080, &a), (1380, 0, 540));
    }

    #[test]
    fn render_produces_screen_sized_frames() {
        let src = Source { frames: vec![solid(300, 200, [255, 0, 0, 255])], delays_ms: vec![0] };
        let (f, d) = render(&src, &Adjust::default());
        assert_eq!((f[0].width(), f[0].height()), (128, 128));
        assert_eq!(f[0].get_pixel(64, 64).0, [255, 0, 0]);
        assert_eq!(d, vec![0]);
        assert_eq!(to_rgb565(&f[0]).len(), 32768);
    }

    #[test]
    fn transparent_becomes_black_and_brightness_applies() {
        let src = Source { frames: vec![solid(10, 10, [255, 255, 255, 0])], delays_ms: vec![0] };
        let (f, _) = render(&src, &Adjust::default());
        assert_eq!(f[0].get_pixel(0, 0).0, [0, 0, 0]);
        let a = Adjust { brightness: 0.2, ..Default::default() };
        let (f, _) = render(&src, &a);
        assert_eq!(f[0].get_pixel(0, 0).0, [51, 51, 51]);
    }

    #[test]
    fn limit_frames_keeps_total_duration() {
        let src = Source { frames: vec![solid(2, 2, [0; 4]); 600], delays_ms: vec![10; 600] };
        let out = limit_frames(src, 255);
        assert_eq!(out.frames.len(), 255);
        assert_eq!(out.duration_ms(), 6000);
    }

    #[test]
    fn speed_factor_scales_delays() {
        let src = Source { frames: vec![solid(2, 2, [0; 4]); 2], delays_ms: vec![100, 50] };
        let a = Adjust { speed_factor: 2.0, ..Default::default() };
        assert_eq!(render(&src, &a).1, vec![200, 100]);
    }
}
