//! Pestaña Luces: el teclado dibujado arriba y los controles del efecto abajo.

use std::f64::consts::PI;
use std::rc::Rc;

use adw::prelude::*;
use ak820_core::{Direction, Effect, Keyboard, Lighting};
use gtk::gdk;

use crate::state::Ui;
use crate::{keyboard_view, worker};

/// Colores rápidos.
const PRESETS: [(&str, [u8; 3]); 9] = [
    ("Rojo", [255, 40, 40]),
    ("Naranja", [255, 143, 87]),
    ("Amarillo", [255, 214, 10]),
    ("Verde", [40, 230, 90]),
    ("Cian", [20, 220, 230]),
    ("Azul", [40, 90, 255]),
    ("Morado", [150, 60, 255]),
    ("Rosa", [255, 70, 180]),
    ("Blanco", [255, 255, 255]),
];

const DIRS: [(Direction, &str); 4] = [
    (Direction::Left, "go-previous-symbolic"),
    (Direction::Up, "go-up-symbolic"),
    (Direction::Down, "go-down-symbolic"),
    (Direction::Right, "go-next-symbolic"),
];

fn card(title: &str, child: &impl IsA<gtk::Widget>) -> gtk::Box {
    let b = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(12).css_classes(["card", "lights-card"]).build();
    b.append(&gtk::Label::builder().label(title).xalign(0.0).css_classes(["heading"]).build());
    b.append(child);
    b
}

fn slider_row(title: &str, icon: &str) -> (gtk::Box, gtk::Scale, gtk::Label) {
    let scale = gtk::Scale::with_range(gtk::Orientation::Horizontal, 0.0, 5.0, 1.0);
    scale.set_hexpand(true);
    scale.set_draw_value(false);
    scale.set_round_digits(0);
    for m in 0..=5 {
        scale.add_mark(m as f64, gtk::PositionType::Bottom, None);
    }
    let value = gtk::Label::builder().width_chars(2).xalign(1.0).css_classes(["numeric", "dim-label"]).build();
    let head = gtk::Box::builder().spacing(8).build();
    head.append(&gtk::Image::from_icon_name(icon));
    head.append(&gtk::Label::builder().label(title).xalign(0.0).hexpand(true).build());
    head.append(&value);
    let col = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(2).build();
    col.append(&head);
    col.append(&scale);
    (col, scale, value)
}

/// Botón redondo con un color (o el arcoíris si `rgb` es None).
fn swatch(name: &str, rgb: Option<[u8; 3]>) -> gtk::Button {
    let dot = gtk::DrawingArea::builder().content_width(26).content_height(26).build();
    dot.set_draw_func(move |_, cr, w, h| {
        let (cx, cy, r) = (w as f64 / 2.0, h as f64 / 2.0, w.min(h) as f64 / 2.0);
        match rgb {
            Some(c) => {
                cr.arc(cx, cy, r, 0.0, 2.0 * PI);
                cr.set_source_rgb(c[0] as f64 / 255.0, c[1] as f64 / 255.0, c[2] as f64 / 255.0);
                let _ = cr.fill();
            }
            None => {
                let n = 36;
                for i in 0..n {
                    let a0 = i as f64 / n as f64 * 2.0 * PI;
                    let a1 = (i + 1) as f64 / n as f64 * 2.0 * PI + 0.02;
                    let c = keyboard_view::hsv(i as f64 * 360.0 / n as f64, 0.85, 1.0);
                    cr.move_to(cx, cy);
                    cr.arc(cx, cy, r, a0, a1);
                    cr.close_path();
                    cr.set_source_rgb(c[0], c[1], c[2]);
                    let _ = cr.fill();
                }
            }
        }
        cr.arc(cx, cy, r - 0.5, 0.0, 2.0 * PI);
        cr.set_source_rgba(0.0, 0.0, 0.0, 0.25);
        cr.set_line_width(1.0);
        let _ = cr.stroke();
    });
    gtk::Button::builder().child(&dot).tooltip_text(name).css_classes(["swatch", "flat", "circular"]).build()
}

/// Si la dirección guardada no vale para el efecto, usa la primera que sí.
fn fix_dir(l: &mut Lighting) {
    let allowed = l.effect.directions();
    if !allowed.is_empty() && !allowed.contains(&l.direction) {
        l.direction = allowed[0];
    }
}

fn rgba(c: [u8; 3]) -> gdk::RGBA {
    gdk::RGBA::new(c[0] as f32 / 255.0, c[1] as f32 / 255.0, c[2] as f32 / 255.0, 1.0)
}

