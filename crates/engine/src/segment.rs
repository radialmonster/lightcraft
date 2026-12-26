//! AI masks: Object (clicks) and Describe (text) selections computed with SAM 3
//! (`lightcraft-segment`, cargo feature `sam`; the desktop app enables it).
//!
//! **Nothing requires the model.** It is not part of LightCraft (SAM License); the user
//! downloads it when they first use an AI mask and agree to (`segment.model.download`), or
//! puts the files in the model folder themselves. Without it, AI mask requests fail with a
//! clear "not installed" error; renders, exports and every other feature never touch it
//! (stored segmentations are plain data in the develop settings).
//!
//! The model sees the photo as developed, uncropped and without masks, at 1008 px — the frame
//! mask coordinates live in — so a stored segmentation lines up with the photo at any size.
//! Everything that touches the model (loading it, rendering and encoding the photo, clicks,
//! descriptions, detail passes) runs on one worker thread ([`worker`]); the session talks to it
//! over channels and never waits on a lock. With [`Segmenter::background`] (the desktop app)
//! commands return at once and [`Session::segment_poll`] applies the results; without it (CLI,
//! MCP, tests) they wait for the worker.

#[cfg(feature = "sam")]
mod download;
mod paste;
#[cfg(feature = "sam")]
mod worker;

use std::path::PathBuf;

use lightcraft_catalog::PhotoId;
use lightcraft_develop::{MaskShape, SegMask};
use lightcraft_geom::Point;

use crate::Session;

/// Long edge of the image the model sees.
pub const INPUT_EDGE: usize = 1008;
/// Download size of the model (`model.safetensors`; the tokenizer files add ~2 MB).
pub const MODEL_BYTES: u64 = 3_439_938_512;
/// The model's licence (not LightCraft's): shown before downloading.
pub const LICENSE_NAME: &str = "SAM License (Meta)";
pub const LICENSE_URL: &str = "https://github.com/facebookresearch/sam3/blob/main/LICENSE";
/// How errors about a missing model start (frontends decide on [`crate::ErrorKind::ModelMissing`], not on this text).
pub const NOT_INSTALLED: &str = "The SAM 3 model is not installed";
/// The text of a Describe selection Find Subject (and the Subject / Background masks) made: the
/// concepts it looks for (`lightcraft_segment::SUBJECT_CONCEPTS`), so a frontend can name it.
pub const SUBJECT_PROMPT: &str = "person, animal";
/// Longest a waiting command (CLI, MCP) waits for the model (loading on a CPU can take minutes).
#[cfg_attr(not(feature = "sam"), allow(dead_code))]
const WAIT: std::time::Duration = std::time::Duration::from_secs(15 * 60);
/// Most clicks one Object selection takes (the model's prompt grows with each).
pub const MAX_CLICKS: usize = 64;

/// One click of an Object selection (normalized image coordinates).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Click {
    pub at: Point,
    pub include: bool,
}

/// What a request's result is for (how [`Session::segment_poll`] applies it).
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(not(feature = "sam"), allow(dead_code))]
pub(crate) enum Tag {
    /// A command waiting for the result itself.
    Wait,
    /// Load the model and encode the photo ahead of the first click.
    Prepare,
    /// Object clicks on component `comp` of mask `mask`; with `request`, the object at the point of
    /// that Find Subject request.
    Clicks { photo: PhotoId, mask: u32, comp: usize, hint: Vec<Point>, exclude: Vec<Point>, request: Option<u64> },
    /// A Describe selection: a new mask (`mask: None`) or a component combined by `op`.
    NewPrompt { photo: PhotoId, mask: Option<u32>, op: String, name: Option<String>, text: String, invert: bool },
    /// A zoomed-in pass for a component, computed from `shape` (without its detail).
    Detail { photo: PhotoId, mask: u32, comp: usize, shape: MaskShape },
    /// Find Subject for component `comp` of mask `mask` (an Object waiting for it): the people /
    /// animals found become a "person" Describe selection; none, the object at `point`.
    Subject { photo: PhotoId, mask: u32, comp: usize, point: Point, request: u64 },
}

/// The model input: 8-bit RGB.
#[cfg_attr(not(feature = "sam"), allow(dead_code))]
pub(crate) struct Input {
    rgb: Vec<u8>,
    w: usize,
    h: usize,
}

/// What a detail pass re-runs.
#[derive(Clone)]
#[cfg_attr(not(feature = "sam"), allow(dead_code))]
pub(crate) enum Prompt {
    Clicks(Vec<Click>),
    Text(String),
}

/// Object clicks sent to the worker and not applied yet (background mode): further clicks add
/// to these, and the loupe shows them.
#[derive(Clone, Debug, PartialEq)]
pub struct PendingClicks {
    pub photo: PhotoId,
    pub mask: u32,
    pub comp: usize,
    pub hint: Vec<Point>,
    pub exclude: Vec<Point>,
    /// The component index the request carries: `comp` moves up when an earlier component of the
    /// mask goes (a failed Subject / Background), the request's tag doesn't.
    sent_as: usize,
    /// The Find Subject request these clicks finish (the object at its point, when no person or
    /// animal was found): their result fills or removes what waits for it.
    request: Option<u64>,
}

/// A Find Subject request still running ([`Session::segment_subject_later`]). What waits for it
/// is an Object without clicks or selection whose `subject` is the request's number, in the
/// photo's settings and in every copy of them that undo, redo or History brings back.
#[cfg(feature = "sam")]
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct SubjectFill {
    pub photo: PhotoId,
    /// For the Subject / Background tiles: the component's inversion once filled (Background's
    /// is set only then, so the waiting, empty component doesn't select the whole photo), and a
    /// failed request removes the waiting component. `None` (Lens Blur's Find Subject): neither.
    pub invert: Option<bool>,
}

/// What a Find Subject request found for the components waiting for it.
#[cfg(feature = "sam")]
enum Found {
    /// The people / animals (Lens Blur's too), or a Subject / Background tile's object at the point.
    Subject(SegMask),
    /// Lens Blur's object at the point: its clicks.
    Object(Vec<Point>, Vec<Point>, SegMask),
}

/// Whether `c` waits for the Find Subject `request`.
#[cfg(feature = "sam")]
fn waits_for(c: &lightcraft_develop::MaskComponent, request: u64) -> bool {
    matches!(&c.shape, MaskShape::Object { hint, seg: None, subject: Some(r), .. } if hint.is_empty() && *r == request)
}

/// Fill what waits for `request` in `d` with `found` (and the request's `invert`), or without it
/// take it out (with its mask when that was its only component). `None` when nothing in `d`
/// waits for it; otherwise its mask id and component index, and when it was taken out whether its
/// mask went too.
#[cfg(feature = "sam")]
fn settle_in(
    d: &mut lightcraft_develop::DevelopSettings,
    request: u64,
    found: Option<&Found>,
    invert: Option<bool>,
) -> Option<(u32, usize, Option<bool>)> {
    let (i, comp) = d.masks.iter().enumerate().find_map(|(i, m)| Some((i, m.components.iter().position(|c| waits_for(c, request))?)))?;
    let m = d.masks.get_mut(i)?;
    let mask = m.id;
    match found {
        Some(found) => {
            let c = m.components.get_mut(comp)?;
            let MaskShape::Object { edge, .. } = c.shape else { return None };
            c.shape = match found {
                Found::Subject(seg) => MaskShape::Prompt { text: SUBJECT_PROMPT.to_string(), seg: Some(seg.clone()), detail: Vec::new(), edge },
                Found::Object(hint, exclude, seg) => MaskShape::Object {
                    hint: hint.clone(),
                    exclude: exclude.clone(),
                    seg: Some(seg.clone()),
                    detail: Vec::new(),
                    edge,
                    subject: None,
                },
            };
            c.invert = invert.unwrap_or(c.invert);
            Some((mask, comp, None))
        }
        None => {
            m.components.remove(comp);
            let gone = m.components.is_empty();
            if gone {
                d.masks.remove(i);
            }
            Some((mask, comp, Some(gone)))
        }
    }
}

/// Whether something in `d` waits for the Find Subject `request`.
#[cfg(feature = "sam")]
fn holds(d: &lightcraft_develop::DevelopSettings, request: u64) -> bool {
    d.masks.iter().any(|m| m.components.iter().any(|c| waits_for(c, request)))
}

/// `f` on every copy of photo `id`'s settings that `op` brings back and that holds the Find Subject
/// `request`: its settings and its History steps, through nested batches. The others stay shared.
#[cfg(feature = "sam")]
fn settle_op(op: &mut lightcraft_catalog::Op, id: PhotoId, request: u64, f: &mut dyn FnMut(&mut lightcraft_develop::DevelopSettings)) {
    use lightcraft_catalog::Op;
    let mut settle = |d: &mut std::sync::Arc<lightcraft_develop::DevelopSettings>| {
        if holds(d, request) {
            f(std::sync::Arc::make_mut(d));
        }
    };
    match op {
        Op::SetDevelop { id: p, settings, .. } if *p == id => settle(settings),
        Op::SetHistory { id: p, history } if *p == id => history.iter_mut().for_each(|h| settle(&mut h.settings)),
        Op::PushHistory { id: p, step } if *p == id => settle(&mut step.settings),
        Op::Batch { ops } => ops.iter_mut().for_each(|o| settle_op(o, id, request, f)),
        _ => {}
    }
}

/// What [`Session::segment_poll`] did.
#[derive(Debug, Default)]
pub struct Polled {
    /// A mask changed.
    pub changed: bool,
    /// Errors and notices from background work, for the user.
    pub messages: Vec<String>,
    /// A mask that got a new selection (worth a detail pass).
    pub refine: Option<u32>,
    /// A Describe selection that was found put one more mask past the photo's limit ([`Session::masks_past_limit`]).
    /// Not set by a finished paste.
    /// Set when the poll ends, and only if such a mask is still past the limit then (a later failure in the same poll can
    /// take a waiting mask away and let it fall back within the limit).
    pub past_limit: bool,
    /// The masks that went past the limit in this poll, to check again when it ends.
    /// (Working data of `segment_poll`: empty in what it returns.)
    pub added_past_limit: Vec<(PhotoId, u32)>,
}

/// The model download (`segment.model.*`).
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize)]
pub struct DownloadStatus {
    pub running: bool,
    pub done: u64,
    pub total: u64,
    pub file: String,
    pub error: Option<String>,
    /// The last download was cancelled (it resumes next time): decide on this, not on `error`'s text.
    pub cancelled: bool,
    pub finished: bool,
}

/// Where SAM 3 runs (Settings ▸ Performance ▸ AI masks; `segment.settings {runOn}`, kept in
/// [`Segmenter::settings_file`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RunOn {
    /// The GPU when there is one: Metal on macOS, elsewhere the image encoder through wgpu unless
    /// the GPU is switched off ("Use the GPU for rendering", `LIGHTCRAFT_GPU=0`, …).
    #[default]
    Auto,
    /// The CPU for all of it, on every platform (on macOS candle's CPU device instead of Metal).
    Cpu,
}

