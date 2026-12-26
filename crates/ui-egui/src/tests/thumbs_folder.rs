//! Issue #903: changing the thumbnail cache folder looks at the folders on a worker. The window
//! keeps drawing frames while a write to the old folder (on a sleeping share, say) is in flight, and
//! what the check finds reaches the control caller, or the person when nobody waits for it.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use crate::headless::Headless;
use crate::{LightcraftApp, Services};

const C: &str = "library.thumbnailCacheLocation";
const T: Duration = Duration::from_secs(60);

/// Frames until `rx` answers (at most `T`).
fn answer(h: &mut Headless, rx: &std::sync::mpsc::Receiver<Value>) -> Value {
    let t0 = Instant::now();
    loop {
        h.step();
        if let Ok(v) = rx.try_recv() {
            return v;
        }
        assert!(t0.elapsed() < T, "no answer");
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn the_window_runs_while_the_old_thumbnail_folder_holds_a_write() {
    let dir = tempfile::tempdir().unwrap();
    let (lib, away) = (dir.path().join("lib"), dir.path().join("away"));
    std::fs::create_dir_all(&away).unwrap();
    let mut s = lightcraft_engine::Session::new().with_fs();
    s.open_library(&lib, false).unwrap();
    let chosen = away.join("thumbs");
    s.execute(C, &json!({"path": chosen.to_string_lossy(), "existing": "leave"})).unwrap();
    // a write into the chosen folder that does not end until it is let go (or 30 s pass)
    let open = Arc::new(AtomicBool::new(false));
    let (entered, inside) = std::sync::mpsc::channel();
    let entered = std::sync::Mutex::new(entered);
    let until = Instant::now() + Duration::from_secs(30);
    let gate_open = open.clone();
    s.media.rendered.disk().unwrap().set_gate(Arc::new(move || {
        let _ = entered.lock().unwrap().send(());
        while !gate_open.load(Ordering::SeqCst) && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(2));
        }
        true
    }));
    let cache = s.media.rendered.clone();
    let generation = cache.generation();
    let img = Arc::new(lightcraft_raster::Rgba8 { width: 4, height: 4, data: vec![[1, 2, 3, 255]; 16] });
    let writer = std::thread::spawn(move || cache.put_at(generation, lightcraft_preview::hash_bytes(b"held"), img));
    inside.recv().unwrap();
    let mut h = Headless::new(LightcraftApp::new(s, Services { png: None, ..Default::default() }), [1000.0, 700.0], 1.0);

    // back to the library's folder: frames run and the change is answered while the write is held
    let rx = h.send("engine.execute", json!({"command": C, "params": {"reset": true, "existing": "leave"}})).unwrap();
    let reply = answer(&mut h, &rx);
    assert!(!writer.is_finished(), "the window waited for the write to the old folder: {reply}");
    assert_eq!(reply["ok"], true, "{reply}");
    assert_eq!(reply["result"]["custom"], false, "{reply}");
    assert_eq!(h.app.session.thumb_cache_dir(), Some(lib.join("thumbs")));
    open.store(true, Ordering::SeqCst);
    assert!(writer.join().unwrap());

    // what the check finds reaches the caller
    let inside_library = lib.join("Originals");
    let r = h.request("engine.execute", json!({"command": C, "params": {"path": inside_library.to_string_lossy(), "existing": "leave"}}), T);
    assert_eq!(r["ok"], false, "{r}");
    assert!(r["error"].as_str().is_some_and(|e| e.contains("library")), "{r}");
    // and the person, when the caller stopped waiting
    h.app.ui.toast = None;
    let rx = h.send("engine.execute", json!({"command": C, "params": {"path": inside_library.to_string_lossy(), "existing": "leave"}})).unwrap();
    drop(rx);
    let t0 = Instant::now();
    while h.app.ui.toast.is_none() {
        assert!(t0.elapsed() < T, "the refusal was never shown");
        h.step();
        std::thread::sleep(Duration::from_millis(5));
    }
    let said = h.app.ui.toast.take().map(|t| t.0).unwrap_or_default();
    assert!(said.contains("library"), "{said}");
    assert_eq!(h.app.session.thumb_cache_dir(), Some(lib.join("thumbs")), "nothing changed");
}
