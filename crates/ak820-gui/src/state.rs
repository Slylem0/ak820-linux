use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;

use ak820_core::media::{Adjust, Source};
use ak820_core::{Lighting, Presence, LED_COUNT};
use gtk::prelude::*;
use gtk::{gdk, glib};
use image::RgbImage;

/// Estado compartido por las pestañas (solo en el hilo de la interfaz).
pub struct Shared {
    pub presence: Presence,
    pub source: Option<Arc<Source>>,
    pub source_path: Option<PathBuf>,
    pub adjust: Adjust,
    /// Cuadros ya convertidos a 128×128 con sus duraciones.
    pub frames: Vec<RgbImage>,
    pub delays: Vec<u16>,
    pub frame_idx: usize,
    pub busy: bool,
    pub lighting: Lighting,
    /// Colores del modo «Por tecla», por índice de LED.
    pub custom: [[u8; 3]; LED_COUNT],
    /// Hay cambios sin guardar en disco.
    pub custom_dirty: bool,
    /// Color con el que se pintan las teclas.
    pub brush: [u8; 3],
}

impl Default for Shared {
    fn default() -> Self {
        Shared {
            presence: Presence::Absent,
            source: None,
            source_path: None,
            adjust: Adjust::default(),
            frames: Vec::new(),
            delays: Vec::new(),
            frame_idx: 0,
            busy: false,
            lighting: Lighting::default(),
            custom: crate::patterns::load().unwrap_or_else(crate::patterns::default_custom),
            custom_dirty: false,
            brush: [255, 143, 87],
        }
    }
}

type PresenceFn = Box<dyn Fn(&Presence)>;
type FramesFn = Box<dyn Fn()>;

pub struct Ui {
    pub shared: Rc<RefCell<Shared>>,
    pub toasts: adw::ToastOverlay,
    /// Se llaman cuando cambia la conexión del teclado.
    pub on_presence: RefCell<Vec<PresenceFn>>,
    /// Se llaman cuando cambian los cuadros de la vista previa.
    pub on_frames: RefCell<Vec<FramesFn>>,
    /// Abre un archivo en la pestaña Pantalla.
    pub open_file: RefCell<Option<Box<dyn Fn(&std::path::Path)>>>,
}

impl Ui {
    pub fn toast(&self, msg: &str) {
        self.toasts.add_toast(adw::Toast::builder().title(msg).timeout(4).build());
    }

    pub fn wired(&self) -> bool {
        matches!(self.shared.borrow().presence, Presence::Wired { .. })
    }

    pub fn frames_changed(&self) {
        for f in self.on_frames.borrow().iter() {
            f();
        }
    }
}

/// Cuadro RGB → textura para gtk::Picture.
pub fn texture(img: &RgbImage) -> gdk::Texture {
    let bytes = glib::Bytes::from(img.as_raw().as_slice());
    gdk::MemoryTexture::new(
        img.width() as i32,
        img.height() as i32,
        gdk::MemoryFormat::R8g8b8,
        &bytes,
        img.width() as usize * 3,
    )
    .upcast::<gdk::Texture>()
}
