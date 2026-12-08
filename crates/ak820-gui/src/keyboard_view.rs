//! Dibujo del AK820 Pro (distribución real: perilla arriba a la derecha,
//! pantalla abajo a la derecha junto a la flecha ↑) con una simulación de las luces.

use std::f64::consts::PI;
use std::rc::Rc;
use std::time::Instant;

use ak820_core::{ColorMode, Direction, Effect, Lighting};
use gtk::cairo;
use gtk::prelude::*;

use crate::state::Ui;

#[derive(Clone, Copy)]
enum Kind {
    /// Leyenda e índice de LED del firmware.
    Key(&'static str, u8),
    Gap,
    Knob,
    Screen,
}
use Kind::*;

/// Filas en unidades de tecla (u). Ancho total: 16,25 u.
const ROWS: [&[(Kind, f64)]; 6] = [
    &[(Key("Esc", 1), 1.0), (Gap, 0.5), (Key("F1", 2), 1.0), (Key("F2", 3), 1.0), (Key("F3", 4), 1.0), (Key("F4", 5), 1.0), (Gap, 0.25),
      (Key("F5", 6), 1.0), (Key("F6", 7), 1.0), (Key("F7", 8), 1.0), (Key("F8", 9), 1.0), (Gap, 0.25), (Key("F9", 10), 1.0), (Key("F10", 11), 1.0),
      (Key("F11", 12), 1.0), (Key("F12", 13), 1.0), (Key("Delete", 119), 1.0), (Gap, 0.25), (Knob, 1.0)],
    &[(Key("`", 19), 1.0), (Key("1", 20), 1.0), (Key("2", 21), 1.0), (Key("3", 22), 1.0), (Key("4", 23), 1.0), (Key("5", 24), 1.0), (Key("6", 25), 1.0),
      (Key("7", 26), 1.0), (Key("8", 27), 1.0), (Key("9", 28), 1.0), (Key("0", 29), 1.0), (Key("-", 30), 1.0), (Key("=", 31), 1.0), (Key("Backspace", 103), 2.0),
      (Gap, 0.25), (Key("Home", 117), 1.0)],
    &[(Key("Tab", 37), 1.5), (Key("Q", 38), 1.0), (Key("W", 39), 1.0), (Key("E", 40), 1.0), (Key("R", 41), 1.0), (Key("T", 42), 1.0), (Key("Y", 43), 1.0),
      (Key("U", 44), 1.0), (Key("I", 45), 1.0), (Key("O", 46), 1.0), (Key("P", 47), 1.0), (Key("[", 48), 1.0), (Key("]", 49), 1.0), (Key("\\", 67), 1.5),
      (Gap, 0.25), (Key("PgUp", 118), 1.0)],
    &[(Key("Caps Lock", 55), 1.75), (Key("A", 56), 1.0), (Key("S", 57), 1.0), (Key("D", 58), 1.0), (Key("F", 59), 1.0), (Key("G", 60), 1.0), (Key("H", 61), 1.0),
      (Key("J", 62), 1.0), (Key("K", 63), 1.0), (Key("L", 64), 1.0), (Key(";", 65), 1.0), (Key("'", 66), 1.0), (Key("Enter", 85), 2.25), (Gap, 0.25),
      (Key("PgDn", 121), 1.0)],
    &[(Key("Shift", 73), 2.25), (Key("Z", 74), 1.0), (Key("X", 75), 1.0), (Key("C", 76), 1.0), (Key("V", 77), 1.0), (Key("B", 78), 1.0), (Key("N", 79), 1.0),
      (Key("M", 80), 1.0), (Key(",", 81), 1.0), (Key(".", 82), 1.0), (Key("/", 83), 1.0), (Key("Shift", 84), 1.75), (Gap, 0.25), (Key("↑", 101), 1.0),
      (Screen, 1.0)],
    &[(Key("Ctrl", 91), 1.25), (Key("Win", 92), 1.25), (Key("Alt", 93), 1.25), (Key("", 94), 6.25), (Key("Alt", 95), 1.0), (Key("Fn", 96), 1.0),
      (Key("Ctrl", 98), 1.0), (Gap, 0.25), (Key("←", 99), 1.0), (Key("↓", 100), 1.0), (Key("→", 102), 1.0)],
];
const WIDTH_U: f64 = 16.25;
const HEIGHT_U: f64 = 6.0;

pub fn hsv(h: f64, s: f64, v: f64) -> [f64; 3] {
    let h = h.rem_euclid(360.0) / 60.0;
    let c = v * s;
    let x = c * (1.0 - (h % 2.0 - 1.0).abs());
    let (r, g, b) = match h as u32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let m = v - c;
    [r + m, g + m, b + m]
}

fn noise(i: u32, t: u32) -> f64 {
    let mut x = i.wrapping_mul(374761393) ^ t.wrapping_mul(668265263);
    x = (x ^ (x >> 13)).wrapping_mul(1274126177);
    (x ^ (x >> 16)) as f64 / u32::MAX as f64
}

/// Color aproximado de una tecla. `cx`,`cy` = centro en unidades; `t` en segundos.
fn led(l: &Lighting, cx: f64, cy: f64, idx: u32, t: f64) -> [f64; 3] {
    let speed = if l.effect.uses_speed() { 0.4 + l.speed as f64 * 0.45 } else { 0.0 };
    let tt = t * speed;
    let dir = match l.direction {
        Direction::Left | Direction::Up => -1.0,
        _ => 1.0,
    };
    let (dx, dy) = (cx - WIDTH_U / 2.0, cy - HEIGHT_U / 2.0);
    let radius = (dx * dx + dy * dy).sqrt();
    // (tono, intensidad)
    let (hue, k) = match l.effect {
        Effect::Off => (0.0, 0.0),
        Effect::Static => (cx * 22.0, 1.0),
        Effect::Breath => (cx * 22.0 - tt * 40.0, 0.15 + 0.85 * (0.5 + 0.5 * (tt * 2.0).sin())),
        Effect::Pulsating => (cx * 22.0, 0.2 + 0.8 * (tt * 5.0).sin().abs()),
        Effect::Spectrum => (tt * 90.0, 1.0),
        Effect::Flowing | Effect::Rolling => (cx * 22.0 - dir * tt * 120.0, 1.0),
        Effect::Tilt => ((cx + cy) * 20.0 - dir * tt * 120.0, 1.0),
        Effect::Scrolling => (cy * 45.0 + dir * tt * 120.0, 1.0),
        Effect::Colourful => (noise(idx, 0) * 360.0, 1.0),
        Effect::Glittering => (noise(idx, 7) * 360.0, if noise(idx, (tt * 6.0) as u32) > 0.7 { 1.0 } else { 0.15 }),
        Effect::Falling => (noise(idx, 3) * 360.0, ((cy - tt * 2.0).rem_euclid(6.0) / 6.0).powf(3.0)),
        Effect::Outward | Effect::Ripples => (radius * 35.0 - tt * 120.0, 0.35 + 0.65 * (0.5 + 0.5 * (radius * 1.4 - tt * 4.0).sin())),
        Effect::Explode | Effect::Launch => (radius * 30.0, (1.0 - ((radius - (tt * 3.0).rem_euclid(10.0)).abs() / 1.5)).max(0.08)),
        Effect::Rotating => (dy.atan2(dx).to_degrees() + tt * 120.0, 1.0),
        Effect::Shuttle => (cx * 15.0, (1.0 - ((cx - (8.0 + 8.0 * (tt * 1.5).sin())).abs() / 2.5)).max(0.08)),
        Effect::SingleOn => (noise(idx, 1) * 360.0, if noise(idx, (tt * 3.0) as u32) > 0.93 { 1.0 } else { 0.05 }),
        Effect::SingleOff => (cx * 22.0, if noise(idx, (tt * 3.0) as u32) > 0.93 { 0.05 } else { 1.0 }),
        Effect::Custom => (0.0, 1.0),
    };
    let base = if l.color_mode != ColorMode::Fixed || l.effect == Effect::Spectrum {
        let sign = if l.color_mode == ColorMode::RainbowReversed { -1.0 } else { 1.0 };
        hsv(hue * sign, 0.85, 1.0)
    } else {
        [l.rgb[0] as f64 / 255.0, l.rgb[1] as f64 / 255.0, l.rgb[2] as f64 / 255.0]
    };
    let b = k * l.brightness.min(5) as f64 / 5.0;
    [base[0] * b, base[1] * b, base[2] * b]
}

fn rounded(cr: &cairo::Context, x: f64, y: f64, w: f64, h: f64, r: f64) {
    let r = r.min(w / 2.0).min(h / 2.0);
    cr.new_sub_path();
    cr.arc(x + w - r, y + r, r, -PI / 2.0, 0.0);
    cr.arc(x + w - r, y + h - r, r, 0.0, PI / 2.0);
    cr.arc(x + r, y + h - r, r, PI / 2.0, PI);
    cr.arc(x + r, y + r, r, PI, 1.5 * PI);
    cr.close_path();
}

/// Símbolo con Shift que va encima de la leyenda principal.
fn shifted(label: &str) -> Option<&'static str> {
    Some(match label {
        "`" => "~", "1" => "!", "2" => "@", "3" => "#", "4" => "$", "5" => "%", "6" => "^", "7" => "&",
        "8" => "*", "9" => "(", "0" => ")", "-" => "_", "=" => "+", "[" => "{", "]" => "}", "\\" => "|",
        ";" => ":", "'" => "\"", "," => "<", "." => ">", "/" => "?",
        _ => return None,
    })
}

