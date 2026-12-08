//! Pestaña Pantalla: galería, vista previa animada, ajustes y subida.

use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

use adw::prelude::*;
use ak820_core::device::estimated_upload_secs;
use ak820_core::media::{self, Adjust};
use ak820_core::Keyboard;
use gtk::{gdk, gio, glib};

use crate::state::{texture, Ui};
use crate::{gallery, worker};

const VIDEO_SECS: f32 = 5.0;
const VIDEO_FPS: u32 = 12;

struct Page {
    ui: Rc<Ui>,
    picture: gtk::Picture,
    hint: gtk::Label,
    info: gtk::Label,
    play: gtk::Button,
    upload: gtk::Button,
    cancel: gtk::Button,
    progress: gtk::ProgressBar,
    flow: gtk::FlowBox,
    empty: gtk::Label,
    textures: RefCell<Vec<gdk::Texture>>,
    paths: RefCell<std::collections::HashSet<PathBuf>>,
    playing: Cell<bool>,
    anim_gen: Cell<u64>,
    render_gen: Cell<u64>,
    cancel_flag: RefCell<Option<Arc<AtomicBool>>>,
}

pub fn page(ui: &Rc<Ui>) -> gtk::Widget {
    let root = gtk::Box::new(gtk::Orientation::Horizontal, 0);

    // --- Galería -------------------------------------------------------
    let left = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(12)
        .width_request(236)
        .css_classes(["side"])
        .build();
    let gal_head = gtk::Box::builder().spacing(8).margin_top(16).margin_start(16).margin_end(12).build();
    gal_head.append(&gtk::Label::builder().label("Galería").css_classes(["heading"]).hexpand(true).xalign(0.0).build());
    let add = gtk::Button::builder().icon_name("list-add-symbolic").tooltip_text("Importar archivo").css_classes(["flat"]).build();
    gal_head.append(&add);
    left.append(&gal_head);
    let flow = gtk::FlowBox::builder()
        .min_children_per_line(2)
        .max_children_per_line(2)
        .homogeneous(true)
        .selection_mode(gtk::SelectionMode::None)
        .row_spacing(10)
        .column_spacing(10)
        .margin_start(12)
        .margin_end(12)
        .valign(gtk::Align::Start)
        .build();
    let empty = gtk::Label::builder()
        .label("Aquí aparecen las imágenes, GIF y videos que importes.")
        .wrap(true)
        .justify(gtk::Justification::Center)
        .css_classes(["dim-label"])
        .margin_start(16)
        .margin_end(16)
        .margin_top(24)
        .build();
    let gal_scroll = gtk::ScrolledWindow::builder().vexpand(true).hscrollbar_policy(gtk::PolicyType::Never).build();
    let gal_inner = gtk::Box::new(gtk::Orientation::Vertical, 0);
    gal_inner.append(&flow);
    gal_inner.append(&empty);
    gal_scroll.set_child(Some(&gal_inner));
    left.append(&gal_scroll);
    root.append(&left);
    root.append(&gtk::Separator::new(gtk::Orientation::Vertical));

    // --- Vista previa --------------------------------------------------
    let center = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(16)
        .hexpand(true)
        .valign(gtk::Align::Center)
        .halign(gtk::Align::Center)
        .build();
    let picture = gtk::Picture::builder()
        .width_request(320)
        .height_request(320)
        .can_shrink(false)
        .content_fit(gtk::ContentFit::Fill)
        .build();
    let frame = gtk::Box::builder().css_classes(["screen-frame"]).halign(gtk::Align::Center).build();
    let overlay = gtk::Overlay::new();
    overlay.set_child(Some(&picture));
    let hint = gtk::Label::builder()
        .label("Arrastra aquí una imagen,\nGIF o video")
        .justify(gtk::Justification::Center)
        .css_classes(["title-4"])
        .build();
    overlay.add_overlay(&hint);
    frame.append(&overlay);
    center.append(&frame);
    let info = gtk::Label::builder().label("Pantalla de 128 × 128").css_classes(["dim-label"]).build();
    center.append(&info);
    let buttons = gtk::Box::builder().spacing(8).halign(gtk::Align::Center).build();
    let play = gtk::Button::builder().icon_name("media-playback-pause-symbolic").tooltip_text("Pausar").sensitive(false).build();
    let open = gtk::Button::builder().label("Abrir archivo…").build();
    buttons.append(&play);
    buttons.append(&open);
    center.append(&buttons);
    root.append(&center);
    root.append(&gtk::Separator::new(gtk::Orientation::Vertical));

    // --- Ajustes -------------------------------------------------------
    let right = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(14)
        .width_request(300)
        .css_classes(["side"])
        .build();
    let right_inner = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(14)
        .margin_top(16)
        .margin_bottom(16)
        .margin_start(18)
        .margin_end(18)
        .vexpand(true)
        .build();
    right_inner.append(&gtk::Label::builder().label("Ajustes").css_classes(["heading"]).xalign(0.0).build());
    right.append(&right_inner);
    root.append(&right);

    let progress = gtk::ProgressBar::builder().show_text(true).visible(false).build();
    let upload = gtk::Button::builder()
        .label("Subir al teclado")
        .css_classes(["suggested-action", "pill"])
        .sensitive(false)
        .build();
    let cancel = gtk::Button::builder().label("Cancelar").css_classes(["pill"]).visible(false).build();

    let p = Rc::new(Page {
        ui: ui.clone(),
        picture,
        hint,
        info,
        play,
        upload,
        cancel,
        progress,
        flow,
        empty,
        textures: RefCell::new(Vec::new()),
        paths: RefCell::new(Default::default()),
        playing: Cell::new(true),
        anim_gen: Cell::new(0),
        render_gen: Cell::new(0),
        cancel_flag: RefCell::new(None),
    });

    // Deslizadores: (nombre, mín, máx, paso, inicial, formato, setter)
    type Setter = fn(&mut Adjust, f64);
    let sliders: [(&str, f64, f64, f64, f64, fn(f64) -> String, Setter); 7] = [
        ("Zoom", 1.0, 4.0, 0.05, 1.0, |v| format!("{v:.1}×"), |a, v| a.zoom = v as f32),
        ("Horizontal", -1.0, 1.0, 0.02, 0.0, |v| format!("{:+.0} %", v * 100.0), |a, v| a.offset_x = v as f32),
        ("Vertical", -1.0, 1.0, 0.02, 0.0, |v| format!("{:+.0} %", v * 100.0), |a, v| a.offset_y = v as f32),
        ("Brillo", -0.5, 0.5, 0.01, 0.0, |v| format!("{:+.0} %", v * 100.0), |a, v| a.brightness = v as f32),
        ("Contraste", 0.5, 2.0, 0.01, 1.0, |v| format!("{v:.2}"), |a, v| a.contrast = v as f32),
        ("Saturación", 0.0, 2.0, 0.01, 1.0, |v| format!("{v:.2}"), |a, v| a.saturation = v as f32),
        ("Velocidad", 0.25, 4.0, 0.05, 1.0, |v| format!("{v:.2}×"), |a, v| a.speed_factor = (1.0 / v) as f32),
    ];
    let scales: Rc<RefCell<Vec<(gtk::Scale, f64)>>> = Rc::new(RefCell::new(Vec::new()));
    for (name, min, max, step, init, fmt, set) in sliders {
        let row = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(2).build();
        let top = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        top.append(&gtk::Label::builder().label(name).hexpand(true).xalign(0.0).build());
        let value = gtk::Label::builder().label(fmt(init)).css_classes(["dim-label", "numeric"]).build();
        top.append(&value);
        row.append(&top);
        let scale = gtk::Scale::with_range(gtk::Orientation::Horizontal, min, max, step);
        scale.set_value(init);
        row.append(&scale);
        right_inner.append(&row);
        let p2 = p.clone();
        scale.connect_value_changed(move |s| {
            value.set_label(&fmt(s.value()));
            set(&mut p2.ui.shared.borrow_mut().adjust, s.value());
            p2.rerender();
        });
        scales.borrow_mut().push((scale, init));
    }
    let reset = gtk::Button::builder().label("Restablecer ajustes").css_classes(["flat"]).halign(gtk::Align::Start).build();
    {
        let scales = scales.clone();
        reset.connect_clicked(move |_| {
            for (s, init) in scales.borrow().iter() {
                s.set_value(*init);
            }
        });
    }
    right_inner.append(&reset);
    let spacer = gtk::Box::builder().vexpand(true).build();
    right_inner.append(&spacer);
    right_inner.append(&p.progress);
    let actions = gtk::Box::builder().spacing(8).homogeneous(true).build();
    actions.append(&p.cancel);
    actions.append(&p.upload);
    right_inner.append(&actions);

    // --- Conexiones ----------------------------------------------------
    {
        let p2 = p.clone();
        p.play.connect_clicked(move |b| {
            let now = !p2.playing.get();
            p2.playing.set(now);
            b.set_icon_name(if now { "media-playback-pause-symbolic" } else { "media-playback-start-symbolic" });
            b.set_tooltip_text(Some(if now { "Pausar" } else { "Reproducir" }));
            if now {
                p2.start_animation();
            }
        });
    }
    for btn in [&add, &open] {
        let p2 = p.clone();
        btn.connect_clicked(move |b| p2.choose_file(b));
    }
    {
        let p2 = p.clone();
        p.upload.connect_clicked(move |_| p2.upload());
    }
    {
        let p2 = p.clone();
        p.cancel.connect_clicked(move |_| {
            if let Some(f) = p2.cancel_flag.borrow().as_ref() {
                f.store(true, Ordering::Relaxed);
            }
        });
    }
    {
        let p2 = p.clone();
        ui.on_presence.borrow_mut().push(Box::new(move |_| p2.refresh_upload_button()));
    }

    let drop = gtk::DropTarget::new(gio::File::static_type(), gdk::DragAction::COPY);
    {
        let p2 = p.clone();
        let f0 = frame.clone();
        drop.connect_drop(move |_, value, _, _| {
            f0.remove_css_class("drop-hover");
            if let Ok(file) = value.get::<gio::File>() {
                if let Some(path) = file.path() {
                    p2.import_and_load(&path);
                    return true;
                }
            }
            false
        });
        let f1 = frame.clone();
        drop.connect_enter(move |_, _, _| {
            f1.add_css_class("drop-hover");
            gdk::DragAction::COPY
        });
        let f2 = frame.clone();
        drop.connect_leave(move |_| f2.remove_css_class("drop-hover"));
    }
    root.add_controller(drop);

    p.load_gallery();
    {
        let p2 = p.clone();
        *ui.open_file.borrow_mut() = Some(Box::new(move |path| p2.import_and_load(path)));
    }
    root.upcast()
}