pub fn page(ui: &Rc<Ui>) -> gtk::Widget {
    let root = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(0).build();

    let banner = adw::Banner::builder()
        .title("Las luces todavía no se han probado en tu teclado: si algo no cambia, avísalo en GitHub")
        .revealed(true)
        .build();
    root.append(&banner);

    let body = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(18)
        .margin_start(28)
        .margin_end(28)
        .margin_bottom(24)
        .build();

    // Escenario del teclado
    let stage = gtk::Box::builder().orientation(gtk::Orientation::Vertical).css_classes(["kb-stage"]).margin_top(14).build();
    let kb = keyboard_view::new(ui);
    kb.set_vexpand(true);
    stage.append(&kb);
    let caption = gtk::Label::builder().css_classes(["caption", "dim-label"]).margin_bottom(10).build();
    stage.append(&caption);
    body.append(&stage);

    let l0 = ui.shared.borrow().lighting;

    // Efectos: una ficha por efecto
    let effects = gtk::FlowBox::builder()
        .selection_mode(gtk::SelectionMode::None)
        .homogeneous(true)
        .min_children_per_line(2)
        .max_children_per_line(10)
        .column_spacing(6)
        .row_spacing(6)
        .build();
    let mut effect_buttons: Vec<gtk::ToggleButton> = Vec::new();
    for e in Effect::ALL {
        let b = gtk::ToggleButton::builder().label(e.label()).css_classes(["effect-chip"]).active(e == l0.effect).build();
        if let Some(first) = effect_buttons.first() {
            b.set_group(Some(first));
        }
        effects.append(&b);
        effect_buttons.push(b);
    }
    body.append(&card("Efecto", &effects));

    // Color + brillo
    let swatches = gtk::FlowBox::builder()
        .selection_mode(gtk::SelectionMode::None)
        .min_children_per_line(4)
        .max_children_per_line(11)
        .column_spacing(2)
        .row_spacing(2)
        .build();
    let rainbow_btn = swatch("Arcoíris", None);
    swatches.append(&rainbow_btn);
    let preset_btns: Vec<(gtk::Button, [u8; 3])> = PRESETS
        .iter()
        .map(|(n, c)| {
            let b = swatch(n, Some(*c));
            swatches.append(&b);
            (b, *c)
        })
        .collect();
    let custom = gtk::ColorDialogButton::new(Some(gtk::ColorDialog::builder().with_alpha(false).title("Color personalizado").build()));
    custom.set_tooltip_text(Some("Color personalizado"));
    custom.set_valign(gtk::Align::Center);
    custom.set_rgba(&rgba(l0.rgb));
    swatches.append(&custom);
    let hex = gtk::Label::builder().xalign(0.0).css_classes(["monospace", "dim-label"]).build();
    let (bright_row, bright, bright_val) = slider_row("Brillo", "display-brightness-symbolic");
    bright.set_value(l0.brightness as f64);
    let color_box = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(10).build();
    color_box.append(&swatches);
    color_box.append(&hex);
    color_box.append(&bright_row);
    let color_card = card("Color", &color_box);
    color_card.set_hexpand(true);

    // Movimiento: velocidad + dirección
    let (speed_row, speed, speed_val) = slider_row("Velocidad", "media-seek-forward-symbolic");
    speed.set_value(l0.speed as f64);
    let dir_box = gtk::Box::builder().css_classes(["linked"]).halign(gtk::Align::Start).build();
    let mut dir_buttons: Vec<gtk::ToggleButton> = Vec::new();
    for (d, icon) in DIRS {
        let b = gtk::ToggleButton::builder().icon_name(icon).tooltip_text(d.label()).active(d == l0.direction).build();
        if let Some(first) = dir_buttons.first() {
            b.set_group(Some(first));
        }
        dir_box.append(&b);
        dir_buttons.push(b);
    }
    let dir_row = gtk::Box::builder().spacing(8).build();
    dir_row.append(&gtk::Image::from_icon_name("view-refresh-symbolic"));
    dir_row.append(&gtk::Label::builder().label("Dirección").xalign(0.0).hexpand(true).build());
    dir_row.append(&dir_box);
    let move_box = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(14).build();
    move_box.append(&speed_row);
    move_box.append(&dir_row);
    let move_card = card("Movimiento", &move_box);
    move_card.set_hexpand(true);

    let apply = gtk::Button::builder().label("Aplicar al teclado").css_classes(["suggested-action", "pill", "apply-big"]).vexpand(true).valign(gtk::Align::End).build();
    move_box.append(&apply);
    let row = gtk::Box::builder().spacing(18).homogeneous(true).build();
    row.append(&color_card);
    row.append(&move_card);
    body.append(&row);

    let scroll = gtk::ScrolledWindow::builder().hscrollbar_policy(gtk::PolicyType::Never).vexpand(true).child(&body).build();
    root.append(&scroll);

    // Refresca la interfaz a partir del estado.
    let refresh: Rc<dyn Fn()> = {
        let ui = ui.clone();
        let (caption, hex, bright_val, speed_val, speed) = (caption.clone(), hex.clone(), bright_val.clone(), speed_val.clone(), speed.clone());
        let (rainbow_btn, preset_btns, dir_buttons) = (rainbow_btn.clone(), preset_btns.clone(), dir_buttons.clone());
        Rc::new(move || {
            let l: Lighting = ui.shared.borrow().lighting;
            let allowed = l.effect.directions();
            for ((d, _), b) in DIRS.iter().zip(&dir_buttons) {
                b.set_sensitive(allowed.contains(d));
                if *d == l.direction && !allowed.is_empty() && !b.is_active() {
                    b.set_active(true);
                }
            }
            speed.set_sensitive(l.effect.uses_speed());
            bright_val.set_label(&l.brightness.to_string());
            speed_val.set_label(&l.speed.to_string());
            let mark = |b: &gtk::Button, on: bool| if on { b.add_css_class("selected") } else { b.remove_css_class("selected") };
            mark(&rainbow_btn, l.rainbow);
            for (b, c) in &preset_btns {
                mark(b, !l.rainbow && *c == l.rgb);
            }
            hex.set_label(&if l.rainbow { "Arcoíris (recorre todos los colores)".to_string() } else { format!("#{:02X}{:02X}{:02X}", l.rgb[0], l.rgb[1], l.rgb[2]) });
            let mut c = format!("Vista previa · {}", l.effect.label());
            if !allowed.is_empty() {
                c += &format!(" hacia {}", l.direction.label().to_lowercase());
            }
            caption.set_label(&c);
        })
    };
    let edit: Rc<dyn Fn(&dyn Fn(&mut Lighting))> = {
        let ui = ui.clone();
        let refresh = refresh.clone();
        Rc::new(move |f: &dyn Fn(&mut Lighting)| {
            f(&mut ui.shared.borrow_mut().lighting);
            refresh();
        })
    };
    refresh();

    for (e, b) in Effect::ALL.iter().zip(&effect_buttons) {
        let (e, edit) = (*e, edit.clone());
        b.connect_toggled(move |b| {
            if b.is_active() {
                edit(&|l| {
                    l.effect = e;
                    fix_dir(l);
                });
            }
        });
    }
    {
        let edit = edit.clone();
        rainbow_btn.connect_clicked(move |_| edit(&|l| l.rainbow = true));
    }
    for (b, c) in &preset_btns {
        let (edit, c, custom) = (edit.clone(), *c, custom.clone());
        b.connect_clicked(move |_| {
            edit(&|l| {
                l.rainbow = false;
                l.rgb = c;
            });
            custom.set_rgba(&rgba(c));
        });
    }
    {
        let (edit, ui) = (edit.clone(), ui.clone());
        custom.connect_rgba_notify(move |c| {
            let v = c.rgba();
            let rgb = [(v.red() * 255.0).round() as u8, (v.green() * 255.0).round() as u8, (v.blue() * 255.0).round() as u8];
            // Si el cambio viene de un botón de color ya está aplicado.
            if ui.shared.borrow().lighting.rgb != rgb {
                edit(&|l| {
                    l.rainbow = false;
                    l.rgb = rgb;
                });
            }
        });
    }
    {
        let edit = edit.clone();
        bright.connect_value_changed(move |s| {
            let v = s.value().round() as u8;
            edit(&|l| l.brightness = v);
        });
    }
    {
        let edit = edit.clone();
        speed.connect_value_changed(move |s| {
            let v = s.value().round() as u8;
            edit(&|l| l.speed = v);
        });
    }
    for ((d, _), b) in DIRS.iter().zip(&dir_buttons) {
        let (d, edit) = (*d, edit.clone());
        b.connect_toggled(move |b| {
            if b.is_active() {
                edit(&|l| l.direction = d);
            }
        });
    }

    {
        let ui2 = ui.clone();
        let set_wired = {
            let apply = apply.clone();
            move |wired: bool| {
                apply.set_sensitive(wired);
                apply.set_tooltip_text(if wired { None } else { Some("Conecta el teclado por cable USB") });
            }
        };
        set_wired(ui.wired());
        ui.on_presence.borrow_mut().push(Box::new(move |p| set_wired(matches!(p, ak820_core::Presence::Wired { .. }))));
        apply.connect_clicked(move |b| {
            let l = ui2.shared.borrow().lighting;
            b.set_sensitive(false);
            let ui3 = ui2.clone();
            let b2 = b.clone();
            worker::run(move || Keyboard::open().and_then(|mut k| k.set_lighting(&l)), move |r| {
                b2.set_sensitive(ui3.wired());
                match r {
                    Ok(()) => ui3.toast(&format!("Luces: {}", l.effect.label())),
                    Err(e) => ui3.toast(&e.to_string()),
                }
            });
        });
    }

    root.upcast()
}
