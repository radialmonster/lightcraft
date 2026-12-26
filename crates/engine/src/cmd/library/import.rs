use super::selection::strs;
use super::{AlbumId, PhotoId, Result, Selection, Session, Value, bad, bool_or, json, str_param};
use std::collections::{HashMap, HashSet};

/// A file in the watched folder as Auto Import saw it: its size and modification time
/// (nanoseconds since 1970; `None` when the system doesn't say).
pub type AutoImportStamp = (u64, Option<u64>);

/// The auto-import folder's visible files with their sizes and modification times (the
/// file-system half of `library.autoImportScan`; the app lists on a worker thread and passes `listing`).
pub fn list_auto_import_folder(folder: &str) -> std::result::Result<Vec<(String, u64, Option<u64>)>, String> {
    let rd = std::fs::read_dir(folder).map_err(|e| format!("{folder}: {e}"))?;
    Ok(rd
        .flatten()
        .filter(|e| !e.file_name().to_string_lossy().starts_with('.'))
        .filter_map(|e| {
            let m = std::fs::metadata(e.path()).ok()?;
            let modified =
                m.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).and_then(|d| u64::try_from(d.as_nanos()).ok());
            m.is_file().then(|| (e.path().to_string_lossy().to_string(), m.len(), modified))
        })
        .collect())
}

/// `prefs.json`'s `autoImported` entries (`[path, size, modified]`); a damaged entry costs only itself.
pub(crate) fn read_auto_imported(entries: &[Value]) -> HashMap<String, AutoImportStamp> {
    entries.iter().filter_map(|e| Some((e.get(0)?.as_str()?.to_string(), (e.get(1)?.as_u64()?, e.get(2).and_then(Value::as_u64))))).collect()
}

/// [`read_auto_imported`]'s entries, sorted so the file doesn't change when the set doesn't.
pub(crate) fn write_auto_imported(done: &HashMap<String, AutoImportStamp>) -> Vec<Value> {
    let mut entries: Vec<_> = done.iter().collect();
    entries.sort_unstable();
    entries.into_iter().map(|(path, (size, modified))| json!([path, size, modified])).collect()
}

/// Whether a listed file is the one Auto Import recorded under its name. The size must match. A
/// time only one side knows (a caller's listing without times) is not compared, nor a difference
/// a file system's coarse or local times explain: FAT keeps times to 2 s and in local time, so a
/// daylight-saving change or another time zone moves all of them by whole quarter hours.
fn same_file(recorded: AutoImportStamp, listed: AutoImportStamp) -> bool {
    const SECOND: u64 = 1_000_000_000;
    let (Some(a), Some(b)) = (recorded.1, listed.1) else { return recorded.0 == listed.0 };
    let shift = a.abs_diff(b);
    let local = a % SECOND == 0 && b % SECOND == 0 && shift <= 26 * 3600 * SECOND;
    recorded.0 == listed.0 && (shift <= 2 * SECOND || local && (shift + 2 * SECOND) % (900 * SECOND) <= 4 * SECOND)
}

/// A recorded file that the file system says is no longer there (not one it couldn't read).
fn gone(path: &str) -> bool {
    std::fs::symlink_metadata(path).is_err_and(|e| e.kind() == std::io::ErrorKind::NotFound)
}

