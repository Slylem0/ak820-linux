//! Pestaña Sistema: reloj, suspensión y estado de la conexión.

use std::rc::Rc;

use adw::prelude::*;
use ak820_core::{local_now, Keyboard, Presence, Sleep};

use crate::state::Ui;
use crate::worker;

fn sync_time(ui: &Rc<Ui>, quiet: bool) {
    let ui2 = ui.clone();
    worker::run(
        || {
            let now = local_now();
            Keyboard::open().and_then(|mut k| k.sync_time(now)).map(|_| now)
        },
        move |r| match r {
            Ok(t) if !quiet => ui2.toast(&format!("Hora sincronizada: {:02}:{:02}", t.hour, t.minute)),
            Ok(_) => {}
            Err(e) => ui2.toast(&e.to_string()),
        },
    );
}

pub fn page(ui: &Rc<Ui>) -> gtk::Widget {
    let page = adw::PreferencesPage::new();

    // Reloj
    let clock = adw::PreferencesGroup::builder()
        .title("Reloj de la pantalla")
        .description("El teclado no sabe la hora por sí mismo: la toma del computador.")
        .build();
    let now_row = adw::ActionRow::builder().title("Sincronizar ahora").subtitle("Usa la hora de este computador").build();
    let now_btn = gtk::Button::builder().label("Sincronizar").valign(gtk::Align::Center).build();
    now_row.add_suffix(&now_btn);
    clock.add(&now_row);
    let auto = adw::SwitchRow::builder()
        .title("Sincronizar al conectar")
        .subtitle("Cada vez que conectes el cable con esta app abierta")
        .active(true)
        .build();
    clock.add(&auto);
    page.add(&clock);

    // Energía
    let power = adw::PreferencesGroup::builder().title("Energía").build();
    let labels: Vec<&str> = Sleep::ALL.iter().map(|s| s.label()).collect();
    let sleep = adw::ComboRow::builder()
        .title("Apagar las luces tras inactividad")
        .model(&gtk::StringList::new(&labels))
        .selected(2)
        .build();
    let sleep_btn = gtk::Button::builder().label("Aplicar").valign(gtk::Align::Center).build();
    sleep.add_suffix(&sleep_btn);
    power.add(&sleep);
    page.add(&power);

    // Conexión
    let conn = adw::PreferencesGroup::builder().title("Conexión").build();
    let state_row = adw::ActionRow::builder().title("Estado").build();
    conn.add(&state_row);
    let tip = adw::ActionRow::builder()
        .title("¿El receptor 2.4G deja de escribir?")
        .subtitle(
            "Conéctalo directo al computador o con una extensión, lejos de hubs o docks USB 3, \
             que hacen ruido en 2.4 GHz. La regla de udev de este proyecto también le quita el ahorro de energía.",
        )
        .subtitle_lines(4)
        .build();
    conn.add(&tip);
    let udev = adw::ActionRow::builder()
        .title("Permisos")
        .subtitle("Sin la regla 70-ajazz-ak820.rules la app no puede hablar con el teclado")
        .build();
    conn.add(&udev);
    page.add(&conn);

    let buttons = [now_btn.clone(), sleep_btn.clone()];
    let refresh = {
        let state_row = state_row.clone();
        move |p: &Presence| {
            let wired = matches!(p, Presence::Wired { .. });
            state_row.set_subtitle(match p {
                Presence::Wired { .. } => "Conectado por cable USB",
                Presence::DongleOnly => "Solo por el receptor 2.4G: conecta el cable para configurarlo",
                Presence::Absent => "No conectado",
            });
            for b in &buttons {
                b.set_sensitive(wired);
            }
        }
    };
    refresh(&ui.shared.borrow().presence);
    {
        let ui2 = ui.clone();
        let auto = auto.clone();
        ui.on_presence.borrow_mut().push(Box::new(move |p| {
            refresh(p);
            if matches!(p, Presence::Wired { .. }) && auto.is_active() {
                sync_time(&ui2, false);
            }
        }));
    }
    {
        let ui2 = ui.clone();
        now_btn.connect_clicked(move |_| sync_time(&ui2, false));
    }
    {
        let ui2 = ui.clone();
        let sleep = sleep.clone();
        sleep_btn.connect_clicked(move |_| {
            let s = Sleep::ALL[sleep.selected() as usize];
            let ui3 = ui2.clone();
            worker::run(move || Keyboard::open().and_then(|mut k| k.set_sleep(s)), move |r| match r {
                Ok(()) => ui3.toast(&format!("Suspensión: {}", s.label())),
                Err(e) => ui3.toast(&e.to_string()),
            });
        });
    }

    page.upcast()
}
