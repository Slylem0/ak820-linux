//! Paquetes del protocolo HID del AK820 Pro (MCU Sonix).
//!
//! Todo lo de este módulo es puro: arma los bytes exactos que viajan por el cable
//! ("wire bytes"), sin tocar el dispositivo. Así se puede probar sin el teclado.

pub const VENDOR_ID: u16 = 0x0C45;
/// Conectado por cable USB (el único modo que acepta la pantalla).
pub const PRODUCT_ID_WIRED: u16 = 0x800A;
/// Receptor 2.4G: usa otro protocolo; no se controla desde aquí.
pub const PRODUCT_ID_DONGLE: u16 = 0xFDFD;

/// Usage page de la interfaz de control (feature reports de 64 B).
pub const USAGE_PAGE_CONTROL: u16 = 0xFF13;
/// Usage page de la interfaz de datos (reportes de salida de 4096 B).
pub const USAGE_PAGE_DATA: u16 = 0xFF68;

pub const PACKET_LEN: usize = 64;
pub const CHUNK_LEN: usize = 4096;
pub const SCREEN_W: u32 = 128;
pub const SCREEN_H: u32 = 128;
pub const FRAME_BYTES: usize = (SCREEN_W * SCREEN_H * 2) as usize;
pub const HEADER_LEN: usize = 256;
pub const MAX_FRAMES: usize = 255;

pub const CMD_SAVE: u8 = 0x02;
pub const CMD_MODE: u8 = 0x13;
pub const CMD_SLEEP: u8 = 0x17;
pub const CMD_START: u8 = 0x18;
pub const CMD_TIME: u8 = 0x28;
pub const CMD_IMAGE: u8 = 0x72;
pub const CMD_FINISH: u8 = 0xF0;

pub type Packet = [u8; PACKET_LEN];

/// Paquete de control: `[04, cmd, b2, 0, 0, 0, 0, 0, b8, 0…]`.
pub fn control(cmd: u8, b2: u8, b8: u8) -> Packet {
    let mut p = [0u8; PACKET_LEN];
    p[0] = 0x04;
    p[1] = cmd;
    p[2] = b2;
    p[8] = b8;
    p
}

/// Fecha y hora para el reloj de la pantalla.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DateTime {
    pub year: u16,
    pub month: u8,
    pub day: u8,
    pub hour: u8,
    pub minute: u8,
    pub second: u8,
}

/// Datos de la hora (verificado en hardware): `[00 01 5A AA MM DD hh mm ss 00 04 … AA 55]`.
pub fn time_data(t: DateTime) -> Packet {
    let mut p = [0u8; PACKET_LEN];
    p[1] = 0x01;
    p[2] = 0x5A;
    p[3] = t.year.saturating_sub(2000) as u8;
    p[4] = t.month;
    p[5] = t.day;
    p[6] = t.hour;
    p[7] = t.minute;
    p[8] = t.second;
    p[10] = 0x04;
    p[62] = 0xAA;
    p[63] = 0x55;
    p
}

/// Tiempo para que el teclado apague las luces por inactividad.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sleep {
    Never = 0,
    OneMinute = 1,
    FiveMinutes = 2,
    ThirtyMinutes = 3,
}

impl Sleep {
    pub const ALL: [Sleep; 4] = [Sleep::Never, Sleep::OneMinute, Sleep::FiveMinutes, Sleep::ThirtyMinutes];

    pub fn label(self) -> &'static str {
        match self {
            Sleep::Never => "Nunca",
            Sleep::OneMinute => "1 minuto",
            Sleep::FiveMinutes => "5 minutos",
            Sleep::ThirtyMinutes => "30 minutos",
        }
    }
}

/// Datos del temporizador de suspensión, con los mismos bytes en el cable que la
/// implementación de referencia (63 B: el primer 0x00 no viaja).
pub fn sleep_data(s: Sleep) -> Vec<u8> {
    let mut p = vec![0u8; PACKET_LEN - 1];
    p[7] = s as u8;
    p[61] = 0xAA;
    p[62] = 0x55;
    p
}

