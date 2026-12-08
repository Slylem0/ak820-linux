mod gallery;
mod keyboard_view;
mod lights;
mod patterns;
mod screen;
mod state;
mod system;
mod worker;

use std::cell::RefCell;
use std::rc::Rc;

use adw::prelude::*;
use ak820_core::Presence;
use gtk::{gdk, glib};

use state::{Shared, Ui};

const APP_ID: &str = "io.github.slylem0.AK820";

const CSS: &str = r#"
.screen-frame { background: #000; border-radius: 18px; padding: 16px; border: 1px solid alpha(currentColor, 0.15); }
.screen-frame picture { border-radius: 6px; }
.dot { min-width: 9px; min-height: 9px; border-radius: 99px; }
.dot.ok { background: #57e389; }
.dot.warn { background: #f6d32d; }
.dot.off { background: #c0bfbc; }
.status-pill { padding: 4px 12px; border-radius: 99px; background: alpha(currentColor, 0.08); }
.side { background: alpha(currentColor, 0.03); }
.thumb { padding: 0; border-radius: 10px; }
.thumb picture { border-radius: 8px; }
.drop-hover { outline: 2px dashed @accent_color; outline-offset: 6px; }
.keyboard-area { margin: 6px 0 2px 0; }
.kb-stage { border-radius: 18px; background: radial-gradient(ellipse at 50% 35%, alpha(white, 0.07), alpha(black, 0.25) 75%); border: 1px solid alpha(currentColor, 0.06); }
.lights-card { padding: 16px 18px; }
.effect-chip { padding: 6px 10px; border-radius: 10px; font-weight: 500; }
.effect-chip:checked { background: @accent_bg_color; color: @accent_fg_color; }
.effect-custom:not(:checked) { background-image: linear-gradient(90deg, alpha(#ff4d4d,0.22), alpha(#ffd60a,0.22), alpha(#28e65a,0.22), alpha(#285aff,0.22), alpha(#c03cff,0.22)); }
.swatch { padding: 3px; min-width: 0; min-height: 0; border-radius: 99px; outline: 2px solid transparent; outline-offset: -1px; transition: outline-color 150ms; }
.swatch.selected { outline-color: @accent_color; }
.apply-big { padding: 12px 28px; font-weight: 700; }
"#;

fn main() -> glib::ExitCode {
    let app = adw::Application::builder().application_id(APP_ID).build();
    app.connect_startup(|_| {
        let provider = gtk::CssProvider::new();
        provider.load_from_string(CSS);
        gtk::style_context_add_provider_for_display(
            &gdk::Display::default().expect("sin pantalla"),
            &provider,
            gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
    });
    // Argumentos propios: `ak820-gui [archivo]`; AK820_PAGE=luces abre otra pestaña.
    let file = std::env::args().nth(1).map(std::path::PathBuf::from);
    app.connect_activate(move |app| build(app, file.clone()));
    app.run_with_args::<&str>(&[])
}

fn build(app: &adw::Application, file: Option<std::path::PathBuf>) {
    if let Some(w) = app.active_window() {
        w.present();
        return;
    }
    let shared = Rc::new(RefCell::new(Shared::default()));
    let toasts = adw::ToastOverlay::new();

    let status_dot = gtk::Box::builder().valign(gtk::Align::Center).css_classes(["dot", "off"]).build();
    let status_label = gtk::Label::new(Some("Buscando teclado…"));
    let status = gtk::Box::builder().spacing(8).css_classes(["status-pill"]).valign(gtk::Align::Center).build();
    status.append(&status_dot);
    status.append(&status_label);

    let ui = Rc::new(Ui { shared: shared.clone(), toasts: toasts.clone(), on_presence: RefCell::new(Vec::new()), on_frames: RefCell::new(Vec::new()), open_file: RefCell::new(None) });

    let stack = adw::ViewStack::new();
    stack.add_titled_with_icon(&screen::page(&ui), Some("pantalla"), "Pantalla", "video-display-symbolic");
    stack.add_titled_with_icon(&lights::page(&ui), Some("luces"), "Luces", "weather-clear-night-symbolic");
    stack.add_titled_with_icon(&system::page(&ui), Some("sistema"), "Sistema", "preferences-system-symbolic");
    stack.add_titled_with_icon(&macros_page(), Some("macros"), "Macros", "input-keyboard-symbolic");

    let switcher = adw::ViewSwitcher::builder().stack(&stack).policy(adw::ViewSwitcherPolicy::Wide).build();
    let header = adw::HeaderBar::builder().title_widget(&switcher).build();
    header.pack_start(&gtk::Label::builder().label("AK820 Pro").css_classes(["heading"]).margin_start(6).build());
    header.pack_end(&status);

    toasts.set_child(Some(&stack));
    let view = adw::ToolbarView::new();
    view.add_top_bar(&header);
    view.set_content(Some(&toasts));

    let window = adw::ApplicationWindow::builder()
        .application(app)
        .title("AK820 Pro")
        .default_width(1180)
        .default_height(780)
        .content(&view)
        .build();

    // Vigila si el teclado está conectado y avisa a las pestañas.
    let tick = {
        let ui = ui.clone();
        let first = std::cell::Cell::new(true);
        move || {
            let now = ak820_core::detect();
            let changed = first.replace(false) || ui.shared.borrow().presence != now;
            if changed {
                let (cls, text) = match &now {
                    Presence::Wired { .. } => ("ok", "Conectado por cable"),
                    Presence::DongleOnly => ("warn", "Solo 2.4G · conecta el cable"),
                    Presence::Absent => ("off", "Teclado no conectado"),
                };
                status_dot.set_css_classes(&["dot", cls]);
                status_label.set_label(text);
                ui.shared.borrow_mut().presence = now.clone();
                for f in ui.on_presence.borrow().iter() {
                    f(&now);
                }
            }
        }
    };
    tick();
    glib::timeout_add_seconds_local(2, move || {
        tick();
        glib::ControlFlow::Continue
    });

    if let Ok(name) = std::env::var("AK820_PAGE") {
        stack.set_visible_child_name(&name);
    }
    window.present();

    // AK820_SNAPSHOT=archivo.png: guarda una captura de la ventana y sale (para la documentación).
    if let Ok(path) = std::env::var("AK820_SNAPSHOT") {
        let w = window.clone();
        glib::timeout_add_local_once(std::time::Duration::from_millis(2500), move || {
            let paintable = gtk::WidgetPaintable::new(Some(&w));
            let (pw, ph) = (w.width() as f32, w.height() as f32);
            let snap = gtk::Snapshot::new();
            paintable.snapshot(&snap, pw as f64, ph as f64);
            if let (Some(node), Some(renderer)) = (snap.to_node(), w.native().and_then(|n| n.renderer())) {
                let tex = renderer.render_texture(&node, Some(&gtk::graphene::Rect::new(0.0, 0.0, pw, ph)));
                let _ = tex.save_to_png(&path);
            }
            w.close();
        });
    }
    if let Some(f) = file {
        if let Some(open) = ui.open_file.borrow().as_ref() {
            open(&f);
        }
    }
}

fn macros_page() -> gtk::Widget {
    adw::StatusPage::builder()
        .icon_name("input-keyboard-symbolic")
        .title("Macros y teclas: próximamente")
        .description(
            "Este protocolo todavía no está documentado. El plan es capturar lo que envía el \
             programa oficial (Windows en Docker con dockur/windows) y reproducirlo aquí.",
        )
        .build()
        .upcast()
}