impl Page {
    fn choose_file(self: &Rc<Self>, from: &gtk::Button) {
        let filter = gtk::FileFilter::new();
        filter.set_name(Some("Imágenes, GIF y videos"));
        for m in ["image/png", "image/jpeg", "image/gif", "image/webp", "image/bmp", "video/*"] {
            filter.add_mime_type(m);
        }
        let filters = gio::ListStore::new::<gtk::FileFilter>();
        filters.append(&filter);
        let dialog = gtk::FileDialog::builder().title("Elegir imagen, GIF o video").filters(&filters).build();
        let win = from.root().and_downcast::<gtk::Window>();
        let p = self.clone();
        dialog.open(win.as_ref(), gio::Cancellable::NONE, move |res| {
            if let Ok(file) = res {
                if let Some(path) = file.path() {
                    p.import_and_load(&path);
                }
            }
        });
    }

    fn import_and_load(self: &Rc<Self>, path: &Path) {
        if !gallery::is_supported(path) {
            self.ui.toast("Ese tipo de archivo no es compatible");
            return;
        }
        match gallery::import(path) {
            Ok(copy) => {
                if !self.paths.borrow().contains(&copy) {
                    self.add_thumb(copy.clone(), true);
                }
                self.load(copy);
            }
            Err(e) => self.ui.toast(&format!("No pude copiar el archivo: {e}")),
        }
    }

