use std::io::Write;
use std::path::PathBuf;
use std::process::ExitCode;

use ak820_core::media::{self, Adjust};
use ak820_core::{detect, ColorMode, local_now, Direction, Effect, Keyboard, Lighting, Presence, Sleep};
use clap::{Parser, Subcommand};

#[derive(Parser)]
#[command(name = "ak820", version, about = "Controla el AJAZZ AK820 Pro (por cable USB)")]
struct Cli {
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// Muestra si el teclado está conectado
    Status,
    /// Pone en hora el reloj de la pantalla
    Time,
    /// Sube una imagen, GIF o video a la pantalla
    Screen {
        file: PathBuf,
        /// Acercar (1 = sin zoom)
        #[arg(long, default_value_t = 1.0)]
        zoom: f32,
        /// Brillo, de -1 a 1
        #[arg(long, default_value_t = 0.0, allow_hyphen_values = true)]
        brightness: f32,
        /// Contraste (1 = igual)
        #[arg(long, default_value_t = 1.0)]
        contrast: f32,
        /// Segundos máximos de video
        #[arg(long, default_value_t = 4.0)]
        seconds: f32,
        /// Cuadros por segundo para videos
        #[arg(long, default_value_t = 12)]
        fps: u32,
    },
    /// Cambia las luces. Efectos: ver `ak820 effects`
    Lights {
        effect: String,
        /// Color en hex, p. ej. ff8f57
        #[arg(long, default_value = "ffffff")]
        color: String,
        #[arg(long)]
        rainbow: bool,
        /// Arcoíris en sentido contrario
        #[arg(long)]
        reverse: bool,
        #[arg(long, default_value_t = 4)]
        brightness: u8,
        #[arg(long, default_value_t = 3)]
        speed: u8,
        /// left, right, up, down
        #[arg(long, default_value = "right")]
        direction: String,
    },
    /// Lista los efectos de luz
    Effects,
    /// Apagar luces tras inactividad: never, 1, 5, 30
    Sleep { minutes: String },
}

fn effect_by_name(s: &str) -> Option<Effect> {
    let s = s.to_lowercase();
    Effect::ALL.into_iter().find(|e| format!("{e:?}").to_lowercase() == s || e.label().to_lowercase() == s)
}

fn parse_hex(s: &str) -> Option<[u8; 3]> {
    let s = s.trim_start_matches('#');
    if s.len() != 6 {
        return None;
    }
    let v = u32::from_str_radix(s, 16).ok()?;
    Some([(v >> 16) as u8, (v >> 8) as u8, v as u8])
}

fn run(cli: Cli) -> Result<(), String> {
    match cli.cmd {
        Cmd::Status => {
            match detect() {
                Presence::Wired { control, data } => {
                    println!("Conectado por cable (control {}, datos {})", control.display(), data.display())
                }
                Presence::DongleOnly => println!("Solo receptor 2.4G: conecta el cable para controlarlo"),
                Presence::Absent => println!("No conectado"),
            }
            Ok(())
        }
        Cmd::Effects => {
            for e in Effect::ALL {
                println!("{:<12} {}", format!("{e:?}").to_lowercase(), e.label());
            }
            Ok(())
        }
        Cmd::Time => {
            let now = local_now();
            Keyboard::open().and_then(|mut k| k.sync_time(now)).map_err(|e| e.to_string())?;
            println!("Hora sincronizada: {:02}:{:02}:{:02}", now.hour, now.minute, now.second);
            Ok(())
        }
        Cmd::Screen { file, zoom, brightness, contrast, seconds, fps } => {
            let src = media::load(&file, seconds, fps).map_err(|e| e.to_string())?;
            let adjust = Adjust { zoom, brightness, contrast, ..Default::default() };
            let (frames, delays) = media::render(&src, &adjust);
            let raw: Vec<Vec<u8>> = frames.iter().map(media::to_rgb565).collect();
            println!("{} cuadro(s), ~{:.0} s de subida", raw.len(), ak820_core::device::estimated_upload_secs(raw.len()));
            let mut kb = Keyboard::open().map_err(|e| e.to_string())?;
            let missing = kb
                .upload(&raw, &delays, |done, total| {
                    print!("\rSubiendo {:>3} %", done * 100 / total);
                    let _ = std::io::stdout().flush();
                    true
                })
                .map_err(|e| e.to_string())?;
            println!("\rListo{}", if missing > 0 { format!(" ({missing} bloques sin confirmación)") } else { String::new() });
            Ok(())
        }
        Cmd::Lights { effect, color, rainbow, reverse, brightness, speed, direction } => {
            let effect = effect_by_name(&effect).ok_or("Efecto desconocido: mira `ak820 effects`")?;
            let rgb = parse_hex(&color).ok_or("Color inválido, usa hex como ff8f57")?;
            let direction = match direction.as_str() {
                "left" => Direction::Left,
                "up" => Direction::Up,
                "down" => Direction::Down,
                _ => Direction::Right,
            };
            let color_mode = match (rainbow, reverse) {
                (_, true) => ColorMode::RainbowReversed,
                (true, false) => ColorMode::Rainbow,
                _ => ColorMode::Fixed,
            };
            let l = Lighting { effect, rgb, color_mode, brightness, speed, direction };
            Keyboard::open().and_then(|mut k| k.set_lighting(&l)).map_err(|e| e.to_string())?;
            println!("Luces: {}", effect.label());
            Ok(())
        }
        Cmd::Sleep { minutes } => {
            let s = match minutes.as_str() {
                "never" | "0" | "nunca" => Sleep::Never,
                "1" => Sleep::OneMinute,
                "5" => Sleep::FiveMinutes,
                "30" => Sleep::ThirtyMinutes,
                _ => return Err("Usa never, 1, 5 o 30".into()),
            };
            Keyboard::open().and_then(|mut k| k.set_sleep(s)).map_err(|e| e.to_string())?;
            println!("Suspensión: {}", s.label());
            Ok(())
        }
    }
}

fn main() -> ExitCode {
    match run(Cli::parse()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("Error: {e}");
            ExitCode::FAILURE
        }
    }
}