fn mix(a: [f64; 3], b: [f64; 3], k: f64) -> [f64; 3] {
    [a[0] + (b[0] - a[0]) * k, a[1] + (b[1] - a[1]) * k, a[2] + (b[2] - a[2]) * k]
}

struct Cap {
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    led: [f64; 3],
    label: &'static str,
}

fn text_centered(cr: &cairo::Context, s: &str, cx: f64, cy: f64) {
    if let Ok(e) = cr.text_extents(s) {
        cr.move_to(cx - e.width() / 2.0 - e.x_bearing(), cy - e.height() / 2.0 - e.y_bearing());
        let _ = cr.show_text(s);
    }
}

fn draw_cap(cr: &cairo::Context, c: &Cap, u: f64, lit: f64) {
    let (x, y, w, h) = (c.x, c.y, c.w, c.h);
    // Falda de la tecla: plástico negro con un borde que recoge la luz de abajo.
    rounded(cr, x, y, w, h, u * 0.1);
    let g = cairo::LinearGradient::new(0.0, y, 0.0, y + h);
    g.add_color_stop_rgb(0.0, 0.16, 0.165, 0.18);
    g.add_color_stop_rgb(1.0, 0.065, 0.068, 0.075);
    let _ = cr.set_source(&g);
    let _ = cr.fill_preserve();
    cr.set_source_rgba(c.led[0], c.led[1], c.led[2], 0.55 * lit);
    cr.set_line_width(1.0);
    let _ = cr.stroke();

    // Cara superior (cóncava): más pequeña y desplazada hacia arriba.
    let (sx, sy, sw, sh) = (x + u * 0.09, y + u * 0.05, w - u * 0.18, h - u * 0.2);
    rounded(cr, sx, sy, sw, sh, u * 0.08);
    let g = cairo::LinearGradient::new(0.0, sy, 0.0, sy + sh);
    g.add_color_stop_rgb(0.0, 0.215, 0.22, 0.24);
    g.add_color_stop_rgb(0.55, 0.17, 0.175, 0.19);
    g.add_color_stop_rgb(1.0, 0.145, 0.15, 0.165);
    let _ = cr.set_source(&g);
    let _ = cr.fill_preserve();
    cr.set_source_rgba(1.0, 1.0, 1.0, 0.07);
    cr.set_line_width(1.0);
    let _ = cr.stroke();

    if c.label.is_empty() {
        return;
    }
    // Leyendas translúcidas: brillan con el color del LED.
    let lc = if lit > 0.02 { mix(c.led, [1.0, 1.0, 1.0], 0.25) } else { [0.55, 0.56, 0.6] };
    let a = if lit > 0.02 { 0.45 + 0.55 * lit } else { 0.7 };
    cr.set_source_rgba(lc[0], lc[1], lc[2], a);
    let single = c.label.chars().count() == 1;
    if let Some(top) = shifted(c.label) {
        cr.set_font_size(u * 0.2);
        text_centered(cr, top, sx + sw / 2.0, sy + sh * 0.3);
        cr.set_font_size(u * 0.22);
        text_centered(cr, c.label, sx + sw / 2.0, sy + sh * 0.7);
    } else if single {
        cr.set_font_size(u * 0.27);
        text_centered(cr, c.label, sx + sw / 2.0, sy + sh / 2.0);
    } else {
        cr.set_font_size((u * 0.155).max(7.0));
        if let Ok(e) = cr.text_extents(c.label) {
            cr.move_to(sx + u * 0.1 - e.x_bearing(), sy + u * 0.1 - e.y_bearing());
            let _ = cr.show_text(c.label);
        }
    }
}

