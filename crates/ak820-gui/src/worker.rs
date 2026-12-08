//! Trabajo pesado (USB, decodificar videos) fuera del hilo de la interfaz.

use gtk::glib;

/// Ejecuta `job` en otro hilo y luego `done` en el hilo de la interfaz.
pub fn run<T: Send + 'static>(job: impl FnOnce() -> T + Send + 'static, done: impl FnOnce(T) + 'static) {
    let (tx, rx) = async_channel::bounded(1);
    std::thread::spawn(move || {
        let _ = tx.send_blocking(job());
    });
    glib::spawn_future_local(async move {
        if let Ok(v) = rx.recv().await {
            done(v);
        }
    });
}

/// Como `run`, pero el trabajo puede enviar mensajes de avance mientras corre.
pub fn run_with_progress<P: Send + 'static, T: Send + 'static>(
    job: impl FnOnce(&dyn Fn(P)) -> T + Send + 'static,
    progress: impl Fn(P) + 'static,
    done: impl FnOnce(T) + 'static,
) {
    enum Msg<P, T> {
        Progress(P),
        Done(T),
    }
    let (tx, rx) = async_channel::unbounded::<Msg<P, T>>();
    std::thread::spawn(move || {
        let tx2 = tx.clone();
        let report = move |p: P| {
            let _ = tx2.send_blocking(Msg::Progress(p));
        };
        let out = job(&report);
        let _ = tx.send_blocking(Msg::Done(out));
    });
    glib::spawn_future_local(async move {
        let mut done = Some(done);
        while let Ok(msg) = rx.recv().await {
            match msg {
                Msg::Progress(p) => progress(p),
                Msg::Done(v) => {
                    if let Some(d) = done.take() {
                        d(v);
                    }
                    break;
                }
            }
        }
    });
}