impl RunOn {
    pub fn parse(name: &str) -> Option<RunOn> {
        match name {
            "auto" => Some(RunOn::Auto),
            "cpu" => Some(RunOn::Cpu),
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            RunOn::Auto => "auto",
            RunOn::Cpu => "cpu",
        }
    }
}

/// Why the model runs on the CPU when [`RunOn::Cpu`] is chosen (`segment.model.status` →
/// `backend.fallback`).
pub const CPU_CHOSEN: &str = "the CPU is chosen in Settings (AI masks)";

/// The settings file's contents (`sam3-settings.json`).
#[derive(Default, serde::Serialize, serde::Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Settings {
    /// `auto` or `cpu` (`None` or anything else: `auto`).
    run_on: Option<String>,
}

/// The model (on its worker thread), the download, and AI mask requests in flight.
pub struct Segmenter {
    /// Where the `facebook/sam3` files live (set by the app; `None`: no AI masks).
    pub dir: Option<PathBuf>,
    /// The user's list of download mirrors (one base URL per line), if any.
    pub mirrors_file: Option<PathBuf>,
    /// Where [`Segmenter::run_on`] is kept (`<config>/models/sam3-settings.json` in the app; `None`:
    /// only for this session).
    pub settings_file: Option<PathBuf>,
    run_on: RunOn,
    /// Run requests in the background and apply them in [`Session::segment_poll`] (the
    /// desktop app); otherwise commands wait for their result (CLI, MCP, tests).
    pub background: bool,
    /// The clicks on their way, the newest for each component (a fallback's clicks for a
    /// waiting Subject / Background component don't replace another component's).
    pending: Vec<PendingClicks>,
    /// The Find Subject requests running, by number: what waits for one holds its number
    /// (`MaskShape::Object::subject`), so a result finds it wherever it is, and nothing else.
    #[cfg(feature = "sam")]
    subjects: std::collections::HashMap<u64, SubjectFill>,
    #[cfg(feature = "sam")]
    next_request: u64,
    messages: Vec<String>,
    #[cfg(feature = "sam")]
    paste: Option<paste::Pending>,
    #[cfg(feature = "sam")]
    paste_queue: std::collections::VecDeque<paste::Pending>,
    /// Selections pastes computed, reused by identical ones.
    #[cfg(feature = "sam")]
    memo: paste::Memo,
    #[cfg(feature = "sam")]
    worker: worker::Worker,
    #[cfg(feature = "sam")]
    download: download::Downloader,
    #[cfg(feature = "sam")]
    results: (std::sync::mpsc::Sender<worker::Outcome>, std::sync::mpsc::Receiver<worker::Outcome>),
}

// (derivable only without the `sam` feature: the results channel has no Default)
#[allow(clippy::derivable_impls)]
impl Default for Segmenter {
    fn default() -> Self {
        Segmenter {
            dir: None,
            mirrors_file: None,
            settings_file: None,
            run_on: RunOn::Auto,
            background: false,
            pending: Vec::new(),
            #[cfg(feature = "sam")]
            subjects: std::collections::HashMap::new(),
            #[cfg(feature = "sam")]
            next_request: 0,
            messages: Vec::new(),
            #[cfg(feature = "sam")]
            paste: None,
            #[cfg(feature = "sam")]
            paste_queue: std::collections::VecDeque::new(),
            #[cfg(feature = "sam")]
            memo: paste::Memo::default(),
            #[cfg(feature = "sam")]
            worker: worker::Worker::default(),
            #[cfg(feature = "sam")]
            download: download::Downloader::default(),
            #[cfg(feature = "sam")]
            results: std::sync::mpsc::channel(),
        }
    }
}

impl Segmenter {
    /// Whether this build can compute AI masks at all.
    pub const AVAILABLE: bool = cfg!(feature = "sam");

    /// Where SAM 3 runs: the user's choice.
    pub fn run_on(&self) -> RunOn {
        self.run_on
    }

    /// Read the choice of where SAM 3 runs from [`Segmenter::settings_file`] (a missing or damaged
    /// file is [`RunOn::Auto`]).
    pub fn load_settings(&mut self) {
        let read = self.settings_file.as_deref().and_then(|f| crate::denoise::read_capped(f, 4096));
        let st: Settings = read.and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        self.run_on = st.run_on.as_deref().and_then(RunOn::parse).unwrap_or_default();
    }

    /// Choose where SAM 3 runs, and keep the choice in [`Segmenter::settings_file`]. A loaded model
    /// moves at its next request (it loads again).
    pub fn set_run_on(&mut self, run_on: RunOn) -> Result<(), String> {
        if let Some(f) = &self.settings_file {
            if let Some(parent) = f.parent() {
                std::fs::create_dir_all(parent).map_err(|e| format!("could not create {}: {e}", parent.display()))?;
            }
            let st = Settings { run_on: Some(run_on.name().to_string()) };
            crate::denoise::write_atomic(f, &serde_json::to_vec_pretty(&st).map_err(|e| e.to_string())?)?;
        }
        self.run_on = run_on;
        Ok(())
    }

    pub fn remote_endpoint(&self) -> Option<String> {
        #[cfg(feature = "sam")]
        return lightcraft_segment::remote::configured();
        #[cfg(not(feature = "sam"))]
        None
    }

    /// Whether the local model files are in place.
    pub fn installed(&self) -> bool {
        #[cfg(feature = "sam")]
        if let Some(dir) = &self.dir {
            return lightcraft_segment::is_model_dir(dir);
        }
        false
    }

    /// Whether requests are queued or running (loading, analyzing the photo, a click…).
    pub fn busy(&self) -> bool {
        #[cfg(feature = "sam")]
        return self.worker.pending() > 0 || self.paste.is_some() || !self.paste_queue.is_empty();
        #[cfg(not(feature = "sam"))]
        false
    }

    /// Whether the slow part runs now: loading the model or analyzing a photo.
    pub fn analyzing(&self) -> bool {
        #[cfg(feature = "sam")]
        return self.worker.encoding();
        #[cfg(not(feature = "sam"))]
        false
    }

    /// Where the model runs and how long the last photo took (`segment.model.status` → `backend`):
    /// `{device, runtime, heads, fallback, encodeMs, analyzeMs}` (see `worker::Backend`; `device`
    /// is `null` until the model first loads, and `fallback` then says whether the GPU is switched
    /// off), or `null` in a build without AI masks.
    pub fn backend(&self) -> serde_json::Value {
        #[cfg(feature = "sam")]
        {
            let mut b = self.worker.backend();
            if b.device.is_none() {
                b.fallback = match self.run_on {
                    RunOn::Cpu => Some(CPU_CHOSEN.into()),
                    // macOS: Metal, unless the environment switches the GPU off (the preference is wgpu's)
                    RunOn::Auto if cfg!(target_os = "macos") => lightcraft_gpu::env_off_reason().map(Into::into),
                    RunOn::Auto => lightcraft_gpu::switched_off(),
                };
            }
            serde_json::to_value(b).unwrap_or_default()
        }
        #[cfg(not(feature = "sam"))]
        serde_json::Value::Null
    }

    /// Whether a zoomed-in detail pass is queued or running.
    pub fn detail_busy(&self) -> bool {
        #[cfg(feature = "sam")]
        return self.worker.detail() > 0;
        #[cfg(not(feature = "sam"))]
        false
    }

    /// Whether the model is in memory (it is unloaded after a while without use).
    pub fn loaded(&self) -> bool {
        #[cfg(feature = "sam")]
        return self.worker.loaded();
        #[cfg(not(feature = "sam"))]
        false
    }

    /// The newest clicks waiting for their segmentation.
    pub fn pending_clicks(&self) -> Option<&PendingClicks> {
        self.pending.last()
    }

    /// The clicks waiting for their segmentation for component `comp` of mask `mask` on `photo`.
    pub fn pending_clicks_at(&self, photo: PhotoId, mask: u32, comp: usize) -> Option<&PendingClicks> {
        self.pending.iter().find(|q| (q.photo, q.mask, q.comp) == (photo, mask, comp))
    }

    /// The model download's state.
    pub fn download_status(&self) -> DownloadStatus {
        #[cfg(feature = "sam")]
        {
            let s = self.download.status();
            DownloadStatus {
                running: s.running,
                done: s.done,
                total: s.total,
                file: s.file,
                error: s.error,
                cancelled: s.cancelled,
                finished: s.finished,
            }
        }
        #[cfg(not(feature = "sam"))]
        DownloadStatus::default()
    }

    /// Where the model is downloaded from, in order (the user's mirrors first).
    pub fn mirrors(&self) -> Vec<String> {
        #[cfg(feature = "sam")]
        {
            let env = std::env::var(lightcraft_segment::fetch::MIRRORS_ENV).ok();
            lightcraft_segment::fetch::mirrors(env.as_deref(), self.mirrors_file.as_deref())
        }
        #[cfg(not(feature = "sam"))]
        Vec::new()
    }

    /// The model folder, if the model is there; otherwise an error that says what to do.
    pub fn model_dir(&self) -> Result<PathBuf, String> {
        self.require_model().map_err(|e| e.to_string())
    }

    /// [`Segmenter::model_dir`] for commands: a model that is not installed (or still downloading) is
    /// [`crate::EngineError::ModelMissing`], so a frontend offers the download without reading the message.
    pub fn require_model(&self) -> crate::Result<PathBuf> {
        let other = |why: &str| crate::EngineError::Other(why.into());
        if !Self::AVAILABLE {
            return Err(other("AI masks are not available in this build"));
        }
        #[cfg(feature = "sam")]
        if lightcraft_segment::remote::configured().is_some() {
            return Ok(PathBuf::new());
        }
        let dir = self.dir.clone().ok_or_else(|| other("no folder is set for the SAM 3 model"))?;
        if self.installed() {
            return Ok(dir);
        }
        let d = self.download_status();
        let msg = if d.running {
            let pct = d.done.saturating_mul(100).checked_div(d.total).unwrap_or(0);
            format!("{NOT_INSTALLED} yet: it is downloading ({pct} %).")
        } else {
            format!(
                "{NOT_INSTALLED}. Download it (about {:.1} GB, {LICENSE_NAME}) when LightCraft offers it, with `segment.model.download {{\"acknowledged\": true}}`, or put model.safetensors, vocab.json and merges.txt in {}.",
                MODEL_BYTES as f64 / 1e9,
                dir.display()
            )
        };
        Err(crate::EngineError::ModelMissing { model: crate::AiModel::Sam3, msg })
    }