fn draw_knob(cr: &cairo::Context, cx: f64, cy: f64, r: f64, t: f64) {
    // Sombra
    cr.arc(cx, cy + r * 0.12, r * 1.04, 0.0, 2.0 * PI);
    cr.set_source_rgba(0.0, 0.0, 0.0, 0.55);
    let _ = cr.fill();
    // Aro moleteado de aluminio
    let g = cairo::LinearGradient::new(cx - r, cy - r, cx + r, cy + r);
    g.add_color_stop_rgb(0.0, 0.62, 0.63, 0.66);
    g.add_color_stop_rgb(0.5, 0.3, 0.31, 0.33);
    g.add_color_stop_rgb(1.0, 0.5, 0.51, 0.54);
    cr.arc(cx, cy, r, 0.0, 2.0 * PI);
    let _ = cr.set_source(&g);
    let _ = cr.fill();
    cr.set_line_width((r * 0.05).max(0.8));
    for i in 0..48 {
        let a = i as f64 / 48.0 * 2.0 * PI;
        let shade = 0.5 + 0.5 * (a - PI / 4.0).cos();
        cr.set_source_rgba(0.08, 0.08, 0.09, 0.25 + 0.35 * shade);
        cr.move_to(cx + a.cos() * r * 0.8, cy + a.sin() * r * 0.8);
        cr.line_to(cx + a.cos() * r * 0.99, cy + a.sin() * r * 0.99);
        let _ = cr.stroke();
    }
    // Tapa central cepillada
    let g = cairo::RadialGradient::new(cx - r * 0.25, cy - r * 0.3, r * 0.05, cx, cy, r * 0.78);
    g.add_color_stop_rgb(0.0, 0.48, 0.49, 0.52);
    g.add_color_stop_rgb(1.0, 0.16, 0.165, 0.18);
    cr.arc(cx, cy, r * 0.76, 0.0, 2.0 * PI);
    let _ = cr.set_source(&g);
    let _ = cr.fill();
    // Marca de posición que gira despacio
    let a = -PI / 2.0 + (t * 0.6).sin() * 0.5;
    cr.arc(cx + a.cos() * r * 0.52, cy + a.sin() * r * 0.52, r * 0.07, 0.0, 2.0 * PI);
    cr.set_source_rgba(0.95, 0.95, 0.97, 0.85);
    let _ = cr.fill();
}

