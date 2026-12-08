//! Pestaña Luces: el teclado dibujado arriba y los controles del efecto abajo.

use std::f64::consts::PI;
use std::rc::Rc;
use std::time::Duration;

use adw::prelude::*;
use ak820_core::{ColorMode, Direction, Effect, Keyboard, Lighting};
use gtk::gdk;

use crate::patterns::{self, Pattern};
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

#[derive(Clone, Copy)]
enum Dot {
    Solid([u8; 3]),
    Rainbow { reversed: bool },
}

/// Botón redondo con un color o un arcoíris.
fn swatch(name: &str, dot: Dot) -> gtk::Button {
    let area = gtk::DrawingArea::builder().content_width(26).content_height(26).build();
    area.set_draw_func(move |_, cr, w, h| {
        let (cx, cy, r) = (w as f64 / 2.0, h as f64 / 2.0, w.min(h) as f64 / 2.0);
        match dot {
            Dot::Solid(c) => {
                cr.arc(cx, cy, r, 0.0, 2.0 * PI);
                cr.set_source_rgb(c[0] as f64 / 255.0, c[1] as f64 / 255.0, c[2] as f64 / 255.0);
                let _ = cr.fill();
            }
            Dot::Rainbow { reversed } => {
                let n = 36;
                for i in 0..n {
                    let a0 = i as f64 / n as f64 * 2.0 * PI;
                    let a1 = (i + 1) as f64 / n as f64 * 2.0 * PI + 0.02;
                    let hue = i as f64 * 360.0 / n as f64;
                    let c = keyboard_view::hsv(if reversed { -hue } else { hue }, 0.85, 1.0);
                    cr.move_to(cx, cy);
                    cr.arc(cx, cy, r, a0, a1);
                    cr.close_path();
                    cr.set_source_rgb(c[0], c[1], c[2]);
                    let _ = cr.fill();
                }
                // Flecha que indica el sentido del giro.
                cr.arc(cx, cy, r * 0.45, 0.0, 2.0 * PI);
                cr.set_source_rgba(0.08, 0.08, 0.1, 0.9);
                let _ = cr.fill();
                cr.set_source_rgb(1.0, 1.0, 1.0);
                cr.set_line_width(1.4);
                let (a0, a1) = (-PI * 0.9, PI * 0.4);
                cr.arc(cx, cy, r * 0.25, a0, a1);
                let _ = cr.stroke();
                let a = if reversed { a0 } else { a1 };
                let (tx, ty) = (cx + a.cos() * r * 0.25, cy + a.sin() * r * 0.25);
                cr.arc(tx, ty, 1.6, 0.0, 2.0 * PI);
                let _ = cr.fill();
            }
        }
        cr.arc(cx, cy, r - 0.5, 0.0, 2.0 * PI);
        cr.set_source_rgba(0.0, 0.0, 0.0, 0.25);
        cr.set_line_width(1.0);
        let _ = cr.stroke();
    });
    gtk::Button::builder().child(&area).tooltip_text(name).css_classes(["swatch", "flat", "circular"]).build()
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

fn hex(c: [u8; 3]) -> String {
    format!("#{:02X}{:02X}{:02X}", c[0], c[1], c[2])
}

pub fn page(ui: &Rc<Ui>) -> gtk::Widget {
    let root = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(0).build();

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

    // AK820_EFFECT=custom abre la pestaña con ese efecto (útil para capturas).
    if let Ok(name) = std::env::var("AK820_EFFECT") {
        if let Some(e) = Effect::ALL.into_iter().find(|e| format!("{e:?}").eq_ignore_ascii_case(&name)) {
            ui.shared.borrow_mut().lighting.effect = e;
        }
    }
    let l0 = ui.shared.borrow().lighting;

    // Efectos: una ficha por efecto
    let effects = gtk::FlowBox::builder()
        .selection_mode(gtk::SelectionMode::None)
        .homogeneous(true)
        .min_children_per_line(2)
        .max_children_per_line(11)
        .column_spacing(6)
        .row_spacing(6)
        .build();
    let mut effect_buttons: Vec<gtk::ToggleButton> = Vec::new();
    for e in Effect::ALL {
        let b = gtk::ToggleButton::builder().label(e.label()).css_classes(["effect-chip"]).active(e == l0.effect).build();
        if e == Effect::Custom {
            b.add_css_class("effect-custom");
            b.set_tooltip_text(Some("Pinta cada tecla de un color"));
        }
        if let Some(first) = effect_buttons.first() {
            b.set_group(Some(first));
        }
        effects.append(&b);
        effect_buttons.push(b);
    }
    body.append(&card("Efecto", &effects));

    // Por tecla: plantillas (solo se ve en ese modo)
    let templates = gtk::FlowBox::builder()
        .selection_mode(gtk::SelectionMode::None)
        .homogeneous(true)
        .min_children_per_line(2)
        .max_children_per_line(10)
        .column_spacing(6)
        .row_spacing(6)
        .build();
    let mut template_buttons = Vec::new();
    for p in Pattern::ALL {
        let b = gtk::Button::builder().label(p.label()).css_classes(["effect-chip"]).build();
        templates.append(&b);
        template_buttons.push((p, b));
    }
    let custom_hint = gtk::Label::builder()
        .label("Elige un color abajo y haz clic o arrastra sobre las teclas para pintarlas. Las plantillas pintan todo de una vez.")
        .xalign(0.0)
        .wrap(true)
        .css_classes(["dim-label"])
        .build();
    let custom_box = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(10).build();
    custom_box.append(&custom_hint);
    custom_box.append(&templates);
    let custom_card = card("Por tecla · plantillas", &custom_box);
    let custom_rev = gtk::Revealer::builder().child(&custom_card).transition_type(gtk::RevealerTransitionType::SlideDown).build();
    body.append(&custom_rev);

    // Color + brillo
    let swatches = gtk::FlowBox::builder()
        .selection_mode(gtk::SelectionMode::None)
        .min_children_per_line(4)
        .max_children_per_line(12)
        .column_spacing(2)
        .row_spacing(2)
        .build();
    let rainbow_btn = swatch("Arcoíris", Dot::Rainbow { reversed: false });
    let reverse_btn = swatch("Arcoíris invertido", Dot::Rainbow { reversed: true });
    swatches.append(&rainbow_btn);
    swatches.append(&reverse_btn);
    let preset_btns: Vec<(gtk::Button, [u8; 3])> = PRESETS
        .iter()
        .map(|(n, c)| {
            let b = swatch(n, Dot::Solid(*c));
            swatches.append(&b);
            (b, *c)
        })
        .collect();
    let custom = gtk::ColorDialogButton::new(Some(gtk::ColorDialog::builder().with_alpha(false).title("Color personalizado").build()));
    custom.set_tooltip_text(Some("Color personalizado"));
    custom.set_valign(gtk::Align::Center);
    custom.set_rgba(&rgba(l0.rgb));
    swatches.append(&custom);
    let color_info = gtk::Label::builder().xalign(0.0).css_classes(["monospace", "dim-label"]).build();
    let (bright_row, bright, bright_val) = slider_row("Brillo", "display-brightness-symbolic");
    bright.set_value(l0.brightness as f64);
    let color_box = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(10).build();
    color_box.append(&swatches);
    color_box.append(&color_info);
    let color_card = card("Color", &color_box);
    color_card.set_hexpand(true);
    let color_title = color_card.first_child().and_downcast::<gtk::Label>().unwrap();

    // Movimiento: brillo, velocidad, dirección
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
    move_box.append(&bright_row);
    move_box.append(&speed_row);
    move_box.append(&dir_row);
    let apply = gtk::Button::builder()
        .label("Aplicar al teclado")
        .css_classes(["suggested-action", "pill", "apply-big"])
        .vexpand(true)
        .valign(gtk::Align::End)
        .build();
    move_box.append(&apply);
    let move_card = card("Ajustes", &move_box);
    move_card.set_hexpand(true);

    let row = gtk::Box::builder().spacing(18).homogeneous(true).build();
    row.append(&color_card);
    row.append(&move_card);
    body.append(&row);

    let scroll = gtk::ScrolledWindow::builder().hscrollbar_policy(gtk::PolicyType::Never).vexpand(true).child(&body).build();
    root.append(&scroll);

    // Refresca la interfaz a partir del estado.
    let refresh: Rc<dyn Fn()> = {
        let ui = ui.clone();
        let (caption, color_info, bright_val, speed_val, speed) =
            (caption.clone(), color_info.clone(), bright_val.clone(), speed_val.clone(), speed.clone());
        let (rainbow_btn, reverse_btn, preset_btns, dir_buttons) =
            (rainbow_btn.clone(), reverse_btn.clone(), preset_btns.clone(), dir_buttons.clone());
        let (custom_rev, color_card, color_title) = (custom_rev.clone(), color_card.clone(), color_title.clone());
        Rc::new(move || {
            // Copia y suelta el estado antes de tocar widgets: `set_active` dispara
            // señales que vuelven a escribirlo (antes esto abortaba la app).
            let (l, brush) = {
                let s = ui.shared.borrow();
                (s.lighting, s.brush)
            };
            let per_key = l.effect == Effect::Custom;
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
            custom_rev.set_visible(per_key);
            custom_rev.set_reveal_child(per_key);
            color_card.set_sensitive(per_key || l.effect.uses_color());
            color_title.set_label(if per_key { "Pincel" } else { "Color" });
            rainbow_btn.set_visible(!per_key);
            reverse_btn.set_visible(!per_key);

            let mark = |b: &gtk::Button, on: bool| if on { b.add_css_class("selected") } else { b.remove_css_class("selected") };
            let current = if per_key { brush } else { l.rgb };
            let solid = per_key || l.color_mode == ColorMode::Fixed;
            mark(&rainbow_btn, !per_key && l.color_mode == ColorMode::Rainbow);
            mark(&reverse_btn, !per_key && l.color_mode == ColorMode::RainbowReversed);
            for (b, c) in &preset_btns {
                mark(b, solid && *c == current);
            }
            color_info.set_label(&if per_key {
                format!("Pincel {}", hex(brush))
            } else if !l.effect.uses_color() {
                "Este efecto usa sus propios colores".to_string()
            } else if solid {
                hex(l.rgb)
            } else {
                l.color_mode.label().to_string()
            });
            let mut c = format!("Vista previa · {}", l.effect.label());
            if !allowed.is_empty() {
                c += &format!(" hacia {}", l.direction.label().to_lowercase());
            }
            if per_key {
                c = "Por tecla · haz clic o arrastra para pintar".to_string();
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
    // Elegir un color: en «Por tecla» es el pincel; en los demás, el color del efecto.
    let pick: Rc<dyn Fn([u8; 3])> = {
        let (ui, edit, refresh) = (ui.clone(), edit.clone(), refresh.clone());
        Rc::new(move |c: [u8; 3]| {
            if ui.shared.borrow().lighting.effect == Effect::Custom {
                ui.shared.borrow_mut().brush = c;
                refresh();
            } else {
                edit(&|l| {
                    l.color_mode = ColorMode::Fixed;
                    l.rgb = c;
                });
            }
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
    for (p, b) in &template_buttons {
        let (p, ui, refresh) = (*p, ui.clone(), refresh.clone());
        b.connect_clicked(move |_| {
            let mut s = ui.shared.borrow_mut();
            s.custom = patterns::apply(p, s.brush);
            s.custom_dirty = true;
            drop(s);
            refresh();
        });
    }
    {
        let edit = edit.clone();
        rainbow_btn.connect_clicked(move |_| edit(&|l| l.color_mode = ColorMode::Rainbow));
    }
    {
        let edit = edit.clone();
        reverse_btn.connect_clicked(move |_| edit(&|l| l.color_mode = ColorMode::RainbowReversed));
    }
    for (b, c) in &preset_btns {
        let (pick, c, custom) = (pick.clone(), *c, custom.clone());
        b.connect_clicked(move |_| {
            pick(c);
            custom.set_rgba(&rgba(c));
        });
    }
    {
        let (pick, ui) = (pick.clone(), ui.clone());
        custom.connect_rgba_notify(move |c| {
            let v = c.rgba();
            let rgb = [(v.red() * 255.0).round() as u8, (v.green() * 255.0).round() as u8, (v.blue() * 255.0).round() as u8];
            // Si el cambio viene de un botón de color ya está aplicado.
            let s = ui.shared.borrow();
            let cur = if s.lighting.effect == Effect::Custom { s.brush } else { s.lighting.rgb };
            drop(s);
            if cur != rgb {
                pick(rgb);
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

    // Guarda el dibujo por tecla en disco cuando cambia.
    {
        let ui = ui.clone();
        gtk::glib::timeout_add_local(Duration::from_secs(2), move || {
            let mut s = ui.shared.borrow_mut();
            if s.custom_dirty {
                s.custom_dirty = false;
                patterns::save(&s.custom);
            }
            gtk::glib::ControlFlow::Continue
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
            let (l, bank) = {
                let s = ui2.shared.borrow();
                (s.lighting, s.custom)
            };
            b.set_sensitive(false);
            let ui3 = ui2.clone();
            let b2 = b.clone();
            worker::run(
                move || {
                    Keyboard::open().and_then(|mut k| {
                        if l.effect == Effect::Custom {
                            k.set_custom(&bank, l.brightness)
                        } else {
                            k.set_lighting(&l)
                        }
                    })
                },
                move |r| {
                    b2.set_sensitive(ui3.wired());
                    match r {
                        Ok(()) => ui3.toast(&format!("Luces: {}", l.effect.label())),
                        Err(e) => ui3.toast(&e.to_string()),
                    }
                },
            );
        });
    }

    root.upcast()
}