    /// Start downloading the model (on a background thread; see `segment.model.download`).
    /// `Ok(false)` when it is installed or downloading already.
    pub fn start_download(&self, activity: &crate::activity::Activity) -> Result<bool, String> {
        if !Self::AVAILABLE {
            return Err("AI masks are not available in this build".into());
        }
        let dir = self.dir.clone().ok_or("no folder is set for the SAM 3 model")?;
        if self.installed() {
            return Ok(false);
        }
        #[cfg(feature = "sam")]
        {
            let mirrors = self.mirrors();
            if mirrors.is_empty() {
                return Err(lightcraft_segment::fetch::no_mirrors_message());
            }
            self.download.start(lightcraft_segment::fetch::SAM3_FILES, mirrors, dir, lightcraft_segment::fetch::options(), activity, "SAM 3")
        }
        #[cfg(not(feature = "sam"))]
        {
            let _ = (dir, activity);
            Ok(false)
        }
    }

    /// Stop a running download (its partial files stay, to resume). False when none runs.
    pub fn cancel_download(&self) -> bool {
        #[cfg(feature = "sam")]
        return self.download.cancel();
        #[cfg(not(feature = "sam"))]
        false
    }
}

/// Mix `v` into a 64-bit hash.
#[cfg_attr(not(feature = "sam"), allow(dead_code))]
fn mix(h: u64, v: u64) -> u64 {
    (h ^ v).wrapping_mul(0x0100_0000_01b3).rotate_left(29)
}

/// Objects covering more than this much of the photo gain little from a zoomed pass.
const DETAIL_MAX_AREA: f64 = 0.4;

/// The part of the photo to zoom into for `seg`'s selection: its bounding box with a margin of
/// a quarter of its size, at least 12 % of the long edge, at most 2:1, inside the photo
/// (`aspect` = width / height). `None` when nothing is selected or it is most of the photo.
pub fn detail_region(seg: &SegMask, aspect: f64) -> Option<[f64; 4]> {
    let logits = seg.logits()?;
    let r = seg.bounds()?;
    let side = seg.side as usize;
    let (mut x0, mut y0, mut x1, mut y1) = (usize::MAX, usize::MAX, 0, 0);
    for (i, l) in logits.iter().enumerate() {
        if *l > 0.0 {
            let (x, y) = (i % side, i / side);
            (x0, y0, x1, y1) = (x0.min(x), y0.min(y), x1.max(x + 1), y1.max(y + 1));
        }
    }
    if x0 == usize::MAX {
        return None;
    }
    let (rw, rh) = (r[2] - r[0], r[3] - r[1]);
    let nx = |c: usize| r[0] + c as f64 / side as f64 * rw;
    let ny = |c: usize| r[1] + c as f64 / side as f64 * rh;
    let (bx0, by0, bx1, by1) = (nx(x0), ny(y0), nx(x1), ny(y1));
    if (bx1 - bx0) * (by1 - by0) > DETAIL_MAX_AREA {
        return None;
    }
    // in units of the photo's height: x × aspect
    let a = if aspect.is_finite() { aspect.clamp(0.1, 10.0) } else { 1.0 };
    let (cx, cy) = ((bx0 + bx1) / 2.0 * a, (by0 + by1) / 2.0);
    let size = ((bx1 - bx0) * a).max(by1 - by0);
    let m = 0.25 * size;
    let mut w = ((bx1 - bx0) * a + 2.0 * m).max(0.12 * a.max(1.0));
    let mut h = ((by1 - by0) + 2.0 * m).max(0.12 * a.max(1.0));
    w = w.max(h / 2.0).min(a);
    h = h.max(w / 2.0).min(1.0);
    let x = (cx - w / 2.0).clamp(0.0, (a - w).max(0.0));
    let y = (cy - h / 2.0).clamp(0.0, (1.0 - h).max(0.0));
    let out = [x / a, y, (x + w) / a, y + h];
    // a region nearly the whole photo isn't worth a second pass
    ((out[2] - out[0]) * (out[3] - out[1]) < 0.8).then_some(out)
}

/// `shape` without its detail patches (what a detail pass was computed from)
#[cfg_attr(not(feature = "sam"), allow(dead_code))]
fn strip_detail(mut shape: MaskShape) -> MaskShape {
    // (nor its edge setting: moving the slider meanwhile keeps the pass)
    if let MaskShape::Object { detail, edge, .. } | MaskShape::Prompt { detail, edge, .. } = &mut shape {
        detail.clear();
        *edge = 0.0;
    }
    shape
}

fn clicks_of(include: &[Point], exclude: &[Point]) -> Vec<Click> {
    include.iter().map(|p| Click { at: *p, include: true }).chain(exclude.iter().map(|p| Click { at: *p, include: false })).collect()
}

impl Session {
    /// The key and settings of photo `id` as the model sees it: its look without masks, uncropped
    /// and unflipped, and without lens corrections, Upright and Transform. Mask coordinates
    /// (clicks, stored selections) live on the photo before those (`Mask::on_photo`), so a
    /// selection stays on its content when they change, and changing them doesn't ask again.
    #[cfg_attr(not(feature = "sam"), allow(dead_code))]
    pub(crate) fn segment_key(&self, id: PhotoId) -> Option<(u64, lightcraft_develop::DevelopSettings)> {
        self.segment_key_for(id, &self.catalog.photo(id)?.develop)
    }

    /// Also used for a paste's proposed look, before any settings are committed.
    #[cfg_attr(not(feature = "sam"), allow(dead_code))]
    fn segment_key_for(&self, id: PhotoId, settings: &lightcraft_develop::DevelopSettings) -> Option<(u64, lightcraft_develop::DevelopSettings)> {
        let p = self.catalog.photo(id)?;
        let mut d = settings.clone();
        d.masks.clear();
        // (the crop doesn't show in the uncropped input: it doesn't ask again either)
        d.crop = Default::default();
        d.geometry = Default::default();
        d.optics.lens_profile = false;
        d.optics.distortion = 0.0;
        d.optics.remove_ca = false;
        d.optics.ca_red = 0.0;
        d.optics.ca_blue = 0.0;
        let content = crate::media::content_key(p);
        let mut h = mix(0xcbf2_9ce4_8422_2325, d.hash64());
        h = mix(h, id.0);
        for b in content.bytes() {
            h = mix(h, u64::from(b));
        }
        Some((h, d))
    }

    /// Clicks (in normalized photo coordinates) for the model.
    #[cfg(feature = "sam")]
    fn model_clicks(clicks: &[Click]) -> Vec<lightcraft_segment::Click> {
        clicks.iter().map(|c| lightcraft_segment::Click { x: c.at.x as f32, y: c.at.y as f32, positive: c.include }).collect()
    }

    /// A worker request about photo `id` (the render job for its model input goes along; the
    /// worker runs it only when its cache doesn't hold the photo). `region` renders that part
    /// of the photo, from a source sharp enough for it (detail passes).
    #[cfg(feature = "sam")]
    fn segment_job(
        &mut self,
        id: PhotoId,
        kind: worker::Kind,
        tag: Tag,
        reply: std::sync::mpsc::Sender<worker::Outcome>,
        region: Option<[f64; 4]>,
    ) -> Result<worker::Job, String> {
        let dir = self.segmenter.model_dir()?;
        // old masks go onto the photo first: the selection that comes back is in its coordinates
        if let Some(cur) = self.develop_of(id).filter(|d| d.masks.iter().any(|m| !m.on_photo)) {
            let mut on = (*cur).clone();
            self.attach_masks(id, &cur, &mut on);
            self.apply_silent(lightcraft_catalog::Op::SetDevelop { id, settings: std::sync::Arc::new(on), label: "Masks".into(), edited: None })
                .map_err(|e| e.to_string())?;
        }
        let (key, mut d) = self.segment_key(id).ok_or("no such photo")?;
        let p = self.catalog.photo(id).ok_or("no such photo")?.clone();
        let missing = match &p.source {
            lightcraft_catalog::Source::File { path } if !std::path::Path::new(path).exists() => Some(path.clone()),
            _ => None,
        };
        let render = match region {
            None => self.preview_job(id, INPUT_EDGE, INPUT_EDGE, false, &d).ok_or("no such photo")?,
            Some(region) => {
                d.crop.geometry =
                    lightcraft_geom::CropGeometry { rect: lightcraft_geom::Rect::new(region[0], region[1], region[2], region[3]), angle: 0.0 };
                d.crop.flip_h = false;
                d.crop.flip_v = false;
                d.geometry.constrain_crop = false;
                let mut job = self.preview_job(id, INPUT_EDGE, INPUT_EDGE, true, &d).ok_or("no such photo")?;
                let frac = (region[2] - region[0]).max(region[3] - region[1]).max(0.01);
                job.level = crate::media::SourceLevel::for_size((INPUT_EDGE as f64 / frac) as usize);
                job.source = self.media.source_ref(&p, job.level);
                job
            }
        };
        let cpu = self.segmenter.run_on == RunOn::Cpu;
        Ok(worker::Job { dir, cpu, key: if region.is_some() { 0 } else { key }, render: Some(render), missing, kind, tag, reply })
    }

    /// Send a request and wait for its result (CLI, MCP, tests; or when not in background mode).
    #[cfg(feature = "sam")]
    fn segment_wait(&mut self, id: PhotoId, kind: worker::Kind, region: Option<[f64; 4]>) -> Result<Option<SegMask>, String> {
        let (tx, rx) = std::sync::mpsc::channel();
        let job = self.segment_job(id, kind, Tag::Wait, tx, region)?;
        self.segmenter.worker.submit(job)?;
        match rx.recv_timeout(WAIT) {
            Ok(o) => {
                // (shown by the next poll in an app; logged anyway)
                self.segmenter.messages.extend(o.notice);
                o.result
            }
            Err(_) => Err("the AI model took too long; try again".into()),
        }
    }

    /// Send a request whose result [`Session::segment_poll`] applies.
    #[cfg(feature = "sam")]
    fn segment_queue(&mut self, id: PhotoId, kind: worker::Kind, tag: Tag, region: Option<[f64; 4]>) -> Result<(), String> {
        let reply = self.segmenter.results.0.clone();
        let job = self.segment_job(id, kind, tag, reply, region)?;
        self.segmenter.worker.submit(job)
    }

    /// Start preparing photo `id` for AI masks (load the model, encode the image), so the first
    /// click is fast. In background mode it returns at once.
    pub fn segment_prepare(&mut self, id: PhotoId) -> Result<(), String> {
        self.segmenter.model_dir()?;
        #[cfg(feature = "sam")]
        {
            if self.segmenter.background {
                return self.segment_queue(id, worker::Kind::Prepare, Tag::Prepare, None);
            }
            self.segment_wait(id, worker::Kind::Prepare, None)?;
        }
        #[cfg(not(feature = "sam"))]
        let _ = id;
        Ok(())
    }