/// Efectos de luz del firmware.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Effect {
    Off,
    Static,
    SingleOn,
    SingleOff,
    Glittering,
    Falling,
    Colourful,
    Breath,
    Spectrum,
    Outward,
    Scrolling,
    Rolling,
    Rotating,
    Explode,
    Launch,
    Ripples,
    Flowing,
    Pulsating,
    Tilt,
    Shuttle,
    /// Un color distinto por tecla (banco RGB, comando 0x23).
    Custom,
}

/// Cómo se colorea el efecto (byte 8 del paquete de modo).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ColorMode {
    Fixed = 0,
    Rainbow = 1,
    RainbowReversed = 2,
}

impl ColorMode {
    pub fn label(self) -> &'static str {
        match self {
            ColorMode::Fixed => "Un color",
            ColorMode::Rainbow => "Arcoíris",
            ColorMode::RainbowReversed => "Arcoíris invertido",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    Left = 0,
    Down = 1,
    Up = 2,
    Right = 3,
}

impl Direction {
    pub fn label(self) -> &'static str {
        match self {
            Direction::Left => "Izquierda",
            Direction::Down => "Abajo",
            Direction::Up => "Arriba",
            Direction::Right => "Derecha",
        }
    }
}

impl Effect {
    /// Los 20 efectos del firmware (0x00..=0x13) más el modo por tecla (0x80).
    pub const ALL: [Effect; 21] = [
        Effect::Off, Effect::Static, Effect::SingleOn, Effect::SingleOff, Effect::Glittering,
        Effect::Falling, Effect::Colourful, Effect::Breath, Effect::Spectrum, Effect::Outward,
        Effect::Scrolling, Effect::Rolling, Effect::Rotating, Effect::Explode, Effect::Launch,
        Effect::Ripples, Effect::Flowing, Effect::Pulsating, Effect::Tilt, Effect::Shuttle,
        Effect::Custom,
    ];

    /// Byte del modo en el firmware.
    pub fn code(self) -> u8 {
        match self {
            Effect::Custom => 0x80,
            e => Self::ALL.iter().position(|x| *x == e).unwrap() as u8,
        }
    }

    /// ¿Usa el color / arcoíris del paquete de modo?
    pub fn uses_color(self) -> bool {
        !matches!(self, Effect::Off | Effect::Custom | Effect::Spectrum)
    }

    pub fn label(self) -> &'static str {
        match self {
            Effect::Off => "Apagado",
            Effect::Static => "Fijo",
            Effect::SingleOn => "Al pulsar (enciende)",
            Effect::SingleOff => "Al pulsar (apaga)",
            Effect::Glittering => "Destellos",
            Effect::Falling => "Lluvia",
            Effect::Colourful => "Multicolor",
            Effect::Breath => "Respiración",
            Effect::Spectrum => "Espectro",
            Effect::Outward => "Desde el centro",
            Effect::Scrolling => "Desplazamiento",
            Effect::Rolling => "Rodando",
            Effect::Rotating => "Giro",
            Effect::Explode => "Explosión",
            Effect::Launch => "Lanzamiento",
            Effect::Ripples => "Ondas",
            Effect::Flowing => "Ola",
            Effect::Pulsating => "Pulso",
            Effect::Tilt => "Inclinación",
            Effect::Shuttle => "Lanzadera",
            Effect::Custom => "Por tecla",
        }
    }

    pub fn directions(self) -> &'static [Direction] {
        match self {
            Effect::Scrolling => &[Direction::Up, Direction::Down],
            Effect::Rolling | Effect::Flowing | Effect::Tilt => &[Direction::Left, Direction::Right],
            _ => &[],
        }
    }

    pub fn uses_speed(self) -> bool {
        !matches!(self, Effect::Off | Effect::Static | Effect::Custom)
    }
}