    fn load_gallery(self: &Rc<Self>) {
        let files = gallery::list();
        self.empty.set_visible(files.is_empty());
        for f in files {
            self.add_thumb(f, false);
        }
    }

    fn add_thumb(self: &Rc<Self>, path: PathBuf, first: bool) {
        self.paths.borrow_mut().insert(path.clone());
        self.empty.set_visible(false);
        let pic = gtk::Picture::builder().width_request(92).height_request(92).content_fit(gtk::ContentFit::Cover).build();
        let name = path.file_stem().unwrap_or_default().to_string_lossy().to_string();
        let label = gtk::Label::builder()
            .label(&name)
            .ellipsize(gtk::pango::EllipsizeMode::End)
            .max_width_chars(10)
            .css_classes(["caption"])
            .build();
        let col = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(4).build();
        col.append(&pic);
        col.append(&label);
        let btn = gtk::Button::builder().child(&col).css_classes(["flat", "thumb"]).tooltip_text(&name).build();
        {
            let p = self.clone();
            let path = path.clone();
            btn.connect_clicked(move |_| p.load(path.clone()));
        }
        if first {
            self.flow.insert(&btn, 0);
        } else {
            self.flow.append(&btn);
        }
        worker::run(move || gallery::thumbnail(&path), move |img| {
            if let Some(img) = img {
                pic.set_paintable(Some(&texture(&img)));
            }
        });
    }