fn draw_screen(cr: &cairo::Context, x: f64, y: f64, w: f64, h: f64, u: f64, frame: Option<&image::RgbImage>) {
    // Marco brillante tipo vidrio
    rounded(cr, x, y, w, h, u * 0.1);
    let g = cairo::LinearGradient::new(0.0, y, 0.0, y + h);
    g.add_color_stop_rgb(0.0, 0.2, 0.2, 0.22);
    g.add_color_stop_rgb(1.0, 0.04, 0.04, 0.045);
    let _ = cr.set_source(&g);
    let _ = cr.fill();
    let inset = u * 0.08;
    let side = (w.min(h) - inset * 2.0).max(1.0);
    let (px, py) = (x + (w - side) / 2.0, y + (h - side) / 2.0);
    rounded(cr, px, py, side, side, u * 0.04);
    cr.set_source_rgb(0.0, 0.0, 0.0);
    let _ = cr.fill_preserve();
    if let Some(img) = frame {
        let mut data = Vec::with_capacity((img.width() * img.height() * 4) as usize);
        for p in img.pixels() {
            data.extend_from_slice(&[p[2], p[1], p[0], 255]);
        }
        let (iw, ih) = (img.width() as i32, img.height() as i32);
        if let Ok(surf) = cairo::ImageSurface::create_for_data(data, cairo::Format::Rgb24, iw, ih, iw * 4) {
            cr.save().ok();
            cr.clip();
            cr.translate(px, py);
            cr.scale(side / iw as f64, side / ih as f64);
            let _ = cr.set_source_surface(&surf, 0.0, 0.0);
            cr.source().set_filter(cairo::Filter::Good);
            let _ = cr.paint();
            cr.restore().ok();
        }
    } else {
        // Sin imagen cargada: la hora, como muestra el teclado de fábrica.
        cr.new_path();
        let now = ak820_core::local_now();
        cr.set_source_rgb(0.85, 0.9, 1.0);
        cr.set_font_size(side * 0.3);
        text_centered(cr, &format!("{:02}:{:02}", now.hour, now.minute), px + side / 2.0, py + side * 0.45);
        cr.set_font_size(side * 0.12);
        cr.set_source_rgba(0.85, 0.9, 1.0, 0.6);
        text_centered(cr, &format!("{:02}/{:02}", now.day, now.month), px + side / 2.0, py + side * 0.75);
    }
    // Reflejo diagonal del vidrio
    rounded(cr, px, py, side, side, u * 0.04);
    let g = cairo::LinearGradient::new(px, py, px + side, py + side);
    g.add_color_stop_rgba(0.0, 1.0, 1.0, 1.0, 0.16);
    g.add_color_stop_rgba(0.45, 1.0, 1.0, 1.0, 0.0);
    let _ = cr.set_source(&g);
    let _ = cr.fill();
}