/// Ajustes de iluminación.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Lighting {
    pub effect: Effect,
    pub rgb: [u8; 3],
    pub color_mode: ColorMode,
    /// 0..=5
    pub brightness: u8,
    /// 0..=5
    pub speed: u8,
    pub direction: Direction,
}

impl Default for Lighting {
    fn default() -> Self {
        Lighting {
            effect: Effect::Flowing,
            rgb: [255, 143, 87],
            color_mode: ColorMode::Rainbow,
            brightness: 4,
            speed: 3,
            direction: Direction::Right,
        }
    }
}

pub const MAX_LEVEL: u8 = 5;

/// Datos del modo de luz (cmd 0x13), tal como los manda el driver oficial:
/// `[modo R G B 0 0 0 0 colorido brillo velocidad dirección 0 0 AA 55]`.
pub fn lighting_data(l: &Lighting) -> Packet {
    let mut p = [0u8; PACKET_LEN];
    p[0] = l.effect.code();
    p[1..4].copy_from_slice(&l.rgb);
    p[8] = l.color_mode as u8;
    p[9] = l.brightness.min(MAX_LEVEL);
    p[10] = l.speed.min(MAX_LEVEL);
    p[11] = l.direction as u8;
    p[14] = 0xAA;
    p[15] = 0x55;
    p
}

/// Cantidad de LED que direcciona el firmware (no todos existen en el AK820 Pro).
pub const LED_COUNT: usize = 144;
pub const CMD_RGB_BANK: u8 = 0x23;
pub const CMD_COMMIT: u8 = 0x02;

/// Banco de colores por tecla: 144 × `[índice, R, G, B]` + `AA 55`, en 9 paquetes de 64 B.
pub fn rgb_bank(colors: &[[u8; 3]; LED_COUNT]) -> Vec<Packet> {
    let mut buf = vec![0u8; PACKET_LEN * 9];
    for (i, c) in colors.iter().enumerate() {
        buf[i * 4] = i as u8;
        buf[i * 4 + 1..i * 4 + 4].copy_from_slice(c);
    }
    buf[574] = 0xAA;
    buf[575] = 0x55;
    buf.chunks(PACKET_LEN).map(|c| c.try_into().unwrap()).collect()
}

/// RGB888 → RGB565 little-endian.
pub fn rgb565(r: u8, g: u8, b: u8) -> [u8; 2] {
    let v = ((r as u16 & 0xF8) << 8) | ((g as u16 & 0xFC) << 3) | (b as u16 >> 3);
    v.to_le_bytes()
}

/// Cabecera de 256 B: nº de cuadros + retardo de cada uno en unidades de 2 ms.
pub fn animation_header(delays_ms: &[u16]) -> [u8; HEADER_LEN] {
    let mut h = [0xFFu8; HEADER_LEN];
    let n = delays_ms.len().min(MAX_FRAMES);
    h[0] = n as u8;
    if n == 1 {
        h[1] = 0;
    } else {
        for (i, d) in delays_ms.iter().take(n).enumerate() {
            h[1 + i] = (d / 2).clamp(1, 255) as u8;
        }
    }
    h
}

/// Carga completa (cabecera + cuadros RGB565), rellenada con 0xFF hasta un múltiplo de 4096.
pub fn animation_payload(frames_rgb565: &[Vec<u8>], delays_ms: &[u16]) -> Vec<u8> {
    assert_eq!(frames_rgb565.len(), delays_ms.len());
    let n = frames_rgb565.len().min(MAX_FRAMES);
    let mut out = Vec::with_capacity(HEADER_LEN + n * FRAME_BYTES + CHUNK_LEN);
    out.extend_from_slice(&animation_header(&delays_ms[..n]));
    for f in &frames_rgb565[..n] {
        assert_eq!(f.len(), FRAME_BYTES, "cada cuadro debe ser 128×128 RGB565");
        out.extend_from_slice(f);
    }
    let chunks = out.len().div_ceil(CHUNK_LEN);
    out.resize(chunks * CHUNK_LEN, 0xFF);
    out
}