    /// Segment the object `clicks` pick on photo `id`, waiting for the model.
    pub fn segment_clicks(&mut self, id: PhotoId, clicks: &[Click]) -> Result<SegMask, String> {
        self.segmenter.model_dir()?;
        if !clicks.iter().any(|c| c.include) {
            return Err("click the object to include it first".into());
        }
        if clicks.len() > MAX_CLICKS {
            return Err(format!("an Object selection takes at most {MAX_CLICKS} clicks"));
        }
        #[cfg(feature = "sam")]
        {
            self.segment_wait(id, worker::Kind::Clicks(Self::model_clicks(clicks)), None)?.ok_or_else(|| "nothing was selected".to_string())
        }
        #[cfg(not(feature = "sam"))]
        {
            let _ = id;
            Err("AI masks are not available in this build".into())
        }
    }

    /// Segment everything `text` describes on photo `id`, waiting for the model; `Ok(None)`
    /// when nothing matches.
    pub fn segment_text(&mut self, id: PhotoId, text: &str) -> Result<Option<SegMask>, String> {
        self.segmenter.model_dir()?;
        let text = text.trim();
        if text.is_empty() {
            return Err("describe what to select".into());
        }
        #[cfg(feature = "sam")]
        {
            self.segment_wait(id, worker::Kind::Text(text.to_string()), None)
        }
        #[cfg(not(feature = "sam"))]
        {
            let _ = id;
            Err("AI masks are not available in this build".into())
        }
    }

    /// Background mode: queue Object clicks for component `comp` of mask `mask`; the result
    /// (clicks and segmentation, one undo step) is applied by [`Session::segment_poll`].
    pub(crate) fn segment_clicks_later(&mut self, id: PhotoId, mask: u32, comp: usize, hint: Vec<Point>, exclude: Vec<Point>) -> Result<(), String> {
        self.queue_clicks(id, (mask, comp), hint, exclude, None)
    }

    /// [`Session::segment_clicks_later`], or with `request` the clicks that finish that Find Subject
    /// request (the object at its point).
    fn queue_clicks(
        &mut self,
        id: PhotoId,
        (mask, comp): (u32, usize),
        hint: Vec<Point>,
        exclude: Vec<Point>,
        request: Option<u64>,
    ) -> Result<(), String> {
        self.segmenter.model_dir()?;
        if hint.is_empty() {
            return Err("click the object to include it first".into());
        }
        #[cfg(feature = "sam")]
        {
            let clicks = Self::model_clicks(&clicks_of(&hint, &exclude));
            let tag = Tag::Clicks { photo: id, mask, comp, hint: hint.clone(), exclude: exclude.clone(), request };
            self.segment_queue(id, worker::Kind::Clicks(clicks), tag, None)?;
            // (newer clicks for the same component replace these; the worker drops the older request.
            // A Find Subject's own clicks and the user's are apart: each has its result to give)
            self.segmenter.pending.retain(|q| (q.photo, q.mask, q.comp, q.request) != (id, mask, comp, request));
            self.segmenter.pending.push(PendingClicks { photo: id, mask, comp, hint, exclude, sent_as: comp, request });
            Ok(())
        }
        #[cfg(not(feature = "sam"))]
        {
            let _ = (id, mask, comp, exclude, request);
            Err("AI masks are not available in this build".into())
        }
    }

    /// Background mode: queue a Describe selection; the mask (or component, combined by `op`
    /// into mask `mask`) is created by [`Session::segment_poll`] when something matches.
    pub(crate) fn segment_text_later(
        &mut self,
        id: PhotoId,
        mask: Option<u32>,
        op: &str,
        name: Option<String>,
        text: &str,
        invert: bool,
    ) -> Result<(), String> {
        self.segmenter.model_dir()?;
        let text = text.trim();
        if text.is_empty() {
            return Err("describe what to select".into());
        }
        #[cfg(feature = "sam")]
        {
            let tag = Tag::NewPrompt { photo: id, mask, op: op.to_string(), name, text: text.to_string(), invert };
            self.segment_queue(id, worker::Kind::Text(text.to_string()), tag, None)
        }
        #[cfg(not(feature = "sam"))]
        {
            let _ = (id, mask, op, name, invert);
            Err("AI masks are not available in this build".into())
        }
    }

    /// A new Find Subject request's number, for the Object without clicks or selection that waits
    /// for it (its `subject`) before [`Session::segment_subject_later`] sends it.
    pub(crate) fn new_subject_request(&mut self) -> u64 {
        #[cfg(feature = "sam")]
        {
            let request = self.segmenter.next_request;
            self.segmenter.next_request = request.wrapping_add(1);
            request
        }
        #[cfg(not(feature = "sam"))]
        0
    }

    /// Find Subject `request` on photo `id`, for the Object that waits for it
    /// ([`Session::new_subject_request`]): the photo's main people / animals
    /// ([`worker::Kind::Subject`]), those the camera's `focus` falls on when the file records it;
    /// when the subject is neither, the object at `point`. In background mode
    /// [`Session::segment_poll`] applies the result; otherwise it is applied before this returns.
    pub(crate) fn segment_subject_later(
        &mut self,
        id: PhotoId,
        request: u64,
        point: Point,
        focus: Option<Point>,
        invert: Option<bool>,
    ) -> Result<(), String> {
        self.segmenter.model_dir()?;
        #[cfg(feature = "sam")]
        {
            let (mask, comp) = self.waiting_place(id, request).ok_or("nothing waits for the subject")?;
            let kind = worker::Kind::Subject { focus: focus.map(|p| (p.x as f32, p.y as f32)) };
            self.segmenter.subjects.insert(request, SubjectFill { photo: id, invert });
            let tag = Tag::Subject { photo: id, mask, comp, point, request };
            if self.segmenter.background {
                return self.segment_queue(id, kind, tag, None);
            }
            let seg = self.segment_wait(id, kind, None)?;
            let mut polled = Polled::default();
            self.apply_outcome(worker::Outcome { tag, result: Ok(seg), superseded: false, notice: None }, &mut polled);
            match polled.messages.into_iter().next() {
                Some(e) => Err(e),
                None => Ok(()),
            }
        }
        #[cfg(not(feature = "sam"))]
        {
            let _ = (id, request, point, focus, invert);
            Err("AI masks are not available in this build".into())
        }
    }

    /// Start a zoomed-in pass for component `comp` of mask `mask` on photo `id` (an Object or
    /// Describe selection): the photo around the selection is rendered at a higher resolution
    /// and segmented again. In background mode [`Session::segment_poll`] applies the result;
    /// otherwise it is applied before this returns. `Ok(false)` when there is nothing to
    /// refine (no selection yet, or it is most of the photo) or a pass is running already.
    pub fn segment_detail(&mut self, id: PhotoId, mask: u32, comp: usize) -> Result<bool, String> {
        self.segmenter.model_dir()?;
        let d = self.develop_of(id).ok_or("no such photo")?;
        let shape = d.masks.iter().find(|m| m.id == mask).and_then(|m| m.components.get(comp)).map(|c| c.shape.clone()).ok_or("no such mask")?;
        let (seg, prompt) = match &shape {
            // (a document with absurdly many clicks isn't run through the model)
            MaskShape::Object { hint, exclude, seg: Some(seg), .. } if !hint.is_empty() && hint.len() + exclude.len() <= MAX_CLICKS => {
                (seg.clone(), Prompt::Clicks(clicks_of(hint, exclude)))
            }
            MaskShape::Prompt { text, seg: Some(seg), .. } => (seg.clone(), Prompt::Text(text.clone())),
            _ => return Ok(false),
        };
        let p = self.catalog.photo(id).ok_or("no such photo")?;
        let (pw, ph) = (f64::from(p.width.max(1)), f64::from(p.height.max(1)));
        let aspect = if d.orientation.swaps_axes() { ph / pw } else { pw / ph };
        let Some(region) = detail_region(&seg, aspect) else { return Ok(false) };
        #[cfg(feature = "sam")]
        {
            let kind = worker::Kind::Detail { prompt, region };
            let tag = Tag::Detail { photo: id, mask, comp, shape: strip_detail(shape) };
            if self.segmenter.background {
                if self.segmenter.detail_busy() {
                    return Ok(false);
                }
                self.segment_queue(id, kind, tag, Some(region))?;
            } else {
                let patch = self.segment_wait(id, kind, Some(region))?;
                let outcome = worker::Outcome { tag, result: Ok(patch), superseded: false, notice: None };
                let mut polled = Polled::default();
                self.apply_outcome(outcome, &mut polled);
            }
            Ok(true)
        }
        #[cfg(not(feature = "sam"))]
        {
            let _ = (prompt, region, mask);
            Ok(false)
        }
    }

    /// Where in photo `id`'s settings an Object waits for the Find Subject `request`: (mask id,
    /// component index).
    #[cfg(feature = "sam")]
    fn waiting_place(&self, id: PhotoId, request: u64) -> Option<(u32, usize)> {
        let d = self.develop_of(id)?;
        d.masks.iter().find_map(|m| Some((m.id, m.components.iter().position(|c| waits_for(c, request))?)))
    }

    /// The Find Subject `request` is over: what waits for it is filled with what it `found`, in
    /// the photo's settings and in every copy of them that undo, redo, History or a running drag
    /// brings back. When it found nothing or failed, a Subject / Background tile's component is
    /// removed (with its mask when it was the only one) so nothing half-made stays; Lens Blur's
    /// Find Subject (`invert` `None`) keeps its waiting mask, as before, and so does a request waited
    /// for in the foreground, whose caller undoes the whole mask or component itself. Not an undo
    /// or History step of its own: the result belongs to the step that asked for it.
    #[cfg(feature = "sam")]
    fn settle_subject(&mut self, request: u64, found: Option<Found>, polled: &mut Polled) {
        use lightcraft_catalog::Op;
        use std::sync::Arc;
        let Some(fill) = self.segmenter.subjects.remove(&request) else { return };
        if found.is_none() && (fill.invert.is_none() || !self.segmenter.background) {
            return;
        }
        let photo = fill.photo;
        let mut settle = |d: &mut lightcraft_develop::DevelopSettings| {
            settle_in(d, request, found.as_ref(), fill.invert);
        };
        for e in self.undo.iter_mut().chain(self.redo.iter_mut()) {
            settle_op(&mut e.op, photo, request, &mut settle);
        }
        if let Some(i) = self.interaction.as_mut().filter(|i| i.photo == photo) {
            for d in std::iter::once(&mut i.original).chain(i.superseded.as_mut().map(|s| &mut s.0)) {
                if holds(d, request) {
                    settle(Arc::make_mut(d));
                }
            }
        }
        let Some(p) = self.catalog.photo(photo) else { return };
        let mut history = p.history.clone();
        let mut d = (*p.develop).clone();
        let edited = p.edited.clone();
        if history.iter().any(|h| holds(&h.settings, request)) {
            history.iter_mut().filter(|h| holds(&h.settings, request)).for_each(|h| settle(Arc::make_mut(&mut h.settings)));
            match self.apply_system(Op::SetHistory { id: photo, history }) {
                Ok(()) => polled.changed = true,
                Err(e) => polled.messages.push(e.to_string()),
            }
        }
        let Some((mask, comp, taken)) = settle_in(&mut d, request, found.as_ref(), fill.invert) else { return };
        let op = Op::SetDevelop { id: photo, settings: Arc::new(d), label: "Find Subject".into(), edited };
        // (during a drag on the photo, one more of its previews: the drag's end commits it over its
        // start, settled above)
        let done = if self.interaction.as_ref().is_some_and(|i| i.photo == photo) { self.apply_silent(op) } else { self.apply_system(op) };
        if let Err(e) = done {
            return polled.messages.push(e.to_string());
        }
        polled.changed = true;
        let Some(gone) = taken else {
            // (a Subject's selection is not refined by a zoomed-in pass, which would ask for people again)
            if matches!(found, Some(Found::Object(..))) {
                polled.refine = Some(mask);
            }
            return;
        };
        if gone && self.active_mask == Some(mask) {
            self.active_mask = None;
        }
        // the clicks on their way for the mask's later components: those moved up one (with the
        // mask gone, they have nothing to go to)
        self.segmenter.pending.retain(|q| !(gone && q.photo == photo && q.mask == mask));
        for q in self.segmenter.pending.iter_mut().filter(|q| q.photo == photo && q.mask == mask && q.comp > comp) {
            q.comp -= 1;
        }
    }