    fn load(self: &Rc<Self>, path: PathBuf) {
        self.info.set_label("Abriendo…");
        let p = self.clone();
        let path2 = path.clone();
        worker::run(move || media::load(&path2, VIDEO_SECS, VIDEO_FPS), move |res| match res {
            Ok(src) => {
                {
                    let mut s = p.ui.shared.borrow_mut();
                    s.source = Some(Arc::new(src));
                    s.source_path = Some(path);
                }
                p.hint.set_visible(false);
                p.rerender();
            }
            Err(e) => {
                p.info.set_label("Pantalla de 128 × 128");
                p.ui.toast(&e.to_string());
            }
        });
    }

    /// Vuelve a convertir los cuadros con los ajustes actuales (con un pequeño retraso
    /// para no recalcular en cada movimiento del deslizador).
    fn rerender(self: &Rc<Self>) {
        let gen = self.render_gen.get() + 1;
        self.render_gen.set(gen);
        let p = self.clone();
        glib::timeout_add_local_once(Duration::from_millis(90), move || {
            if p.render_gen.get() != gen {
                return;
            }
            let (src, adjust) = {
                let s = p.ui.shared.borrow();
                match &s.source {
                    Some(src) => (src.clone(), s.adjust),
                    None => return,
                }
            };
            let p2 = p.clone();
            worker::run(move || media::render(&src, &adjust), move |(frames, delays)| {
                if p2.render_gen.get() != gen {
                    return;
                }
                *p2.textures.borrow_mut() = frames.iter().map(texture).collect();
                let n = frames.len();
                let total: u32 = delays.iter().map(|d| *d as u32).sum();
                {
                    let mut s = p2.ui.shared.borrow_mut();
                    s.frames = frames;
                    s.delays = delays;
                    s.frame_idx = 0;
                }
                p2.info.set_label(&if n > 1 {
                    format!("{n} cuadros · {:.1} s · subida ~{:.0} s", total as f32 / 1000.0, estimated_upload_secs(n))
                } else {
                    format!("Imagen fija · subida ~{:.0} s", estimated_upload_secs(1))
                });
                p2.play.set_sensitive(n > 1);
                p2.show_frame(0);
                p2.start_animation();
                p2.refresh_upload_button();
                p2.ui.frames_changed();
            });
        });
    }