/// Geometría del dibujo para un tamaño dado (compartida por el dibujo y los clics).
struct Geo {
    ox: f64,
    oy: f64,
    u: f64,
    cw: f64,
    ch: f64,
}

const BEZEL_X: f64 = 0.42;
const BEZEL_TOP: f64 = 0.42;
const BEZEL_BOT: f64 = 0.5;

fn geo(w: f64, h: f64) -> Geo {
    let total_w = WIDTH_U + 2.0 * BEZEL_X;
    let total_h = HEIGHT_U + BEZEL_TOP + BEZEL_BOT;
    let u = ((w - 24.0) / total_w).min((h - 30.0) / total_h).max(8.0);
    let (cw, ch) = (total_w * u, total_h * u);
    Geo { ox: (w - cw) / 2.0, oy: (h - ch) / 2.0 - u * 0.08, u, cw, ch }
}

/// Una pieza del teclado ya ubicada: rectángulo en píxeles y centro en unidades.
struct Placed {
    kind: Kind,
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    cu: (f64, f64),
}

fn place(g: &Geo) -> Vec<Placed> {
    let u = g.u;
    let gap = (u * 0.07).max(2.0);
    let mut out = Vec::new();
    for (ri, row) in ROWS.iter().enumerate() {
        let mut x = 0.0;
        // La fila F está un poco separada del resto, como en el teclado real.
        let fy = if ri == 0 { -0.08 } else { 0.0 };
        for (kind, wu) in row.iter() {
            if !matches!(kind, Gap) {
                out.push(Placed {
                    kind: *kind,
                    x: g.ox + BEZEL_X * u + x * u + gap / 2.0,
                    y: g.oy + BEZEL_TOP * u + (ri as f64 + fy) * u + gap / 2.0,
                    w: wu * u - gap,
                    h: u - gap,
                    cu: (x + wu / 2.0, ri as f64 + 0.5),
                });
            }
            x += wu;
        }
    }
    out
}

/// Teclas con su LED y su centro (en unidades), para las plantillas.
pub struct KeyInfo {
    pub led: u8,
    pub label: &'static str,
    pub cx: f64,
    pub cy: f64,
}

pub fn keys() -> Vec<KeyInfo> {
    place(&geo(1000.0, 400.0))
        .into_iter()
        .filter_map(|p| match p.kind {
            Key(label, led) => Some(KeyInfo { led, label, cx: p.cu.0 / WIDTH_U, cy: p.cu.1 / HEIGHT_U }),
            _ => None,
        })
        .collect()
}

