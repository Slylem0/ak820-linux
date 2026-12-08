//! Pestaña Luces: el teclado dibujado arriba y los controles del efecto abajo.

use std::rc::Rc;

use adw::prelude::*;
use ak820_core::{Direction, Effect, Keyboard};
use gtk::gdk;

use crate::state::Ui;
use crate::{keyboard_view, worker};

pub fn page(ui: &Rc<Ui>) -> gtk::Widget {
    let root = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(0).build();

    let banner = adw::Banner::builder()
        .title("Las luces todavía no se han probado en tu teclado: si algo no cambia, avísalo en GitHub")
        .revealed(true)
        .build();
    root.append(&banner);

    let kb = keyboard_view::new(ui);
    kb.set_margin_start(24);
    kb.set_margin_end(24);
    kb.set_margin_top(12);
    kb.set_vexpand(true);
    root.append(&kb);
    root.append(&gtk::Label::builder().label("Vista aproximada del efecto").css_classes(["caption", "dim-label"]).build());

    let l0 = ui.shared.borrow().lighting;
    let names: Vec<&str> = Effect::ALL.iter().map(|e| e.label()).collect();
    let effect = gtk::DropDown::from_strings(&names);
    effect.set_selected(l0.effect.code() as u32);
    let color = gtk::ColorDialogButton::new(Some(gtk::ColorDialog::new()));
    color.set_rgba(&gdk::RGBA::new(l0.rgb[0] as f32 / 255.0, l0.rgb[1] as f32 / 255.0, l0.rgb[2] as f32 / 255.0, 1.0));
    let rainbow = gtk::Switch::builder().active(l0.rainbow).valign(gtk::Align::Center).build();
    let bright = gtk::Scale::with_range(gtk::Orientation::Horizontal, 0.0, 5.0, 1.0);
    bright.set_value(l0.brightness as f64);
    let speed = gtk::Scale::with_range(gtk::Orientation::Horizontal, 0.0, 5.0, 1.0);
    speed.set_value(l0.speed as f64);
    for s in [&bright, &speed] {
        s.set_hexpand(true);
        s.set_draw_value(true);
        s.set_digits(0);
        for m in 0..=5 {
            s.add_mark(m as f64, gtk::PositionType::Bottom, None);
        }
    }
    let dirs = [Direction::Left, Direction::Right, Direction::Up, Direction::Down];
    let direction = gtk::DropDown::from_strings(&dirs.map(|d| d.label()));
    direction.set_selected(dirs.iter().position(|d| *d == l0.direction).unwrap_or(1) as u32);

    let apply = gtk::Button::builder().label("Aplicar al teclado").css_classes(["suggested-action", "pill"]).build();

    let grid = gtk::Grid::builder()
        .column_spacing(18)
        .row_spacing(12)
        .margin_start(32)
        .margin_end(32)
        .margin_top(18)
        .margin_bottom(24)
        .halign(gtk::Align::Center)
        .build();
    let label = |t: &str| gtk::Label::builder().label(t).xalign(0.0).css_classes(["dim-label"]).build();
    grid.attach(&label("Efecto"), 0, 0, 1, 1);
    grid.attach(&effect, 0, 1, 1, 1);
    grid.attach(&label("Color"), 1, 0, 1, 1);
    let color_row = gtk::Box::builder().spacing(10).build();
    color_row.append(&color);
    color_row.append(&gtk::Label::new(Some("Arcoíris")));
    color_row.append(&rainbow);
    grid.attach(&color_row, 1, 1, 1, 1);
    grid.attach(&label("Dirección"), 2, 0, 1, 1);
    grid.attach(&direction, 2, 1, 1, 1);
    grid.attach(&label("Brillo"), 0, 2, 1, 1);
    grid.attach(&bright, 0, 3, 1, 1);
    grid.attach(&label("Velocidad"), 1, 2, 1, 1);
    grid.attach(&speed, 1, 3, 1, 1);
    apply.set_valign(gtk::Align::End);
    grid.attach(&apply, 2, 3, 1, 1);
    effect.set_size_request(220, -1);
    bright.set_size_request(220, -1);
    speed.set_size_request(220, -1);
    root.append(&grid);

    // Lee los controles y actualiza el estado (y la vista previa).
    let sync = {
        let ui = ui.clone();
        let (effect, color, rainbow, bright, speed, direction) =
            (effect.clone(), color.clone(), rainbow.clone(), bright.clone(), speed.clone(), direction.clone());
        Rc::new(move || {
            let e = Effect::ALL[effect.selected() as usize];
            let c = color.rgba();
            let mut s = ui.shared.borrow_mut();
            s.lighting.effect = e;
            s.lighting.rgb = [(c.red() * 255.0) as u8, (c.green() * 255.0) as u8, (c.blue() * 255.0) as u8];
            s.lighting.rainbow = rainbow.is_active();
            s.lighting.brightness = bright.value() as u8;
            s.lighting.speed = speed.value() as u8;
            let allowed = e.directions();
            direction.set_sensitive(!allowed.is_empty());
            speed.set_sensitive(e.uses_speed());
            s.lighting.direction = dirs[direction.selected() as usize];
        })
    };
    sync();
    {
        let f = sync.clone();
        effect.connect_selected_notify(move |_| f());
    }
    {
        let f = sync.clone();
        color.connect_rgba_notify(move |_| f());
    }
    {
        let f = sync.clone();
        rainbow.connect_active_notify(move |_| f());
    }
    for s in [&bright, &speed] {
        let f = sync.clone();
        s.connect_value_changed(move |_| f());
    }
    {
        let f = sync.clone();
        direction.connect_selected_notify(move |_| f());
    }

    {
        let ui2 = ui.clone();
        let refresh = {
            let apply = apply.clone();
            move |wired: bool| {
                apply.set_sensitive(wired);
                apply.set_tooltip_text(if wired { None } else { Some("Conecta el teclado por cable USB") });
            }
        };
        refresh(ui.wired());
        ui.on_presence.borrow_mut().push(Box::new(move |p| refresh(matches!(p, ak820_core::Presence::Wired { .. }))));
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