/// Configuración de la subida: `[04 72 03 … nº de bloques (u16 LE) en 8..9]`.
pub fn image_config(chunks: usize) -> Packet {
    let mut p = control(CMD_IMAGE, 0x03, 0);
    p[8] = (chunks & 0xFF) as u8;
    p[9] = (chunks >> 8) as u8;
    p
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn control_packet_layout() {
        let p = control(CMD_START, 0, 1);
        assert_eq!(&p[..9], &[0x04, 0x18, 0, 0, 0, 0, 0, 0, 1]);
        assert!(p[9..].iter().all(|b| *b == 0));
    }

    #[test]
    fn time_packet_matches_verified_capture() {
        let p = time_data(DateTime { year: 2026, month: 12, day: 7, hour: 22, minute: 11, second: 30 });
        assert_eq!(&p[..11], &[0x00, 0x01, 0x5A, 26, 12, 7, 22, 11, 30, 0x00, 0x04]);
        assert_eq!(&p[62..], &[0xAA, 0x55]);
    }

    #[test]
    fn rgb565_little_endian() {
        assert_eq!(rgb565(255, 0, 0), [0x00, 0xF8]);
        assert_eq!(rgb565(0, 255, 0), [0xE0, 0x07]);
        assert_eq!(rgb565(0, 0, 255), [0x1F, 0x00]);
        assert_eq!(rgb565(255, 255, 255), [0xFF, 0xFF]);
    }

    #[test]
    fn header_static_and_animated() {
        let h = animation_header(&[100]);
        assert_eq!(&h[..3], &[1, 0, 0xFF]);
        let h = animation_header(&[50, 83, 1000]);
        assert_eq!(&h[..5], &[3, 25, 41, 255, 0xFF]);
    }

    #[test]
    fn payload_single_frame_is_nine_chunks() {
        let f = vec![0u8; FRAME_BYTES];
        let p = animation_payload(&[f], &[0]);
        assert_eq!(p.len(), 9 * CHUNK_LEN);
        assert_eq!(*p.last().unwrap(), 0xFF);
    }

    #[test]
    fn payload_48_frames_is_385_chunks() {
        let frames = vec![vec![0u8; FRAME_BYTES]; 48];
        let p = animation_payload(&frames, &[83; 48]);
        assert_eq!(p.len() / CHUNK_LEN, 385);
        assert_eq!(image_config(385)[8..10], [0x81, 0x01]);
    }

    #[test]
    fn lighting_sent_as_is() {
        let mut l = Lighting { effect: Effect::Static, brightness: 3, speed: 4, ..Default::default() };
        let p = lighting_data(&l);
        assert_eq!((p[0], p[8], p[9], p[10]), (0x01, 1, 3, 4));
        assert_eq!(&p[14..16], &[0xAA, 0x55]);
        l.effect = Effect::Custom;
        l.color_mode = ColorMode::RainbowReversed;
        let p = lighting_data(&l);
        assert_eq!((p[0], p[8]), (0x80, 2));
        assert_eq!(Effect::Shuttle.code(), 0x13);
    }

    #[test]
    fn rgb_bank_layout() {
        let mut c = [[0u8; 3]; LED_COUNT];
        c[1] = [10, 20, 30];
        let b = rgb_bank(&c);
        assert_eq!(b.len(), 9);
        assert_eq!(&b[0][4..8], &[1, 10, 20, 30]);
        assert_eq!(b[8][63], 0x55);
        assert_eq!(b[8][62], 0xAA);
    }

    #[test]
    fn sleep_wire_bytes() {
        let p = sleep_data(Sleep::FiveMinutes);
        assert_eq!(p.len(), 63);
        assert_eq!(p[7], 2);
        assert_eq!(&p[61..], &[0xAA, 0x55]);
    }

    #[test]
    fn effect_codes_follow_firmware_order() {
        assert_eq!(Effect::Off.code(), 0);
        assert_eq!(Effect::Flowing.code(), 0x10);
        assert_eq!(Effect::Shuttle.code(), 0x13);
    }
}