fn led_at(w: f64, h: f64, px: f64, py: f64) -> Option<u8> {
    place(&geo(w, h)).into_iter().find_map(|p| match p.kind {
        Key(_, led) if px >= p.x && px <= p.x + p.w && py >= p.y && py <= p.y + p.h => Some(led),
        _ => None,
    })
}

pub fn new(ui: &Rc<Ui>) -> gtk::DrawingArea {
    let area = gtk::DrawingArea::builder().hexpand(true).content_height(340).css_classes(["keyboard-area"]).build();
    let start = Instant::now();
    {
        let ui = ui.clone();
        area.set_draw_func(move |_, cr, w, h| draw(cr, w as f64, h as f64, &ui, start.elapsed().as_secs_f64()));
    }

    // Pintar teclas en el modo «Por tecla»: clic o arrastre.
    let drag = gtk::GestureDrag::new();
    let paint = {
        let ui = ui.clone();
        move |a: &gtk::DrawingArea, x: f64, y: f64| {
            let mut s = ui.shared.borrow_mut();
            if s.lighting.effect != Effect::Custom {
                return;
            }
            if let Some(led) = led_at(a.width() as f64, a.height() as f64, x, y) {
                let b = s.brush;
                if s.custom[led as usize] != b {
                    s.custom[led as usize] = b;
                    s.custom_dirty = true;
                }
            }
        }
    };
    {
        let paint = paint.clone();
        drag.connect_drag_begin(move |g, x, y| {
            if let Some(a) = g.widget().and_downcast::<gtk::DrawingArea>() {
                paint(&a, x, y);
            }
        });
    }
    drag.connect_drag_update(move |g, dx, dy| {
        if let (Some(a), Some((x, y))) = (g.widget().and_downcast::<gtk::DrawingArea>(), g.start_point()) {
            paint(&a, x + dx, y + dy);
        }
    });
    area.add_controller(drag);
    {
        let ui = ui.clone();
        let motion = gtk::EventControllerMotion::new();
        motion.connect_motion(move |m, x, y| {
            if let Some(a) = m.widget().and_downcast::<gtk::DrawingArea>() {
                let custom = ui.shared.borrow().lighting.effect == Effect::Custom;
                let over = custom && led_at(a.width() as f64, a.height() as f64, x, y).is_some();
                a.set_cursor_from_name(Some(if over { "crosshair" } else { "default" }));
            }
        });
        area.add_controller(motion);
    }
    area.add_tick_callback(|a, _| {
        a.queue_draw();
        gtk::glib::ControlFlow::Continue
    });
    area
}