/// The listed files Auto Import should try now: new ones whose size held since the last scan.
/// Files the library took before ([`Session::auto_imported`], kept across launches) and the
/// library's own files are passed over without being read. A file gone from the folder is
/// forgotten, so one put back later is a new arrival, as is a file replaced by another of the
/// same name. Changes are written to `prefs.json` once no import of the folder's files is running.
pub(super) fn auto_import_arrivals(s: &mut Session, folder: &str, listing: Vec<(String, u64, Option<u64>)>) -> Vec<(String, AutoImportStamp)> {
    // An empty listing may be a drive that isn't mounted, and a listing can miss files it couldn't
    // read: a record is dropped only when its file is gone. Another folder's records wait for it.
    if !listing.is_empty() {
        let listed: HashSet<&str> = listing.iter().map(|(path, ..)| path.as_str()).collect();
        let folder = std::path::Path::new(folder);
        let before = s.auto_imported.len();
        s.auto_imported.retain(|path, _| listed.contains(path.as_str()) || std::path::Path::new(path).parent() != Some(folder) || !gone(path));
        s.auto_imported_unsaved |= s.auto_imported.len() != before;
    }
    let mut known: Option<HashSet<String>> = None;
    let mut fresh = Vec::new();
    for (ps, size, modified) in listing {
        let stamp = (size, modified);
        match s.auto_imported.get(&ps) {
            Some(done) if same_file(*done, stamp) => continue,
            Some(_) => {
                // another file now has this name
                s.auto_imported.remove(&ps);
                if s.auto_import_seen.get(&ps) == Some(&u64::MAX) {
                    s.auto_import_seen.remove(&ps);
                }
                s.auto_imported_unsaved = true;
            }
            None => {}
        }
        if s.watched_copies.pending(&ps) {
            continue;
        }
        // The library's own file (a photo added in place, also in Recently Deleted): not tried
        // again, now or after a restart.
        let known = known.get_or_insert_with(|| {
            s.catalog
                .photos()
                .filter_map(|p| match &p.source {
                    lightcraft_catalog::Source::File { path } => Some(path.clone()),
                    _ => None,
                })
                .collect()
        });
        if known.contains(&ps) {
            s.auto_imported.insert(ps, stamp);
            s.auto_imported_unsaved = true;
            continue;
        }
        // A file completed or deliberately skipped in this session (a duplicate, an unreadable or
        // unsupported file) is not tried again before the next launch.
        if s.auto_import_seen.get(&ps) == Some(&u64::MAX) {
            continue;
        }
        // only files that stopped growing: a file still being written is left for later
        let seen = s.auto_import_seen.insert(ps.clone(), size);
        if size > 0 && seen == Some(size) {
            fresh.push((ps, stamp));
        }
    }
    if s.auto_imported_unsaved
        && s.watched_copies.idle()
        && let Err(e) = s.save_prefs()
    {
        // kept in memory, written by a later scan or preferences save
        log::warn!("auto import: {e}");
    }
    fresh
}

/// `library.import`'s params, checked.
pub struct ImportRequest {
    pub paths: Vec<String>,
    pub opts: crate::import::ImportOptions,
    pub album: Option<u64>,
    pub album_name: Option<String>,
}

/// Validate layouts before a manual transfer or a change to the watched folder's settings.
pub(super) fn organization(cmd: &str, p: &Value) -> Result<crate::import::Organize> {
    let Some(value) = p.get("organize").filter(|v| !v.is_null()) else { return Ok(Default::default()) };
    let organize = value
        .as_str()
        .and_then(crate::import::Organize::parse)
        .ok_or_else(|| bad(cmd, "organize must be date, month, yearMonth, flat or a folder template like {date:%Y}/{date:%Y%m%d}"))?;
    if let crate::import::Organize::Template(t) = &organize
        && let Some(e) = crate::rename::folder_template_error(t)
    {
        return Err(bad(cmd, e));
    }
    Ok(organize)
}

pub(super) fn missing_date(cmd: &str, p: &Value) -> Result<crate::import::MissingDate> {
    let Some(value) = p.get("missingDate").filter(|v| !v.is_null()) else { return Ok(Default::default()) };
    serde_json::from_value(value.clone()).map_err(|_| bad(cmd, "missingDate must be file, unknown or zero"))
}