    /// Apply finished background requests (to masks that haven't changed since) and collect
    /// their messages. Cheap when nothing is pending: call it every frame.
    pub fn segment_poll(&mut self) -> Polled {
        #[cfg_attr(not(feature = "sam"), allow(unused_mut))]
        let mut polled = Polled { messages: std::mem::take(&mut self.segmenter.messages), ..Default::default() };
        #[cfg(feature = "sam")]
        {
            // (before draining: a worker that is idle now has sent everything)
            let idle = self.segmenter.worker.pending() == 0;
            let done: Vec<worker::Outcome> = self.segmenter.results.1.try_iter().collect();
            for o in done {
                self.apply_outcome(o, &mut polled);
            }
            // clicks whose request was lost (the worker restarted) aren't pending forever (but not
            // clicks a result just queued, the fallback of a Subject: the worker is busy again)
            // (a paste waiting on its own reply is not one of these clicks' replies)
            if idle && self.segmenter.worker.pending() == 0 {
                self.segmenter.pending.clear();
            }
            self.poll_mask_paste(&mut polled);
            // (only now: a later outcome of this poll can have removed the mask again)
            let added = std::mem::take(&mut polled.added_past_limit);
            polled.past_limit = added.into_iter().any(|(photo, mask)| self.masks_past_limit(photo).contains(&mask));
        }
        polled
    }

