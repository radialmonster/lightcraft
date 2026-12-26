//! Changing where the library keeps its thumbnail cache (`library.thumbnailCacheLocation` with
//! `path` or `reset`, issue #903) from Settings or the control channel, without the window waiting
//! on a folder: the check of the old and new folders runs on a worker, and the change is made on
//! the UI thread when it ends, without waiting for a write to the old folder in flight (see
//! [`lightcraft_engine::cmd::previews::thumbs_change_job`]).

use std::sync::mpsc::Sender;

use serde_json::Value;

use crate::LightcraftApp;
use crate::control::{self, Outcome};

/// The task's name (`ui.inspect` → `tasks`).
const LABEL: &str = "Thumbnail Cache Location";

/// Whether a change of the thumbnail cache folder is being checked.
pub(crate) fn checking(app: &LightcraftApp) -> bool {
    app.tasks.is_running(LABEL)
}

/// Start the change `p` asks for. `done` gets, on the UI thread, the command's answer or why the
/// change was refused (by the check, or because the session changed meanwhile). `Ok(false)`: `p`
/// asks for no change (only where the folder is): nothing was started.
pub(crate) fn change(
    app: &mut LightcraftApp,
    p: &Value,
    done: impl FnOnce(&mut LightcraftApp, &egui::Context, Result<Value, String>) + Send + 'static,
) -> Result<bool, String> {
    let check = match lightcraft_engine::cmd::previews::thumbs_change_job(&app.session, p) {
        Ok(Some(check)) => check,
        Ok(None) => return Ok(false),
        Err(e) => return Err(e.to_string()),
    };
    if checking(app) {
        return Err("library.thumbnailCacheLocation: a change of the thumbnail cache folder is being checked: wait for it".into());
    }
    crate::tasks::spawn(
        app,
        LABEL,
        None,
        move || lightcraft_engine::guard::catch(LABEL, check),
        move |app, ctx, found| {
            let r = match found {
                Ok(Ok(checked)) => lightcraft_engine::cmd::previews::thumbs_change_apply(&mut app.session, checked).map_err(|e| e.to_string()),
                Ok(Err(e)) => Err(e.to_string()),
                Err(panicked) => Err(panicked),
            };
            done(app, ctx, r);
        },
    )?;
    Ok(true)
}

/// `library.thumbnailCacheLocation` from the control channel: a change is answered when it is made
/// or refused (`None`: the request only asks where the folder is, and runs as any command). A
/// refusal nobody waits for any more is shown to the person.
pub(crate) fn ask(app: &mut LightcraftApp, p: &Value, reply: Sender<Value>) -> Option<Outcome> {
    let started = change(app, p, move |app, ctx, r| {
        let answer = match &r {
            Ok(v) => control::success(v.clone()),
            Err(e) => control::failure(e),
        };
        if reply.send(answer).is_err()
            && let Err(e) = r
        {
            app.toast(ctx, e);
        }
    });
    match started {
        Ok(true) => Some(Outcome::Later),
        Ok(false) => None,
        Err(e) => Some(Outcome::Done(control::failure(e))),
    }
}