/// Parse and check `library.import`'s params (the app's import task runs the import itself, on a
/// worker thread, with the same options). No file-system calls, except for a path that names a
/// camera's staging folder.
pub fn import_params(s: &Session, p: &Value) -> Result<ImportRequest> {
    let paths = strs(p, "paths");
    let mode = match str_param(p, "mode").unwrap_or("add") {
        "add" => crate::import::ImportMode::Add,
        "copy" => crate::import::ImportMode::Copy,
        "move" => crate::import::ImportMode::Move,
        other => return Err(bad("library.import", format!("unknown mode `{other}` (add|copy|move)"))),
    };
    let preset = match str_param(p, "preset").filter(|x| !x.is_empty()) {
        Some(id) => Some(s.presets.iter().find(|x| x.id == id).cloned().ok_or_else(|| bad("library.import", format!("unknown preset `{id}`")))?),
        None => None,
    };
    let album = p.get("album").and_then(Value::as_u64);
    if let Some(a) = album
        && s.catalog.album(AlbumId(a)).is_none_or(|al| al.folder || al.is_smart())
    {
        return Err(bad("library.import", "album must be a regular album"));
    }
    let organize = organization("library.import", p)?;
    let rename = str_param(p, "rename");
    let event = str_param(p, "event").unwrap_or_default().trim();
    if mode.for_library(s) != crate::import::ImportMode::Add
        && event.is_empty()
        && (matches!(&organize, crate::import::Organize::Template(t) if crate::import::folder_substitutes_event(t, ""))
            || rename.is_some_and(crate::import::uses_event))
    {
        return Err(bad("library.import", "the {event} tag needs an event name for this import"));
    }
    let metadata_preset = str_param(p, "metadataPreset").map(str::trim).filter(|n| !n.is_empty()).map(str::to_string);
    if let Some(n) = &metadata_preset
        && !s.metadata_presets.iter().any(|m| m.name.eq_ignore_ascii_case(n))
    {
        return Err(bad("library.import", format!("unknown metadata preset `{n}`")));
    }
    // the chosen preset and the import defaults' preset (presets saved earlier are kept in prefs)
    for n in metadata_preset.iter().chain(s.import_defaults.metadata_preset.iter()) {
        if let Some(mp) = s.metadata_presets.iter().find(|m| m.name.eq_ignore_ascii_case(n)) {
            crate::cmd::metadata::check_keywords(s, &mp.fields, "library.import")?;
        }
    }
    let on_deleted = match str_param(p, "onDeleted") {
        Some(v) => {
            crate::import::OnDeleted::parse(v).ok_or_else(|| bad("library.import", format!("unknown onDeleted `{v}` (restore|skip|fresh)")))?
        }
        None => Default::default(),
    };
    let rename_start = match p.get("renameStart").and_then(Value::as_u64) {
        Some(n) => usize::try_from(n).map_err(|_| bad("library.import", "renameStart is too large for this platform"))?,
        None => 1,
    };
    let backup = str_param(p, "backup").map(str::trim).filter(|b| !b.is_empty()).map(str::to_string);
    if backup.is_some() && mode == crate::import::ImportMode::Add {
        return Err(bad("library.import", "backup needs mode copy or move: adding in place copies nothing to back up"));
    }
    let local = bool_or(p, "local", false);
    if mode == crate::import::ImportMode::Add
        && !local
        && let Some(path) = paths.iter().find(|x| crate::camera_import::holds_staged(std::path::Path::new(x)))
    {
        return Err(bad("library.import", format!("{path}: {}", crate::camera_import::ADD_REFUSED)));
    }
    let keywords = strs(p, "keywords");
    for k in &keywords {
        s.catalog.check_keyword_name(k).map_err(|e| bad("library.import", e.to_string()))?;
    }
    let watch = match p.get("watchBatch") {
        None => None,
        Some(token) => Some(
            token
                .as_u64()
                .filter(|_| mode != crate::import::ImportMode::Move && on_deleted == crate::import::OnDeleted::Skip)
                .and_then(|id| s.watched_copies.batch(id, &paths))
                .ok_or_else(|| bad("library.import", "this Auto Import batch is no longer available"))?,
        ),
    };
    let opts = crate::import::ImportOptions {
        watch,
        on_deleted,
        mode,
        preset,
        keywords,
        destination: str_param(p, "destination").map(str::to_string),
        organize,
        missing_date: missing_date("library.import", p)?,
        event: event.to_string(),
        rename: rename.map(str::to_string),
        rename_start,
        metadata_preset,
        convert_dng: bool_or(p, "dng", false),
        backup,
        local,
        // (only the Lightroom import makes records of duplicates)
        read_duplicates: false,
        recipe: crate::cmd::recipe_param(p, "library.import")?,
    };
    // (here, not only when the import starts: the dialog creates a new album after this check)
    if let Some(e) = crate::import::backup_refusal(s, &opts) {
        return Err(bad("library.import", e));
    }
    let album_name = str_param(p, "albumName").map(str::trim).filter(|n| !n.is_empty()).map(str::to_string);
    Ok(ImportRequest { paths, opts, album, album_name })
}

/// After a batch of an import was committed: the album (a new one named `album_name` when there
/// is no `album` and something was imported) gets the photos. Returns the report as JSON (with
/// `album`).
pub fn import_batch_done(s: &mut Session, report: crate::import::ImportReport, mut album: Option<u64>, album_name: Option<&str>) -> Result<Value> {
    let mut report = serde_json::to_value(report).unwrap_or_default();
    // photos an import restored from Recently Deleted take part like new ones (album, selection)
    let imported: Vec<u64> =
        ["imported", "restored"].iter().flat_map(|k| report[*k].as_array().into_iter().flatten().filter_map(Value::as_u64)).collect();
    if album.is_none()
        && let Some(name) = album_name
        && !imported.is_empty()
    {
        let r = s.execute("album.create", &json!({"name": name}))?;
        album = r["id"].as_u64();
    }
    if let Some(a) = album
        && !imported.is_empty()
    {
        // (album.addPhotos wants a selection: the new photos are about to be it)
        s.selection = Selection::single(PhotoId(imported[0]));
        s.execute("album.addPhotos", &json!({"id": a, "ids": imported}))?;
        report["album"] = json!(a);
    }
    Ok(report)
}