    #[cfg(feature = "sam")]
    fn apply_outcome(&mut self, o: worker::Outcome, polled: &mut Polled) {
        if o.superseded {
            return;
        }
        polled.messages.extend(o.notice);
        match o.tag {
            Tag::Wait => {}
            Tag::Prepare => {
                if let Err(e) = o.result {
                    polled.messages.push(e);
                }
            }
            Tag::Clicks { photo, mask, comp: sent_as, hint, exclude, request } => {
                let same = |q: &PendingClicks| {
                    (q.photo, q.mask, q.sent_as, q.request) == (photo, mask, sent_as, request) && q.hint == hint && q.exclude == exclude
                };
                let Some(at) = self.segmenter.pending.iter().position(same) else {
                    return; // newer clicks are on their way
                };
                let latest = self.segmenter.pending.remove(at);
                // Find Subject's object at the point: it settles what waits for the request
                if let Some(request) = request {
                    let Some(fill) = self.segmenter.subjects.get(&request).copied() else { return };
                    let found = match o.result {
                        // (a Subject / Background tile's object at the point is stored as its subject, so the
                        // Masks list and the effect memory read it as Subject / Background)
                        Ok(Some(seg)) if fill.invert.is_some() => Some(Found::Subject(seg)),
                        Ok(Some(seg)) => Some(Found::Object(latest.hint, latest.exclude, seg)),
                        Ok(None) => {
                            if fill.invert.is_some() {
                                polled.messages.push("Nothing was found to select in this photo.".into());
                            }
                            None
                        }
                        Err(e) => {
                            polled.messages.push(e);
                            None
                        }
                    };
                    return self.settle_subject(request, found, polled);
                }
                // (where the component is now: an earlier one may have gone since)
                let comp = latest.comp;
                let Some(d) = self.develop_of(photo) else { return };
                // clicks on a component that waits for Find Subject take its place, with its inversion;
                // the request still settles the steps before them
                let waits = d.masks.iter().find(|m| m.id == mask).and_then(|m| m.components.get(comp)).and_then(|c| match &c.shape {
                    MaskShape::Object { hint, seg: None, subject: Some(r), .. } if hint.is_empty() => Some(*r),
                    _ => None,
                });
                let fill = waits.and_then(|r| Some((r, self.segmenter.subjects.get(&r).copied().filter(|f| f.photo == photo)?)));
                let seg = match o.result {
                    Ok(Some(seg)) => seg,
                    Ok(None) => {
                        return fill.into_iter().for_each(|(r, f)| {
                            self.settle_subject(r, None, polled);
                            if f.invert.is_some() {
                                polled.messages.push("Nothing was found to select in this photo.".into());
                            }
                        });
                    }
                    Err(e) => {
                        fill.into_iter().for_each(|(r, _)| self.settle_subject(r, None, polled));
                        return polled.messages.push(e);
                    }
                };
                let mut d = (*d).clone();
                let Some(c) = d.masks.iter_mut().find(|m| m.id == mask).and_then(|m| m.components.get_mut(comp)) else { return };
                let MaskShape::Object { edge, .. } = c.shape else { return };
                c.shape = MaskShape::Object { hint: latest.hint, exclude: latest.exclude, seg: Some(seg), detail: vec![], edge, subject: None };
                if let Some(invert) = fill.and_then(|(_, f)| f.invert) {
                    c.invert = invert;
                }
                match self.set_develop(photo, d, "Object Mask") {
                    Ok(()) => {
                        polled.changed = true;
                        polled.refine = Some(mask);
                    }
                    Err(e) => polled.messages.push(e.to_string()),
                }
            }
            Tag::NewPrompt { photo, mask, op, name, text, invert } => {
                let seg = match o.result {
                    Ok(Some(seg)) => seg,
                    Ok(None) => return polled.messages.push(format!("Nothing matching “{text}” was found in this photo.")),
                    Err(e) => return polled.messages.push(e),
                };
                if self.active() != Some(photo) {
                    return polled.messages.push(format!("The photo changed before “{text}” was found; try again."));
                }
                let Ok(seg) = serde_json::to_value(seg) else { return };
                let mut p = serde_json::json!({"kind": "prompt", "text": text, "seg": seg, "invert": invert});
                if let Some(n) = name {
                    p["name"] = serde_json::json!(n);
                }
                let left_out = self.masks_past_limit(photo).len();
                let r = match mask {
                    None => self.execute("mask.add", &p),
                    Some(m) => {
                        if !self.develop_of(photo).is_some_and(|d| d.masks.iter().any(|x| x.id == m)) {
                            return polled.messages.push("The mask was removed before the selection was found.".into());
                        }
                        self.active_mask = Some(m);
                        p["op"] = serde_json::json!(op);
                        self.execute("mask.addComponent", &p)
                    }
                };
                match r {
                    Ok(_) => {
                        polled.changed = true;
                        polled.refine = self.active_mask;
                        if let Some(id) = self.active_mask.filter(|_| self.masks_past_limit(photo).len() > left_out) {
                            polled.added_past_limit.push((photo, id));
                        }
                    }
                    Err(e) => polled.messages.push(e.to_string()),
                }
            }
            Tag::Subject { photo, mask, comp, point, request } => {
                // only a request still running: what waits for it is found by its number, wherever
                // it is (an earlier component removed meanwhile, the mask undone or clicked)
                let Some(fill) = self.segmenter.subjects.get(&request).copied() else { return };
                let found = match o.result {
                    Ok(Some(seg)) => Found::Subject(seg),
                    // neither a person nor an animal: the object at the point, whose clicks finish
                    // the request (where it waits now; undone, at the place it was asked for)
                    Ok(None) if self.segmenter.background => {
                        let (mask, comp) = self.waiting_place(photo, request).unwrap_or((mask, comp));
                        if let Err(e) = self.queue_clicks(photo, (mask, comp), vec![point], Vec::new(), Some(request)) {
                            self.settle_subject(request, None, polled);
                            polled.messages.push(e);
                        }
                        return;
                    }
                    Ok(None) => match self.segment_clicks(photo, &clicks_of(&[point], &[])) {
                        Ok(seg) if fill.invert.is_some() => Found::Subject(seg),
                        Ok(seg) => Found::Object(vec![point], Vec::new(), seg),
                        Err(e) => {
                            self.settle_subject(request, None, polled);
                            return polled.messages.push(e);
                        }
                    },
                    Err(e) => {
                        self.settle_subject(request, None, polled);
                        return polled.messages.push(e);
                    }
                };
                self.settle_subject(request, Some(found), polled);
            }
            Tag::Detail { photo, mask, comp, shape } => {
                let patch = match o.result {
                    Ok(Some(p)) => p,
                    Ok(None) => return,
                    Err(e) => return log::warn!("SAM 3 detail pass: {e}"),
                };
                let Some(d) = self.develop_of(photo) else { return };
                let mut d = (*d).clone();
                let Some(c) = d.masks.iter_mut().find(|m| m.id == mask).and_then(|m| m.components.get_mut(comp)) else { return };
                if strip_detail(c.shape.clone()) != shape {
                    return; // clicked again meanwhile: a newer pass will follow
                }
                match &mut c.shape {
                    MaskShape::Object { detail, .. } | MaskShape::Prompt { detail, .. } => *detail = vec![patch],
                    _ => return,
                }
                match self.set_develop(photo, d, "AI Mask Detail") {
                    Ok(()) => polled.changed = true,
                    Err(e) => log::warn!("AI mask detail: {e}"),
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(feature = "sam")]
    #[test]
    fn completed_sky_requests_keep_the_component_operation_and_do_not_make_empty_masks() {
        use serde_json::json;
        let mut s = Session::with_demo();
        let photo = s.active().unwrap();
        let seg = seg_box(4, 0, 0, 4, 2);
        let tag = |mask, op: &str, invert| Tag::NewPrompt { photo, mask, op: op.into(), name: Some("Sky".into()), text: "sky".into(), invert };
        let mut polled = Polled::default();
        s.apply_outcome(worker::Outcome { tag: tag(None, "add", false), result: Ok(None), superseded: false, notice: None }, &mut polled);
        assert!(s.develop_of(photo).unwrap().masks.is_empty());
        assert!(polled.messages.iter().any(|m| m.contains("Nothing matching")));
        s.apply_outcome(
            worker::Outcome { tag: tag(None, "add", false), result: Ok(Some(seg.clone())), superseded: false, notice: None },
            &mut polled,
        );
        assert!(polled.changed);
        let d = s.develop_of(photo).unwrap();
        assert_eq!(d.masks[0].name, "Sky");
        assert!(matches!(&d.masks[0].components[0].shape, MaskShape::Prompt { text, seg: Some(stored), .. } if text == "sky" && stored == &seg));
        for op in ["add", "subtract", "intersect"] {
            s.apply_outcome(
                worker::Outcome { tag: tag(Some(1), op, true), result: Ok(Some(seg.clone())), superseded: false, notice: None },
                &mut polled,
            );
            let d = s.develop_of(photo).unwrap();
            let c = d.masks[0].components.last().unwrap();
            assert_eq!(serde_json::to_value(c.op).unwrap(), json!(op));
            assert!(c.invert);
            assert!(matches!(&c.shape, MaskShape::Prompt { text, seg: Some(_), .. } if text == "sky"));
        }
    }

    #[cfg(feature = "sam")]
    #[test]
    fn a_worker_notice_reaches_the_user_with_the_result() {
        // the job after which the model runs on the CPU (the GPU failed) says so
        let mut s = Session::with_demo();
        let notice = Some(worker::GPU_FAILED.to_string());
        s.segmenter.results.0.send(worker::Outcome { tag: Tag::Prepare, result: Ok(None), superseded: false, notice }).unwrap();
        let polled = s.segment_poll();
        assert_eq!(polled.messages, vec![worker::GPU_FAILED.to_string()]);
        assert!(s.segment_poll().messages.is_empty(), "once");
    }

    /// A folder that looks like an installed model (it can't load: inference fails).
    #[cfg(feature = "sam")]
    fn looks_installed(name: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("lc-sam3-subject-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("model.safetensors"), b"\x10\x00\x00\x00\x00\x00\x00\x00{not json at all}").unwrap();
        std::fs::write(d.join("vocab.json"), b"{}").unwrap();
        std::fs::write(d.join("merges.txt"), b"#version: 0.2\n").unwrap();
        d
    }

    /// With SAM 3, Subject and Background are an Object waiting for Find Subject's selection;
    /// Background is the same selection inverted, a component of a mask too. The people / animals
    /// found fill it as a Describe selection, the inversion kept.
    #[cfg(feature = "sam")]
    #[test]
    fn subject_and_background_wait_for_find_subject_and_background_is_inverted() {
        use lightcraft_develop::MaskOp;
        let dir = looks_installed("bg");
        for (kind, invert) in [("subject", false), ("background", true)] {
            let mut s = Session::with_demo();
            s.segmenter.background = true;
            s.segmenter.dir = Some(dir.clone());
            let id = s.active().unwrap();
            let r = s.execute("mask.add", &serde_json::json!({"kind": kind})).unwrap();
            assert_eq!(r["pending"], true, "{kind}: {r}");
            assert!(r.get("legacySubject").is_none());
            assert_eq!(r["subject"], "photo", "the demo photo records no focus point");
            let d = s.develop_of(id).unwrap();
            let (mask, c) = (d.masks[0].id, &d.masks[0].components[0]);
            assert!(matches!(&c.shape, MaskShape::Object { hint, seg: None, .. } if hint.is_empty()), "{kind}: {:?}", c.shape);
            // the people / animals found (the worker's own result, failing on this model, is a message)
            let point = Point::new(0.5, 0.5);
            // a newer request for the component: the worker's own (failing) result is now stale
            let MaskShape::Object { subject: Some(request), .. } = c.shape else { panic!("{kind}: waits for its request") };
            let fill = s.segmenter.subjects.get(&request).copied().expect("the request is recorded");
            assert_eq!(fill.invert, Some(invert), "{kind}: inverted once filled");
            assert!(!c.invert, "{kind}: not while it waits, so it selects nothing meanwhile");
            renumber(&mut s, id, request, 999);
            let tag = Tag::Subject { photo: id, mask, comp: 0, point, request: 999 };
            let found = seg_box(20, 5, 5, 15, 15);
            s.segmenter.results.0.send(worker::Outcome { tag, result: Ok(Some(found.clone())), superseded: false, notice: None }).unwrap();
            let start = std::time::Instant::now();
            loop {
                let _ = s.segment_poll();
                let c = s.develop_of(id).unwrap().masks[0].components[0].clone();
                if let MaskShape::Prompt { text, seg: Some(seg), .. } = &c.shape {
                    assert_eq!(text, SUBJECT_PROMPT);
                    assert_eq!(seg, &found);
                    assert_eq!(c.invert, invert, "{kind}: the inversion is kept");
                    break;
                }
                assert!(start.elapsed() < std::time::Duration::from_secs(30), "{kind}: never filled");
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
            // as a component: Subtract ▸ Background
            let r = s.execute("mask.addComponent", &serde_json::json!({"kind": kind, "op": "subtract"})).unwrap();
            assert_eq!(r["pending"], true);
            let d = s.develop_of(id).unwrap();
            let c = d.masks[0].components.last().unwrap();
            assert_eq!((c.op, c.invert), (MaskOp::Subtract, false), "{kind}: inverted only once filled");
            assert!(matches!(&c.shape, MaskShape::Object { hint, .. } if hint.is_empty()));
        }
        // No person or animal: the object at the point is asked for, and the clicks that asks for
        // stay pending (an idle worker at the poll doesn't lose them) for each waiting component,
        // so two fallbacks in flight both get their result; one that fails removes its component
        // and says so.
        let mut s = Session::with_demo();
        s.segmenter.background = true;
        s.segmenter.dir = Some(dir.clone());
        let id = s.active().unwrap();
        s.execute("mask.add", &serde_json::json!({"kind": "subject"})).unwrap();
        let mask = s.develop_of(id).unwrap().masks[0].id;
        s.execute("mask.addComponent", &serde_json::json!({"kind": "background", "op": "subtract"})).unwrap();
        let point = Point::new(0.5, 0.5);
        // (newer requests: the worker's own failing results are stale)
        for (comp, request) in [(0, 998), (1, 999)] {
            let MaskShape::Object { subject: Some(old), .. } = s.develop_of(id).unwrap().masks[0].components[comp].shape else { panic!() };
            renumber(&mut s, id, old, request);
        }
        for (comp, request) in [(0, 998), (1, 999)] {
            let tag = Tag::Subject { photo: id, mask, comp, point, request };
            s.segmenter.results.0.send(worker::Outcome { tag, result: Ok(None), superseded: false, notice: None }).unwrap();
        }
        let _ = s.segment_poll();
        for comp in [0, 1] {
            let clicks = s.segmenter.pending_clicks_at(id, mask, comp).expect("its clicks are pending");
            assert_eq!(
                (clicks.hint.as_slice(), clicks.request),
                (&[point][..], Some(998 + comp as u64)),
                "component {comp}: they finish its request"
            );
        }
        // the model can't run: both fail, each removes its component, and the user is told
        let start = std::time::Instant::now();
        let mut messages = Vec::new();
        while !s.develop_of(id).unwrap().masks.is_empty() {
            messages.extend(s.segment_poll().messages);
            assert!(start.elapsed() < std::time::Duration::from_secs(30), "never settled: {messages:?}");
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert!(messages.len() >= 2, "{messages:?}");
        assert!(s.segmenter.subjects.is_empty() && s.segmenter.pending_clicks().is_none());
        reset_forgets_a_waiting_subject(&mut s, id);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Reset Edits removes a waiting Subject mask: a plain Object mask that takes the freed id isn't
    /// filled by its request.
    #[cfg(feature = "sam")]
    fn reset_forgets_a_waiting_subject(s: &mut Session, id: PhotoId) {
        s.execute("mask.add", &serde_json::json!({"kind": "subject"})).unwrap();
        let (mask, shape) = s.develop_of(id).map(|d| (d.masks[0].id, d.masks[0].components[0].shape.clone())).unwrap();
        let MaskShape::Object { subject: Some(request), .. } = shape else { panic!("{shape:?}") };
        s.execute("develop.reset", &serde_json::json!({})).unwrap();
        assert!(s.develop_of(id).unwrap().masks.is_empty(), "the reset removed the mask");
        s.execute("mask.add", &serde_json::json!({"kind": "object"})).unwrap();
        let waiting = s.develop_of(id).unwrap().masks[0].clone();
        assert_eq!(waiting.id, mask, "the same id");
        let tag = Tag::Subject { photo: id, mask, comp: 0, point: Point::new(0.5, 0.5), request };
        s.segmenter.results.0.send(worker::Outcome { tag, result: Ok(Some(seg_box(20, 5, 5, 15, 15))), superseded: false, notice: None }).unwrap();
        let _ = s.segment_poll();
        assert_eq!(s.develop_of(id).unwrap().masks[0], waiting, "the Object mask is untouched");
    }

    /// Test only: Find Subject request `old` on photo `id` is now `new` (the worker's own result for
    /// `old` is then stale).
    #[cfg(feature = "sam")]
    fn renumber(s: &mut Session, id: PhotoId, old: u64, new: u64) {
        let fill = s.segmenter.subjects.remove(&old).unwrap();
        s.segmenter.subjects.insert(new, fill);
        let mut d = (*s.develop_of(id).unwrap()).clone();
        for c in d.masks.iter_mut().flat_map(|m| &mut m.components) {
            if let MaskShape::Object { subject: Some(r), .. } = &mut c.shape
                && *r == old
            {
                *r = new;
            }
        }
        s.set_develop(id, d, "test").unwrap();
    }

    /// An Object without clicks or selection waiting for Find Subject `request`.
    #[cfg(feature = "sam")]
    fn waiting(request: u64) -> MaskShape {
        MaskShape::Object { hint: vec![], exclude: vec![], seg: None, detail: vec![], edge: 0.0, subject: Some(request) }
    }

    /// A Subject result for a request that isn't the component's latest (its mask undone and a new
    /// one made with the same id) is dropped; a failed request removes the waiting component, and
    /// its mask when that was the only one; Lens Blur's Find Subject keeps its waiting mask.
    #[cfg(feature = "sam")]
    #[test]
    fn stale_subject_results_are_dropped_and_failures_leave_nothing_half_made() {
        use lightcraft_develop::{Mask, MaskComponent, MaskOp};
        let mut s = Session::with_demo();
        // (the app's background worker: the foreground's caller cleans up itself)
        s.segmenter.background = true;
        let id = s.active().unwrap();
        let mut d = (*s.develop_of(id).unwrap()).clone();
        d.masks.push(Mask {
            id: 5,
            components: vec![MaskComponent { name: None, op: MaskOp::Add, invert: false, shape: waiting(2) }],
            ..Default::default()
        });
        s.set_develop(id, d, "test").unwrap();
        let point = Point::new(0.5, 0.5);
        let send = |s: &mut Session, request, result| {
            let tag = Tag::Subject { photo: id, mask: 5, comp: 0, point, request };
            s.segmenter.results.0.send(worker::Outcome { tag, result, superseded: false, notice: None }).unwrap();
            s.segment_poll()
        };
        // the latest request is 2: request 1's result is stale
        s.segmenter.subjects.insert(2, SubjectFill { photo: id, invert: Some(true) });
        assert!(!send(&mut s, 1, Ok(Some(seg_box(20, 5, 5, 15, 15)))).changed, "a stale result is dropped");
        assert_eq!(s.develop_of(id).unwrap().masks[0].components[0].shape, waiting(2));
        // the latest one fails: the waiting component goes, with its mask, and not as a step of its own
        let (undo, redo) = (s.undo.len(), s.redo.len());
        let polled = send(&mut s, 2, Err("boom".into()));
        assert_eq!(polled.messages, vec!["boom".to_string()]);
        assert!(s.develop_of(id).unwrap().masks.is_empty(), "no half-made mask stays");
        assert!(s.segmenter.subjects.is_empty());
        assert_eq!((s.undo.len(), s.redo.len()), (undo, redo), "the removal is no undo step and keeps the redo history");
        // Lens Blur's Find Subject (no fill inversion) keeps its waiting mask on failure, as before
        let mut d = (*s.develop_of(id).unwrap()).clone();
        d.masks.push(Mask {
            id: 5,
            components: vec![MaskComponent { name: None, op: MaskOp::Add, invert: false, shape: waiting(3) }],
            ..Default::default()
        });
        s.set_develop(id, d, "test").unwrap();
        s.segmenter.subjects.insert(3, SubjectFill { photo: id, invert: None });
        send(&mut s, 3, Err("boom".into()));
        assert_eq!(s.develop_of(id).unwrap().masks[0].components[0].shape, waiting(3));
    }

    /// Two Background components of one mask wait; the first one's request fails and its component
    /// goes: the second, moved up, still gets its own selection, inverted.
    #[cfg(feature = "sam")]
    #[test]
    fn a_failed_subject_before_another_moves_the_other_request_with_its_component() {
        use lightcraft_develop::{Mask, MaskComponent, MaskOp};
        let mut s = Session::with_demo();
        s.segmenter.background = true;
        let id = s.active().unwrap();
        let comp = |shape| MaskComponent { name: None, op: MaskOp::Add, invert: false, shape };
        let mut d = (*s.develop_of(id).unwrap()).clone();
        let brush = MaskShape::Brush { strokes: vec![] };
        d.masks.push(Mask {
            id: 4,
            components: vec![comp(brush.clone()), comp(waiting(10)), comp(waiting(11)), comp(waiting(12))],
            ..Default::default()
        });
        s.set_develop(id, d, "test").unwrap();
        s.segmenter.subjects.insert(10, SubjectFill { photo: id, invert: Some(true) });
        s.segmenter.subjects.insert(11, SubjectFill { photo: id, invert: Some(true) });
        // (Subject, not inverted: tells the two survivors apart)
        s.segmenter.subjects.insert(12, SubjectFill { photo: id, invert: Some(false) });
        let point = Point::new(0.5, 0.5);
        let send = |s: &mut Session, comp, request, result| {
            let tag = Tag::Subject { photo: id, mask: 4, comp, point, request };
            s.segmenter.results.0.send(worker::Outcome { tag, result, superseded: false, notice: None }).unwrap();
            s.segment_poll()
        };
        send(&mut s, 1, 10, Err("boom".into()));
        assert_eq!(s.develop_of(id).unwrap().masks[0].components.len(), 3, "the failed one went");
        // both survivors moved up with their own requests (neither took the other's place)
        let comps = s.develop_of(id).unwrap().masks[0].components.clone();
        assert_eq!((&comps[1].shape, &comps[2].shape), (&waiting(11), &waiting(12)));
        assert!(s.segmenter.subjects.contains_key(&11) && s.segmenter.subjects.contains_key(&12));
        let (a, b) = (seg_box(20, 5, 5, 15, 15), seg_box(20, 0, 0, 6, 6));
        assert!(send(&mut s, 2, 11, Ok(Some(a.clone()))).changed);
        assert!(send(&mut s, 3, 12, Ok(Some(b.clone()))).changed);
        let d = s.develop_of(id).unwrap();
        assert_eq!(d.masks[0].components[0].shape, brush, "the brush is untouched");
        let (c1, c2) = (&d.masks[0].components[1], &d.masks[0].components[2]);
        assert!(matches!(&c1.shape, MaskShape::Prompt { seg: Some(seg), .. } if seg == &a), "{:?}", c1.shape);
        assert!(c1.invert, "its own Background inversion");
        assert!(matches!(&c2.shape, MaskShape::Prompt { seg: Some(seg), .. } if seg == &b), "{:?}", c2.shape);
        assert!(!c2.invert, "its own Subject, not inverted");
        assert!(s.segmenter.subjects.is_empty());
    }

    /// A waiting Subject mask undone: a plain Object mask that takes its id afterwards never
    /// receives the Subject result.
    #[cfg(feature = "sam")]
    #[test]
    fn an_undone_subject_request_never_fills_a_later_object_mask() {
        use lightcraft_develop::{Mask, MaskComponent, MaskOp};
        let mut s = Session::with_demo();
        s.segmenter.background = true;
        let id = s.active().unwrap();
        let plain = MaskShape::Object { hint: vec![], exclude: vec![], seg: None, detail: vec![], edge: 0.0, subject: None };
        let with_mask = |s: &mut Session, shape: MaskShape| {
            let mut d = (*s.develop_of(id).unwrap()).clone();
            d.masks.push(Mask { id: 8, components: vec![MaskComponent { name: None, op: MaskOp::Add, invert: false, shape }], ..Default::default() });
            s.set_develop(id, d, "add").unwrap();
        };
        with_mask(&mut s, waiting(20));
        s.segmenter.subjects.insert(20, SubjectFill { photo: id, invert: Some(true) });
        s.undo_step().unwrap();
        // a plain Object mask at the same id and component, waiting for its first click
        with_mask(&mut s, plain.clone());
        let tag = Tag::Subject { photo: id, mask: 8, comp: 0, point: Point::new(0.5, 0.5), request: 20 };
        s.segmenter.results.0.send(worker::Outcome { tag, result: Ok(Some(seg_box(20, 5, 5, 15, 15))), superseded: false, notice: None }).unwrap();
        assert!(!s.segment_poll().changed);
        let c = s.develop_of(id).unwrap().masks.last().unwrap().components[0].clone();
        assert_eq!((c.shape, c.invert), (plain, false), "the Object mask is untouched");
    }

    /// A request waited for in the foreground that fails is undone by its caller alone: nothing
    /// is removed underneath it (the caller's undo would put it back).
    #[cfg(feature = "sam")]
    #[test]
    fn a_foreground_failure_leaves_the_cleanup_to_the_caller() {
        use lightcraft_develop::{Mask, MaskComponent, MaskOp};
        let mut s = Session::with_demo();
        s.segmenter.background = false;
        let id = s.active().unwrap();
        let mut d = (*s.develop_of(id).unwrap()).clone();
        d.masks.push(Mask {
            id: 6,
            components: vec![MaskComponent { name: None, op: MaskOp::Add, invert: false, shape: waiting(1) }],
            ..Default::default()
        });
        s.set_develop(id, d, "test").unwrap();
        let commits = s.commits();
        let mut polled = Polled::default();
        s.segmenter.subjects.insert(1, SubjectFill { photo: id, invert: Some(true) });
        s.settle_subject(1, None, &mut polled);
        assert_eq!(s.commits(), commits, "no removal step of its own");
        assert_eq!(s.develop_of(id).unwrap().masks.len(), 1);
    }

    /// A demo session in background mode with a Background mask (id 9) added as a step and waiting for
    /// Find Subject `request`.
    #[cfg(feature = "sam")]
    fn waiting_subject_mask(request: u64) -> (Session, PhotoId) {
        use lightcraft_develop::{Mask, MaskComponent, MaskOp};
        let mut s = Session::with_demo();
        s.segmenter.background = true;
        let id = s.active().unwrap();
        let mut d = (*s.develop_of(id).unwrap()).clone();
        d.masks.push(Mask {
            id: 9,
            components: vec![MaskComponent { name: None, op: MaskOp::Add, invert: false, shape: waiting(request) }],
            ..Default::default()
        });
        s.set_develop(id, d, "Add Mask").unwrap();
        s.segmenter.subjects.insert(request, SubjectFill { photo: id, invert: Some(true) });
        (s, id)
    }

    /// The result (`Ok(Some)`: found) of Find Subject `request` for photo `id` arrives.
    #[cfg(feature = "sam")]
    fn subject_result(s: &mut Session, id: PhotoId, request: u64, result: Result<Option<SegMask>, String>) -> Polled {
        let tag = Tag::Subject { photo: id, mask: 9, comp: 0, point: Point::new(0.5, 0.5), request };
        s.segmenter.results.0.send(worker::Outcome { tag, result, superseded: false, notice: None }).unwrap();
        s.segment_poll()
    }

    /// Whether every component of photo `id` that waits for Find Subject has a request that still runs.
    #[cfg(feature = "sam")]
    fn nothing_waits_in_vain(s: &Session, id: PhotoId) -> bool {
        let d = s.develop_of(id).unwrap();
        d.masks.iter().flat_map(|m| &m.components).all(|c| match &c.shape {
            MaskShape::Object { seg: None, subject: Some(r), .. } => s.segmenter.subjects.contains_key(r),
            MaskShape::Object { seg: None, hint, .. } => !hint.is_empty(),
            _ => true,
        })
    }

    /// Whether the History step photo `id` is at holds the settings it shows.
    #[cfg(feature = "sam")]
    fn history_matches(s: &Session, id: PhotoId) -> bool {
        let p = s.catalog.photo(id).unwrap();
        p.history_index().and_then(|at| p.history.get(at)).is_some_and(|h| *h.settings == *p.develop)
    }

    /// Issue #6866: a Subject mask waits, another step follows, and the request fails. The failure
    /// settles that step too: undoing it does not bring back a waiting mask nothing fills.
    #[cfg(feature = "sam")]
    #[test]
    fn a_failed_subject_leaves_no_waiting_mask_in_the_history() {
        let (mut s, id) = waiting_subject_mask(31);
        let mut d = (*s.develop_of(id).unwrap()).clone();
        d.masks[0].adjust.exposure = 1.0;
        s.set_develop(id, d, "Mask Exposure").unwrap();
        assert!(subject_result(&mut s, id, 31, Err("boom".into())).changed);
        assert!(s.develop_of(id).unwrap().masks.is_empty());
        assert!(history_matches(&s, id), "History holds what the photo shows");
        s.undo_step().unwrap();
        assert!(s.develop_of(id).unwrap().masks.is_empty(), "the undone step has no waiting mask either");
        s.redo_step().unwrap();
        assert!(s.develop_of(id).unwrap().masks.is_empty());
        assert!(s.segmenter.subjects.is_empty());
    }

    /// Issue #6276: a waiting Subject mask undone and redone is still filled by its request, whether
    /// the result comes before the redo or after; and undoing then takes the whole mask away, not
    /// back to a waiting one.
    #[cfg(feature = "sam")]
    #[test]
    fn a_redone_subject_mask_is_still_filled_by_its_request() {
        for result_while_undone in [false, true] {
            let (mut s, id) = waiting_subject_mask(32);
            s.undo_step().unwrap();
            let found = || Ok(Some(seg_box(20, 5, 5, 15, 15)));
            if result_while_undone {
                subject_result(&mut s, id, 32, found());
                assert!(s.develop_of(id).unwrap().masks.is_empty(), "nothing comes back before the redo");
            }
            s.redo_step().unwrap();
            if !result_while_undone {
                assert!(subject_result(&mut s, id, 32, found()).changed);
            }
            let c = s.develop_of(id).unwrap().masks[0].components[0].clone();
            assert!(matches!(c.shape, MaskShape::Prompt { seg: Some(_), .. }) && c.invert, "filled as a Background: {c:?}");
            s.undo_step().unwrap();
            assert!(s.develop_of(id).unwrap().masks.is_empty(), "no waiting mask is left to undo to");
            assert!(s.segmenter.subjects.is_empty());
        }
    }

    /// A slider dragged on the photo while its subject is found, the result arriving during the
    /// drag: undoing the drag brings back the filled mask, not one that waits for nothing.
    #[cfg(feature = "sam")]
    #[test]
    fn a_subject_found_during_a_drag_stays_found_when_the_drag_is_undone() {
        let (mut s, id) = waiting_subject_mask(41);
        s.begin_interaction("Exposure").unwrap();
        let mut d = (*s.develop_of(id).unwrap()).clone();
        d.light.exposure = 1.0;
        s.set_develop(id, d, "Exposure").unwrap();
        assert!(subject_result(&mut s, id, 41, Ok(Some(seg_box(20, 5, 5, 15, 15)))).changed);
        s.end_interaction().unwrap();
        s.undo_step().unwrap();
        let c = s.develop_of(id).unwrap().masks[0].components[0].clone();
        assert!(matches!(c.shape, MaskShape::Prompt { seg: Some(_), .. }) && c.invert, "{c:?}");
        assert!(nothing_waits_in_vain(&s, id) && history_matches(&s, id));
    }

    /// Two Background components wait on one photo; an edit of another photo; the first request
    /// fails; undoing the other photo's edit leaves the second request able to fill its component.
    #[cfg(feature = "sam")]
    #[test]
    fn an_undo_on_another_photo_keeps_a_moved_request() {
        use lightcraft_develop::{MaskComponent, MaskOp};
        let (mut s, id) = waiting_subject_mask(51);
        let mut d = (*s.develop_of(id).unwrap()).clone();
        d.masks[0].components.push(MaskComponent { name: None, op: MaskOp::Add, invert: false, shape: waiting(52) });
        s.set_develop(id, d, "Add to Mask").unwrap();
        s.segmenter.subjects.insert(52, SubjectFill { photo: id, invert: Some(true) });
        let other = s.catalog.photos().map(|p| p.id).find(|p| *p != id).unwrap();
        let mut d2 = (*s.develop_of(other).unwrap()).clone();
        d2.light.exposure = 1.0;
        s.set_develop(other, d2, "Exposure").unwrap();
        assert!(subject_result(&mut s, id, 51, Err("boom".into())).changed);
        assert_eq!(s.develop_of(id).unwrap().masks[0].components.len(), 1);
        s.undo_step().unwrap();
        assert!(subject_result(&mut s, id, 52, Ok(Some(seg_box(20, 5, 5, 15, 15)))).changed, "the moved request still fills its component");
        let c = s.develop_of(id).unwrap().masks[0].components[0].clone();
        assert!(matches!(c.shape, MaskShape::Prompt { seg: Some(_), .. }), "{c:?}");
        assert!(nothing_waits_in_vain(&s, id));
    }

    /// An edit made while the mask waited, the result, then Undo: the History step the photo is at
    /// holds the settings it shows, and going back in History brings no waiting mask either.
    #[cfg(feature = "sam")]
    #[test]
    fn the_history_step_holds_what_the_photo_shows_after_an_undo() {
        let (mut s, id) = waiting_subject_mask(61);
        let mut d = (*s.develop_of(id).unwrap()).clone();
        d.masks[0].adjust.exposure = 1.0;
        s.set_develop(id, d, "Mask Exposure").unwrap();
        assert!(subject_result(&mut s, id, 61, Ok(Some(seg_box(20, 5, 5, 15, 15)))).changed);
        s.undo_step().unwrap();
        let p = s.catalog.photo(id).unwrap();
        let labels: Vec<_> = p.history.iter().map(|h| h.label.clone()).collect();
        assert!(history_matches(&s, id), "History is at {:?} of {labels:?}", p.history_index());
        let waits = |d: &lightcraft_develop::DevelopSettings| {
            d.masks.iter().flat_map(|m| &m.components).any(|c| matches!(c.shape, MaskShape::Object { seg: None, .. }))
        };
        assert!(p.history.iter().all(|h| !waits(&h.settings)), "no History step waits for the finished request");
    }

    /// Waiting for the model (no background worker) that then fails leaves no half-made mask.
    #[cfg(feature = "sam")]
    #[test]
    fn a_failed_subject_leaves_no_waiting_mask() {
        let dir = looks_installed("fail");
        let mut s = Session::with_demo();
        s.segmenter.background = false;
        s.segmenter.dir = Some(dir.clone());
        let id = s.active().unwrap();
        let before = s.develop_of(id).unwrap();
        assert!(s.execute("mask.add", &serde_json::json!({"kind": "subject"})).is_err());
        assert_eq!(s.develop_of(id).unwrap().masks, before.masks);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[cfg(feature = "sam")]
    #[test]
    fn the_subject_prompt_names_the_concepts_find_subject_looks_for() {
        assert_eq!(SUBJECT_PROMPT, lightcraft_segment::SUBJECT_CONCEPTS.join(", "));
    }

    /// Find Subject's result: people / animals found become a Describe selection of the waiting
    /// Object (not an undo step of its own), not after it was clicked meanwhile; nothing found queues the object
    /// at the point (here: no model, so a message, and the mask still waits).
    #[cfg(feature = "sam")]
    #[test]
    fn find_subject_results_fill_the_waiting_mask() {
        use lightcraft_develop::{Mask, MaskComponent, MaskOp};
        let mut s = Session::with_demo();
        s.segmenter.dir = Some(std::env::temp_dir().join(format!("lc-no-sam3-subject-{}", std::process::id())));
        let id = s.active().unwrap();
        let mut d = (*s.develop_of(id).unwrap()).clone();
        d.masks.push(Mask {
            id: 3,
            components: vec![MaskComponent { name: None, op: MaskOp::Add, invert: false, shape: waiting(7) }],
            ..Default::default()
        });
        s.set_develop(id, d, "test").unwrap();
        let point = Point::new(0.4, 0.5);
        let send = |s: &mut Session, result| {
            s.segmenter.subjects.insert(7, SubjectFill { photo: id, invert: None });
            let tag = Tag::Subject { photo: id, mask: 3, comp: 0, point, request: 7 };
            s.segmenter.results.0.send(worker::Outcome { tag, result, superseded: false, notice: None }).unwrap();
            s.segment_poll()
        };
        let shape = |s: &Session| s.develop_of(id).unwrap().masks[0].components[0].shape.clone();
        // nothing found, no model to click with: said so, and the mask still waits
        let polled = send(&mut s, Ok(None));
        assert!(!polled.messages.is_empty() && shape(&s) == waiting(7), "{:?}", polled.messages);
        // people found: a Describe selection of them
        let polled = send(&mut s, Ok(Some(seg_box(20, 5, 5, 15, 15))));
        assert!(polled.changed && polled.messages.is_empty());
        let MaskShape::Prompt { text, seg: Some(_), .. } = shape(&s) else { panic!("{:?}", shape(&s)) };
        assert_eq!(text, "person, animal");
        // a result for a mask that changed meanwhile is dropped
        let before = shape(&s);
        assert!(!send(&mut s, Ok(Some(seg_box(20, 0, 0, 4, 4)))).changed);
        assert_eq!(shape(&s), before);
        // an error reaches the user
        assert_eq!(send(&mut s, Err("boom".into())).messages, vec!["boom".to_string()]);
    }

    fn seg_box(side: usize, x0: usize, y0: usize, x1: usize, y1: usize) -> SegMask {
        let l: Vec<f32> =
            (0..side * side).map(|i| if (x0..x1).contains(&(i % side)) && (y0..y1).contains(&(i / side)) { 8.0 } else { -8.0 }).collect();
        SegMask::from_logits(side, &l)
    }

    #[test]
    fn detail_region_frames_the_selection_with_a_margin() {
        // a small object in the middle of a square photo
        let r = detail_region(&seg_box(100, 40, 45, 50, 55), 1.0).unwrap();
        assert!(r[0] < 0.4 && r[2] > 0.5 && r[1] < 0.45 && r[3] > 0.55, "contains it: {r:?}");
        assert!(r[2] - r[0] < 0.25 && r[3] - r[1] < 0.25, "zoomed in: {r:?}");
        assert!(r.iter().all(|v| (0.0..=1.0).contains(v)));
        // at the corner: shifted inside the photo, not cut
        let r = detail_region(&seg_box(100, 0, 0, 5, 5), 1.5).unwrap();
        assert!(r[0] >= 0.0 && r[1] >= 0.0 && r[0] < 1e-9 && r[1] < 1e-9);
        // a thin object stays at most 2:1 (in photo pixels, 1.5:1 photo)
        let r = detail_region(&seg_box(100, 10, 50, 90, 52), 1.5).unwrap();
        let (w, h) = ((r[2] - r[0]) * 1.5, r[3] - r[1]);
        assert!(w / h <= 2.0 + 1e-9, "{w} × {h}");
        // a hostile aspect ratio stays sane
        assert!(detail_region(&seg_box(100, 40, 45, 50, 55), f64::NAN).is_some_and(|r| r.iter().all(|v| v.is_finite())));
    }

    #[test]
    fn no_region_for_nothing_or_most_of_the_photo() {
        assert!(detail_region(&seg_box(50, 0, 0, 0, 0), 1.0).is_none());
        assert!(detail_region(&seg_box(50, 2, 2, 48, 48), 1.0).is_none());
        let damaged = SegMask { side: 50, data: "?".into(), rect: None, grid: None };
        assert!(detail_region(&damaged, 1.0).is_none());
    }
}
