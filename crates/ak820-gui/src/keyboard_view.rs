//! Dibujo del AK820 Pro (distribución real: perilla arriba a la derecha,
//! pantalla abajo a la derecha junto a la flecha ↑) con una simulación de las luces.

use std::f64::consts::PI;
use std::rc::Rc;
use std::time::Instant;

use ak820_core::{Direction, Effect, Lighting};
use gtk::cairo;
use gtk::prelude::*;

use crate::state::Ui;

#[derive(Clone, Copy)]
enum Kind {
    Key(&'static str),
    Gap,
    Knob,
    Screen,
}
use Kind::*;

/// Filas en unidades de tecla (u). Ancho total: 16,25 u.
const ROWS: [&[(Kind, f64)]; 6] = [
    &[(Key("Esc"), 1.0), (Gap, 0.5), (Key("F1"), 1.0), (Key("F2"), 1.0), (Key("F3"), 1.0), (Key("F4"), 1.0), (Gap, 0.25),
      (Key("F5"), 1.0), (Key("F6"), 1.0), (Key("F7"), 1.0), (Key("F8"), 1.0), (Gap, 0.25), (Key("F9"), 1.0), (Key("F10"), 1.0),
      (Key("F11"), 1.0), (Key("F12"), 1.0), (Key("Delete"), 1.0), (Gap, 0.25), (Knob, 1.0)],
    &[(Key("`"), 1.0), (Key("1"), 1.0), (Key("2"), 1.0), (Key("3"), 1.0), (Key("4"), 1.0), (Key("5"), 1.0), (Key("6"), 1.0),
      (Key("7"), 1.0), (Key("8"), 1.0), (Key("9"), 1.0), (Key("0"), 1.0), (Key("-"), 1.0), (Key("="), 1.0), (Key("Backspace"), 2.0),
      (Gap, 0.25), (Key("Home"), 1.0)],
    &[(Key("Tab"), 1.5), (Key("Q"), 1.0), (Key("W"), 1.0), (Key("E"), 1.0), (Key("R"), 1.0), (Key("T"), 1.0), (Key("Y"), 1.0),
      (Key("U"), 1.0), (Key("I"), 1.0), (Key("O"), 1.0), (Key("P"), 1.0), (Key("["), 1.0), (Key("]"), 1.0), (Key("\\"), 1.5),
      (Gap, 0.25), (Key("PgUp"), 1.0)],
    &[(Key("Caps Lock"), 1.75), (Key("A"), 1.0), (Key("S"), 1.0), (Key("D"), 1.0), (Key("F"), 1.0), (Key("G"), 1.0), (Key("H"), 1.0),
      (Key("J"), 1.0), (Key("K"), 1.0), (Key("L"), 1.0), (Key(";"), 1.0), (Key("'"), 1.0), (Key("Enter"), 2.25), (Gap, 0.25),
      (Key("PgDn"), 1.0)],
    &[(Key("Shift"), 2.25), (Key("Z"), 1.0), (Key("X"), 1.0), (Key("C"), 1.0), (Key("V"), 1.0), (Key("B"), 1.0), (Key("N"), 1.0),
      (Key("M"), 1.0), (Key(","), 1.0), (Key("."), 1.0), (Key("/"), 1.0), (Key("Shift"), 1.75), (Gap, 0.25), (Key("↑"), 1.0),
      (Screen, 1.0)],
    &[(Key("Ctrl"), 1.25), (Key("Win"), 1.25), (Key("Alt"), 1.25), (Key(""), 6.25), (Key("Alt"), 1.0), (Key("Fn"), 1.0),
      (Key("Ctrl"), 1.0), (Gap, 0.25), (Key("←"), 1.0), (Key("↓"), 1.0), (Key("→"), 1.0)],
];
const WIDTH_U: f64 = 16.25;
const HEIGHT_U: f64 = 6.0;

fn hsv(h: f64, s: f64, v: f64) -> [f64; 3] {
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
    };
    let base = if l.rainbow || l.effect == Effect::Spectrum {
        hsv(hue, 0.85, 1.0)
    } else {
        [l.rgb[0] as f64 / 255.0, l.rgb[1] as f64 / 255.0, l.rgb[2] as f64 / 255.0]
    };
    let b = k * l.brightness.min(5) as f64 / 5.0;
    [base[0] * b, base[1] * b, base[2] * b]
}

fn rounded(cr: &cairo::Context, x: f64, y: f64, w: f64, h: f64, r: f64) {
    cr.new_sub_path();
    cr.arc(x + w - r, y + r, r, -PI / 2.0, 0.0);
    cr.arc(x + w - r, y + h - r, r, 0.0, PI / 2.0);
    cr.arc(x + r, y + h - r, r, PI / 2.0, PI);
    cr.arc(x + r, y + r, r, PI, 1.5 * PI);
    cr.close_path();
}