    fn show_frame(&self, i: usize) {
        if let Some(t) = self.textures.borrow().get(i) {
            self.picture.set_paintable(Some(t));
        }
        self.ui.shared.borrow_mut().frame_idx = i;
    }

    fn start_animation(self: &Rc<Self>) {
        let gen = self.anim_gen.get() + 1;
        self.anim_gen.set(gen);
        self.schedule_next(gen);
    }

    fn schedule_next(self: &Rc<Self>, gen: u64) {
        let (n, delay, idx) = {
            let s = self.ui.shared.borrow();
            (s.frames.len(), s.delays.get(s.frame_idx).copied().unwrap_or(100), s.frame_idx)
        };
        if n < 2 || !self.playing.get() {
            return;
        }
        let p = self.clone();
        glib::timeout_add_local_once(Duration::from_millis(delay.max(16) as u64), move || {
            if p.anim_gen.get() != gen || !p.playing.get() {
                return;
            }
            p.show_frame((idx + 1) % n);
            p.schedule_next(gen);
        });
    }

    fn refresh_upload_button(&self) {
        let s = self.ui.shared.borrow();
        let ready = !s.frames.is_empty() && !s.busy;
        drop(s);
        self.upload.set_sensitive(ready && self.ui.wired());
        self.upload.set_tooltip_text(if self.ui.wired() { None } else { Some("Conecta el teclado por cable USB") });
    }

    fn upload(self: &Rc<Self>) {
        let (frames, delays) = {
            let mut s = self.ui.shared.borrow_mut();
            if s.frames.is_empty() || s.busy {
                return;
            }
            s.busy = true;
            (s.frames.clone(), s.delays.clone())
        };
        let flag = Arc::new(AtomicBool::new(false));
        *self.cancel_flag.borrow_mut() = Some(flag.clone());
        self.upload.set_sensitive(false);
        self.cancel.set_visible(true);
        self.progress.set_visible(true);
        self.progress.set_fraction(0.0);
        self.progress.set_text(Some("Preparando…"));

        let p = self.clone();
        let p_done = self.clone();
        let started = std::time::Instant::now();
        worker::run_with_progress(
            move |report: &dyn Fn((usize, usize))| {
                let raw: Vec<Vec<u8>> = frames.iter().map(media::to_rgb565).collect();
                let mut kb = Keyboard::open()?;
                kb.upload(&raw, &delays, |d, t| {
                    report((d, t));
                    !flag.load(Ordering::Relaxed)
                })
            },
            move |(done, total)| {
                let frac = done as f64 / total as f64;
                p.progress.set_fraction(frac);
                let el = started.elapsed().as_secs_f64();
                let left = if frac > 0.02 { el / frac - el } else { 0.0 };
                p.progress.set_text(Some(&format!("Subiendo… {:.0} % · {:.0} s restantes", frac * 100.0, left)));
            },
            move |res: Result<usize, ak820_core::Error>| {
                p_done.ui.shared.borrow_mut().busy = false;
                p_done.cancel.set_visible(false);
                p_done.progress.set_visible(false);
                p_done.cancel_flag.borrow_mut().take();
                p_done.refresh_upload_button();
                match res {
                    Ok(0) => p_done.ui.toast("Listo: ya está en la pantalla del teclado"),
                    Ok(n) => p_done.ui.toast(&format!("Subido, pero {n} bloques no se confirmaron; si se ve mal, súbelo otra vez")),
                    Err(e) => p_done.ui.toast(&e.to_string()),
                }
            },
        );
    }
}