fn draw(cr: &cairo::Context, w: f64, h: f64, ui: &Ui, t: f64) {
    let s = ui.shared.borrow();
    let l = s.lighting;
    let g = geo(w, h);
    let (ox, oy, u, cw, ch) = (g.ox, g.oy, g.u, g.cw, g.ch);
    let bright = l.brightness.min(5) as f64 / 5.0;

    // Sombra en la mesa
    for i in 0..8 {
        let k = i as f64;
        rounded(cr, ox + u * 0.1 - k * 2.0, oy + u * 0.35 + k * 1.2, cw - u * 0.2 + k * 4.0, ch + k * 1.5, u * 0.5 + k * 2.0);
        cr.set_source_rgba(0.0, 0.0, 0.0, 0.06);
        let _ = cr.fill();
    }

    // Chasis: plástico mate con borde superior iluminado
    rounded(cr, ox, oy, cw, ch, u * 0.45);
    let gr = cairo::LinearGradient::new(0.0, oy, 0.0, oy + ch);
    gr.add_color_stop_rgb(0.0, 0.2, 0.205, 0.225);
    gr.add_color_stop_rgb(0.08, 0.145, 0.15, 0.165);
    gr.add_color_stop_rgb(1.0, 0.085, 0.088, 0.098);
    let _ = cr.set_source(&gr);
    let _ = cr.fill_preserve();
    let gr = cairo::LinearGradient::new(0.0, oy, 0.0, oy + ch);
    gr.add_color_stop_rgba(0.0, 1.0, 1.0, 1.0, 0.22);
    gr.add_color_stop_rgba(0.3, 1.0, 1.0, 1.0, 0.04);
    gr.add_color_stop_rgba(1.0, 1.0, 1.0, 1.0, 0.02);
    let _ = cr.set_source(&gr);
    cr.set_line_width(1.2);
    let _ = cr.stroke();

    // Placa donde van los switches
    let (px, py) = (ox + BEZEL_X * u - u * 0.06, oy + BEZEL_TOP * u - u * 0.06);
    let (pw, ph) = (WIDTH_U * u + u * 0.12, HEIGHT_U * u + u * 0.12);
    rounded(cr, px, py, pw, ph, u * 0.14);
    cr.set_source_rgb(0.035, 0.036, 0.04);
    let _ = cr.fill_preserve();
    cr.set_source_rgba(0.0, 0.0, 0.0, 0.6);
    cr.set_line_width(1.5);
    let _ = cr.stroke();

    let mut caps = Vec::new();
    let mut knob = None;
    let mut screen = None;
    let mut idx = 0u32;
    for p in place(&g) {
        match p.kind {
            Gap => {}
            Knob => knob = Some((p.x + p.w / 2.0, p.y + p.h / 2.0, p.h * 0.5)),
            Screen => screen = Some((p.x, p.y, p.w, p.h)),
            Key(label, led_idx) => {
                let c = if l.effect == Effect::Custom {
                    let c = s.custom[led_idx as usize];
                    [c[0] as f64 / 255.0 * bright, c[1] as f64 / 255.0 * bright, c[2] as f64 / 255.0 * bright]
                } else {
                    led(&l, p.cu.0, p.cu.1, idx, t)
                };
                idx += 1;
                caps.push(Cap { x: p.x, y: p.y, w: p.w, h: p.h, led: c, label });
            }
        }
    }

    // Luz que se escapa por debajo de cada tecla (se dibuja antes, en la placa).
    cr.save().ok();
    rounded(cr, px, py, pw, ph, u * 0.14);
    cr.clip();
    for c in &caps {
        let lum = c.led[0].max(c.led[1]).max(c.led[2]);
        if lum < 0.02 {
            continue;
        }
        for (grow, a) in [(0.2, 0.18), (0.1, 0.35), (0.03, 0.7)] {
            let gpx = u * grow;
            rounded(cr, c.x - gpx, c.y - gpx, c.w + 2.0 * gpx, c.h + 2.0 * gpx, u * 0.12 + gpx);
            cr.set_source_rgba(c.led[0], c.led[1], c.led[2], a);
            let _ = cr.fill();
        }
    }
    cr.restore().ok();

    cr.select_font_face("Inter", cairo::FontSlant::Normal, cairo::FontWeight::Bold);
    for c in &caps {
        let lum = c.led[0].max(c.led[1]).max(c.led[2]);
        draw_cap(cr, c, u, if bright > 0.0 { lum } else { 0.0 });
    }
    if let Some((cx, cy, r)) = knob {
        draw_knob(cr, cx, cy, r, t);
    }
    if let Some((x, y, w, h)) = screen {
        draw_screen(cr, x, y, w, h, u, s.frames.get(s.frame_idx));
    }

    // Testigos de estado en el borde superior
    let lx = ox + cw - BEZEL_X * u - u * 1.55;
    for i in 0..3 {
        cr.arc(lx + i as f64 * u * 0.16, oy + BEZEL_TOP * u * 0.5, u * 0.035, 0.0, 2.0 * PI);
        cr.set_source_rgba(1.0, 1.0, 1.0, 0.12);
        let _ = cr.fill();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rows_have_real_widths() {
        for row in ROWS {
            let w: f64 = row.iter().map(|(_, w)| w).sum();
            assert!((w - WIDTH_U).abs() < 1e-9, "fila de {w} u");
        }
    }

    #[test]
    fn led_indexes_are_unique() {
        let k = keys();
        let mut leds: Vec<u8> = k.iter().map(|k| k.led).collect();
        leds.sort();
        leds.dedup();
        assert_eq!(leds.len(), k.len());
        assert_eq!(k.len(), 81);
    }

    #[test]
    fn screen_is_right_of_up_arrow() {
        let row = ROWS[4];
        let up = row.iter().position(|(k, _)| matches!(k, Key("↑", _))).unwrap();
        assert!(matches!(row[up + 1].0, Screen));
    }
}