pub fn new(ui: &Rc<Ui>) -> gtk::DrawingArea {
    let area = gtk::DrawingArea::builder().hexpand(true).content_height(330).css_classes(["keyboard-area"]).build();
    let start = Instant::now();
    let ui = ui.clone();
    area.set_draw_func(move |_, cr, w, h| {
        let t = start.elapsed().as_secs_f64();
        let s = ui.shared.borrow();
        let l = s.lighting;
        let pad = 18.0;
        let u = ((w as f64 - 2.0 * pad) / WIDTH_U).min((h as f64 - 2.0 * pad) / HEIGHT_U).max(8.0);
        let kw = WIDTH_U * u + 2.0 * pad;
        let kh = HEIGHT_U * u + 2.0 * pad;
        let ox = (w as f64 - kw) / 2.0;
        let oy = (h as f64 - kh) / 2.0;

        // Carcasa
        rounded(cr, ox, oy, kw, kh, u * 0.35);
        cr.set_source_rgb(0.11, 0.11, 0.13);
        let _ = cr.fill_preserve();
        cr.set_source_rgba(1.0, 1.0, 1.0, 0.08);
        cr.set_line_width(1.0);
        let _ = cr.stroke();

        let gap = (u * 0.09).max(2.0);
        let mut idx = 0u32;
        cr.select_font_face("Inter", cairo::FontSlant::Normal, cairo::FontWeight::Bold);
        for (ri, row) in ROWS.iter().enumerate() {
            let mut x = 0.0;
            for (kind, wu) in row.iter() {
                let kx = ox + pad + x * u + gap / 2.0;
                let ky = oy + pad + ri as f64 * u + gap / 2.0;
                let (kw, kh) = (wu * u - gap, u - gap);
                match kind {
                    Gap => {}
                    Knob => {
                        let (cx, cy, r) = (kx + kw / 2.0, ky + kh / 2.0, kh / 2.0);
                        let g = cairo::RadialGradient::new(cx - r * 0.3, cy - r * 0.35, r * 0.1, cx, cy, r);
                        g.add_color_stop_rgb(0.0, 0.42, 0.42, 0.46);
                        g.add_color_stop_rgb(1.0, 0.09, 0.09, 0.1);
                        cr.arc(cx, cy, r, 0.0, 2.0 * PI);
                        let _ = cr.set_source(&g);
                        let _ = cr.fill();
                    }
                    Screen => {
                        rounded(cr, kx, ky, kw, kh, 3.0);
                        cr.set_source_rgb(0.0, 0.0, 0.0);
                        let _ = cr.fill();
                        if let Some(img) = s.frames.get(s.frame_idx) {
                            let mut data = Vec::with_capacity((img.width() * img.height() * 4) as usize);
                            for p in img.pixels() {
                                data.extend_from_slice(&[p[2], p[1], p[0], 255]);
                            }
                            let (iw, ih) = (img.width() as i32, img.height() as i32);
                            if let Ok(surf) = cairo::ImageSurface::create_for_data(data, cairo::Format::Rgb24, iw, ih, iw * 4) {
                                let inset = 2.0;
                                let side = kh - inset * 2.0;
                                cr.save().ok();
                                cr.translate(kx + (kw - side) / 2.0, ky + inset);
                                cr.scale(side / iw as f64, side / ih as f64);
                                let _ = cr.set_source_surface(&surf, 0.0, 0.0);
                                let _ = cr.paint();
                                cr.restore().ok();
                            }
                        }
                    }
                    Key(label) => {
                        let c = led(&l, x + wu / 2.0, ri as f64 + 0.5, idx, t);
                        idx += 1;
                        // Tecla oscura con el LED mezclado encima.
                        rounded(cr, kx, ky, kw, kh, u * 0.12);
                        cr.set_source_rgb(0.17 + c[0] * 0.55, 0.17 + c[1] * 0.55, 0.19 + c[2] * 0.55);
                        let _ = cr.fill_preserve();
                        cr.set_source_rgba(c[0], c[1], c[2], 0.9);
                        cr.set_line_width(1.2);
                        let _ = cr.stroke();
                        if !label.is_empty() {
                            cr.set_source_rgba(1.0, 1.0, 1.0, 0.85);
                            cr.set_font_size((u * 0.2).max(7.0));
                            cr.move_to(kx + u * 0.12, ky + u * 0.3);
                            let _ = cr.show_text(label);
                        }
                    }
                }
                x += wu;
            }
        }
    });
    area.add_tick_callback(|a, _| {
        a.queue_draw();
        gtk::glib::ControlFlow::Continue
    });
    area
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
    fn screen_is_right_of_up_arrow() {
        let row = ROWS[4];
        let up = row.iter().position(|(k, _)| matches!(k, Key("↑"))).unwrap();
        assert!(matches!(row[up + 1].0, Screen));
    }
}
