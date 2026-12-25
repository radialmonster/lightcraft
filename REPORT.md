# Report: storytold/lightcraft#650, round with the review's finding 1 and first nit

Branch: claude/650-r3 (one commit)
Head: cdffbb64f3a1921342ffbd02ecb38f1adf357da2
Base: cc863a3bbc2bb9f8e79f25f10393299d09614f2d (upstream/main)
Previous: 3cbaef93f (claude/650-r2). Rebase conflict only in docs/whats-new.md: both Unreleased entries kept
(Move Files to Trash first, then this one). No open PR for #650 found.

## Root cause
preview_reason (crates/engine/src/files/probe.rs) stored every decoder failure but Corrupt and a truncated TIFF
with the error's plain text (`e => Ok(e.to_string())`), so preview_only_cause read limits, invalid structures and
all CR3 failures back as an unsupported variant, and the sample link was offered for them.

## What changed
- preview_reason now matches every RawError and TiffError kind with no catch-all (a new kind is a compile error)
  and writes the reason's start from the typed error. preview_only_cause has a fourth cause, Unreadable: explained
  as before (the variant wording), but raw_sample_wanted says no. The notice's match takes it with Variant.
- Decision per kind (CR3 reasons are "CR3 " + the same; the CR3 rule of #6876 that a CR3 reason is never
  "damaged" is kept):
  RawError::Unsupported: asks (decoder's own words kept), CR3 included, e.g. "CR3 without a Bayer raw track".
  Nikon HE (an Unsupported reason): Licensed, no request (unchanged).
  RawError::NotRaw: not a raw, import error (unchanged); for a file that probes as CR3, "corrupt raw data: ...",
    no request.
  RawError::Corrupt: damaged, no request; CR3 corrupt data: Unreadable, no request.
  RawError::Limit and TiffError::Limit: "limit exceeded: ...", no request.
  TiffError::Truncated: damaged, no request (CR3: "CR3 corrupt raw data: data truncated ...", no request).
  TiffError::Invalid: "invalid TIFF structure: ...", no request.
  TiffError::MissingTag and NotTiff: "invalid TIFF structure: missing required tag N" / "...: not a TIFF stream
    (bad header)", no request (most likely damage; when in doubt, no request).
  Offline original: no request (unchanged).
- Older stored reasons: the same check also recognises what earlier versions wrote for these kinds ("data truncated
  at offset ", "resource limit exceeded: ", "missing required tag ", "not a TIFF stream", "not a recognised raw
  file", plus "corrupt raw data: ", "limit exceeded: ", "invalid TIFF structure: ", after an optional "CR3 "), so
  photos already in a library with such a reason don't start asking. No unsupported-variant reason in the decoder
  starts with any of these (checked).
- Visible text changes from the stored forms: a missing tag or bad TIFF header reads "invalid TIFF structure: ...",
  a TIFF limit "limit exceeded: ...", a CR3 truncation or not-raw "CR3 corrupt raw data: ...". previewOnlyDamaged
  and the damaged notice are unchanged (#6876's tests untouched and passing).
- Nit: the guidance (notice and catalog.query), docs/mcp.md and What's New say the site publishes every file, with
  its metadata, under CC0. docs/mcp.md and What's New also say a file over a size limit or most likely damaged gets
  no link.

## Tests
- engine files::tests::a_sample_is_asked_for_only_for_an_unsupported_variant_at_hand (turned round): Unsupported,
  plain and CR3, asks and not when offline; every other kind, plain and CR3 (CR3 NotRaw too), never asks; Corrupt
  and Truncated still read as damaged; older stored texts never ask; licensed never asks.
- engine files::tests::catalog_query_offers_no_sample_link_for_a_damaged_raw: adds an over-limit raw, sample null.
- ui-egui headless::tests::preview_only_notice_offers_a_sample_link_only_where_a_sample_helps: no link also for
  "limit exceeded: ..." and "CR3 corrupt raw data: ...".
- Reverted (probe.rs and widgets.rs from 3cbaef93f, new tests kept): the two engine tests fail (tests.rs:2409,
  :2467) and the headless test fails (headless/tests.rs:3525). Restored: all pass.

## Checks run
- cargo fmt --all --check: clean.
- cargo clippy -p lightcraft-engine --all-targets -D warnings: clean.
- cargo clippy -p lightcraft-ui-egui --lib -D warnings: clean.
- cargo test -p lightcraft-engine --lib (RUST_TEST_THREADS=2): 4118 passed, 0 failed, 12 ignored.
- cargo test -p lightcraft-ui-egui --lib filtered preview_only and i18n (RUST_TEST_THREADS=2): 58 passed.
- cargo xtask layers, assets, parity, wasm: OK (wasm warnings only in unchanged files).

## Not run
- cargo xtask ci / ci --quick, ui-egui clippy --all-targets, full ui-egui suite, mcp/cli e2e, roots, Windows leg,
  app screenshot.

## Follow-ups (unchanged)
- Persist the preview-only cause on Photo instead of reading it back from the reason text (probe.rs preview_reason).
- photo.inspect (crates/engine/src/cmd/query.rs) gives preview_only without previewOnlySample.
- The notice still says "can't decode this raw variant yet" for an Unreadable file (limit, invalid structure);
  wording for those is #6876's area, not changed here.

## Draft PR
Title: Preview-only notice: say how to submit a sample raw

Body:
A raw LightCraft can't decode is shown from its embedded preview, and the notice explained why but not what to do
next. The Edit and Info notices now say how to submit a sample file at raw.pixls.us, warn that the site publishes
every file, with its metadata, under CC0 (so only send your own test shots you don't mind sharing), and link there.
The link works by keyboard and is exposed as a link named by its label.

The link is offered only when the decoder reports a raw variant it doesn't handle yet (CR3 included) and the
original isn't offline. It is not offered when the file is most likely damaged or exceeds a size limit (corrupt
data, truncated, invalid structure, missing tag, any other CR3 failure), for a codec refused for licensing, or for
an offline original. Each decoder error kind is classified where it is still typed, and reasons stored by earlier
versions that show damage or a limit don't start asking either.

`catalog.query` gives the same answer as `previewOnlySample: {url, guidance}`, or `null`.

Tests: the classifier for every error kind and older stored reasons, `catalog.query` for a variant, a damaged and
an over-limit raw, and the notice's link by keyboard, absent for a licensed codec, a damaged, an over-limit and a
corrupt CR3 file. They fail without the change.

Checks: fmt; clippy -D warnings for the engine (all targets) and ui-egui (lib); engine lib tests; ui-egui lib tests
filtered to preview_only and i18n; xtask layers, assets, parity and wasm. Not run: the full ui-egui suite, e2e
tests, the Windows leg.

Fixes #650

## Exact diff against 3cbaef93f, apart from the rebase (rebased r2 c1154d789 -> cdffbb64f)
```diff
diff --git a/crates/engine/src/files/probe.rs b/crates/engine/src/files/probe.rs
index 9ff0b0c89..b264455fa 100644
--- a/crates/engine/src/files/probe.rs
+++ b/crates/engine/src/files/probe.rs
@@ -354,13 +354,16 @@ pub fn probe_bytes(name: &str, bytes: &[u8]) -> Result<ProbeInfo, String> {
 /// it (`Photo::preview_only` holds the reason [`preview_reason`] wrote; see [`preview_only_cause`]).
 #[derive(Clone, Copy, Debug, PartialEq, Eq)]
 pub enum PreviewOnlyCause {
-    /// A raw variant the decoder doesn't handle yet (and any CR3 failure, as [`preview_reason`] treats
-    /// them): a sample of it helps.
+    /// A raw variant the decoder doesn't handle yet: a sample of it helps.
     Variant,
     /// A codec LightCraft has no licence to decode: a sample doesn't help.
     Licensed,
     /// The file's raw data is damaged ([`preview_only_damaged`]): a sample of it doesn't help.
     Damaged,
+    /// The decoder failed on what is most likely damage it doesn't call so (an invalid structure, a CR3 file's
+    /// corrupt data) or on a size limit, as [`preview_reason`] decided: explained as a variant, but a sample of it
+    /// doesn't help.
+    Unreadable,
 }
 
 /// Where a sample of a raw variant LightCraft can't decode yet can be submitted.
@@ -368,29 +371,51 @@ pub const RAW_SAMPLE_URL: &str = "https://raw.pixls.us/";
 
 /// What to know before submitting a sample at [`RAW_SAMPLE_URL`]: the English text the app's preview-only notice
 /// translates and automation results give.
-pub const RAW_SAMPLE_GUIDANCE: &str = "To help a later version decode raws from this camera, you can submit a sample file at raw.pixls.us. The site publishes every file under CC0 for anyone to use, so only send your own test shots that you don't mind sharing.";
+pub const RAW_SAMPLE_GUIDANCE: &str = "To help a later version decode raws from this camera, you can submit a sample file at raw.pixls.us. The site publishes every file, with its metadata, under CC0 for anyone to use, so only send your own test shots that you don't mind sharing.";
 
 /// How the decoder's reason starts for each codec it refuses for licensing, not for want of a sample (no
 /// structured flag records this).
 const LICENSED_CODECS: &[&str] = &["Nikon High Efficiency NEF ("];
 
+/// How [`preview_reason`] starts the reason of a raw whose decoder hit a size limit.
+const LIMIT_PREFIX: &str = "limit exceeded: ";
+
+/// How [`preview_reason`] starts the reason of a raw whose structure is invalid.
+const INVALID_PREFIX: &str = "invalid TIFF structure: ";
+
+/// How the reason of a raw that is most likely damaged or over a size limit starts, after a CR3 reason's "CR3 ":
+/// what [`preview_reason`] writes for those error kinds, then what earlier versions wrote for them.
+const UNREADABLE_PREFIXES: &[&str] = &[
+    DAMAGED_PREFIX,
+    LIMIT_PREFIX,
+    INVALID_PREFIX,
+    "data truncated at offset ",
+    "resource limit exceeded: ",
+    "missing required tag ",
+    "not a TIFF stream",
+    "not a recognised raw file",
+];
+
 /// Why a raw with this `Photo::preview_only` reason shows its embedded preview.
 pub fn preview_only_cause(reason: &str) -> PreviewOnlyCause {
     if LICENSED_CODECS.iter().any(|c| reason.starts_with(c)) {
         PreviewOnlyCause::Licensed
     } else if preview_only_damaged(reason) {
         PreviewOnlyCause::Damaged
+    } else if UNREADABLE_PREFIXES.iter().any(|p| reason.strip_prefix("CR3 ").unwrap_or(reason).starts_with(p)) {
+        PreviewOnlyCause::Unreadable
     } else {
         PreviewOnlyCause::Variant
     }
 }
 
 /// Whether to offer submitting a sample of a preview-only raw ([`RAW_SAMPLE_URL`]): an unsupported variant
-/// whose file is at hand. Never for a damaged file, a codec refused for licensing, or an offline original.
+/// whose file is at hand. Never for a damaged or unreadable file, a codec refused for licensing, or an offline
+/// original.
 pub fn raw_sample_wanted(reason: &str, offline: bool) -> bool {
     match preview_only_cause(reason) {
         PreviewOnlyCause::Variant => !offline,
-        PreviewOnlyCause::Licensed | PreviewOnlyCause::Damaged => false,
+        PreviewOnlyCause::Licensed | PreviewOnlyCause::Damaged | PreviewOnlyCause::Unreadable => false,
     }
 }
 
@@ -399,13 +424,22 @@ pub fn raw_sample_wanted(reason: &str, offline: bool) -> bool {
 /// decoder is verified on few bodies, and every CR3 opened from its embedded JPEG before it existed.
 /// So does any other failure of a recognised raw (damaged or oversized raw data, unreadable TIFF
 /// structure): its preview may still be intact. Only a file that is not a raw reports an error.
+///
+/// Each error kind is classified here, while it is still typed: only an unsupported variant keeps the decoder's own
+/// words, which [`preview_only_cause`] reads as one a sample helps; anything else is most likely damage or a size
+/// limit, and its reason starts with one of [`UNREADABLE_PREFIXES`].
 pub(super) fn preview_reason(bytes: &[u8], e: lightcraft_raw::RawError) -> Result<String, String> {
     use lightcraft_raw::{RawError, TiffError};
-    match e {
-        RawError::Unsupported(why) => Ok(why),
-        e if lightcraft_raw::probe(bytes) == Some(lightcraft_raw::RawFormat::Cr3) => Ok(format!("CR3 {e}")),
-        RawError::NotRaw => Err(RawError::NotRaw.to_string()),
-        RawError::Tiff(e @ TiffError::Truncated(_)) => Ok(format!("{DAMAGED_PREFIX}{e}")),
-        e => Ok(e.to_string()),
-    }
+    let cr3 = lightcraft_raw::probe(bytes) == Some(lightcraft_raw::RawFormat::Cr3);
+    let reason = match e {
+        RawError::Unsupported(why) => return Ok(why),
+        RawError::NotRaw if !cr3 => return Err(RawError::NotRaw.to_string()),
+        // a file that probes as CR3 but that its decoder doesn't take for a raw contradicts itself
+        e @ (RawError::NotRaw | RawError::Tiff(TiffError::Truncated(_))) => format!("{DAMAGED_PREFIX}{e}"),
+        RawError::Corrupt(why) => format!("{DAMAGED_PREFIX}{why}"),
+        RawError::Limit(what) | RawError::Tiff(TiffError::Limit(what)) => format!("{LIMIT_PREFIX}{what}"),
+        RawError::Tiff(TiffError::Invalid(why)) => format!("{INVALID_PREFIX}{why}"),
+        RawError::Tiff(e @ (TiffError::MissingTag(_) | TiffError::NotTiff)) => format!("{INVALID_PREFIX}{e}"),
+    };
+    Ok(if cr3 { format!("CR3 {reason}") } else { reason })
 }
diff --git a/crates/engine/src/files/tests.rs b/crates/engine/src/files/tests.rs
index 777cf2350..86ea54c9a 100644
--- a/crates/engine/src/files/tests.rs
+++ b/crates/engine/src/files/tests.rs
@@ -2380,27 +2380,50 @@ fn decode_failures_of_recognised_raws_may_fall_back_to_the_preview() {
     assert!(!damaged(cr3, RawError::Corrupt("bad".into())));
 }
 
-/// A sample file is asked for only where one helps: the stored reason of an unsupported variant (and of any
-/// CR3 failure) reads back as one; a damaged file's, a codec refused for licensing, or an offline file does not.
+/// A sample file is asked for only where one helps: the stored reason of an unsupported variant (CR3 too) reads
+/// back as one; that of every other decoder failure (damage, an invalid structure, a size limit, any CR3 failure),
+/// also as earlier versions stored it, a codec refused for licensing, or an offline file does not.
 #[test]
 fn a_sample_is_asked_for_only_for_an_unsupported_variant_at_hand() {
     use super::{PreviewOnlyCause as Cause, preview_only_cause, raw_sample_wanted};
     use craft_tiff::TiffError;
     use lightcraft_raw::RawError;
-    let cr3 = b"\0\0\0\x18ftypcrx \0\0\0\x01";
+    let cr3: &[u8] = b"\0\0\0\x18ftypcrx \0\0\0\x01";
     let stored = |bytes: &[u8], e: RawError| preview_reason(bytes, e).unwrap();
-    for e in [RawError::Unsupported("compression 99".into()), RawError::Limit("too big"), RawError::Tiff(TiffError::MissingTag(273))] {
-        let why = stored(b"x", e.clone());
-        assert_eq!(preview_only_cause(&why), Cause::Variant, "{e:?}");
-        assert!(raw_sample_wanted(&why, false) && !raw_sample_wanted(&why, true), "{e:?}");
+    for (bytes, why) in [(&b"x"[..], "compression 99"), (cr3, "CR3 without a Bayer raw track")] {
+        let why = stored(bytes, RawError::Unsupported(why.into()));
+        assert_eq!(preview_only_cause(&why), Cause::Variant, "{why}");
+        assert!(raw_sample_wanted(&why, false) && !raw_sample_wanted(&why, true), "{why}");
+    }
+    let failures = [
+        RawError::Corrupt("bad strip".into()),
+        RawError::Limit("lossless JPEG frame larger than expected"),
+        RawError::Tiff(TiffError::Truncated(4096)),
+        RawError::Tiff(TiffError::Invalid("IFD loop".into())),
+        RawError::Tiff(TiffError::Limit("too many IFDs")),
+        RawError::Tiff(TiffError::MissingTag(273)),
+        RawError::Tiff(TiffError::NotTiff),
+    ];
+    for (bytes, e) in failures.iter().map(|e| (&b"x"[..], e.clone())).chain(failures.iter().chain([&RawError::NotRaw]).map(|e| (cr3, e.clone()))) {
+        let why = stored(bytes, e.clone());
+        assert_ne!(preview_only_cause(&why), Cause::Variant, "{e:?}: {why}");
+        assert!(!raw_sample_wanted(&why, false), "{e:?}: {why}");
     }
-    assert_eq!(preview_only_cause(&stored(cr3, RawError::Corrupt("bad".into()))), Cause::Variant);
-    // whatever says the file is damaged (`previewOnlyDamaged`) is never offered as a sample
+    // whatever says the file is damaged (`previewOnlyDamaged`) reads back as damaged
     for e in [RawError::Corrupt("bad strip".into()), RawError::Tiff(TiffError::Truncated(4096))] {
         let why = stored(b"x", e.clone());
         assert!(preview_only_damaged(&why), "{e:?}");
         assert_eq!(preview_only_cause(&why), Cause::Damaged, "{e:?}");
-        assert!(!raw_sample_wanted(&why, false), "{e:?}");
+    }
+    // reasons stored by earlier versions that say the same don't start asking either
+    for why in [
+        "data truncated at offset 4096",
+        "resource limit exceeded: too many IFDs",
+        "missing required tag 273",
+        "CR3 data truncated at offset 8",
+        "CR3 not a recognised raw file",
+    ] {
+        assert!(!raw_sample_wanted(why, false), "{why}");
     }
     let licensed = stored(b"x", RawError::Unsupported("Nikon High Efficiency NEF (HE / HE★, no public specification)".into()));
     assert_eq!(preview_only_cause(&licensed), Cause::Licensed);
@@ -2408,7 +2431,7 @@ fn a_sample_is_asked_for_only_for_an_unsupported_variant_at_hand() {
 }
 
 /// `catalog.query` gives automation the same answer as the notice: where to send a sample of an unsupported
-/// variant, and none for a damaged raw.
+/// variant, and none for a damaged raw or one over a size limit.
 #[test]
 fn catalog_query_offers_no_sample_link_for_a_damaged_raw() {
     use serde_json::json;
@@ -2439,6 +2462,9 @@ fn catalog_query_offers_no_sample_link_for_a_damaged_raw() {
     let damaged = query(&mut s);
     assert_eq!(damaged["previewOnlyDamaged"], json!(true), "{damaged}");
     assert!(damaged["previewOnlySample"].is_null(), "{damaged}");
+    mark(&mut s, preview_reason(b"x", lightcraft_raw::RawError::Limit("lossless JPEG frame larger than expected")).unwrap());
+    let over_limit = query(&mut s);
+    assert!(over_limit["previewOnlySample"].is_null(), "{over_limit}");
 }
 
 #[test]
diff --git a/crates/ui-egui/src/headless/tests.rs b/crates/ui-egui/src/headless/tests.rs
index af73351fc..60e8ea0ec 100644
--- a/crates/ui-egui/src/headless/tests.rs
+++ b/crates/ui-egui/src/headless/tests.rs
@@ -3454,7 +3454,8 @@ fn preview_only_raw_shows_badge_and_notices() {
 
 /// Issue #650: the preview-only notice of a raw variant LightCraft can't decode yet says how to submit a
 /// sample file, with a link reached and opened by keyboard (through the host's `open_url`) that exposes
-/// its role and name; a codec refused for licensing or a damaged file gets no such link.
+/// its role and name; a codec refused for licensing, or a file that is most likely damaged or over a size limit,
+/// gets no such link.
 #[test]
 fn preview_only_notice_offers_a_sample_link_only_where_a_sample_helps() {
     let opened: std::sync::Arc<std::sync::Mutex<Vec<String>>> = Default::default();
@@ -3510,8 +3511,14 @@ fn preview_only_notice_offers_a_sample_link_only_where_a_sample_helps() {
     h.request("ui.key", json!({"key": "Enter"}), t);
     h.settle(Duration::from_secs(2));
     assert_eq!(*opened.lock().unwrap(), vec![lightcraft_engine::files::RAW_SAMPLE_URL.to_string()]);
-    // a codec refused for licensing, and a damaged file: the notice stays, with no sample link
-    for why in ["Nikon High Efficiency NEF (HE / HE★, a JPEG XS-based codec with no public specification)", "corrupt raw data: bad strip"] {
+    // a codec refused for licensing, a damaged file, one over a size limit and a CR3 with corrupt data: the notice
+    // stays, with no sample link
+    for why in [
+        "Nikon High Efficiency NEF (HE / HE★, a JPEG XS-based codec with no public specification)",
+        "corrupt raw data: bad strip",
+        "limit exceeded: lossless JPEG frame larger than expected",
+        "CR3 corrupt raw data: bad box",
+    ] {
         mark(&mut h, why);
         h.settle(SETTLE);
         assert!(h.app.widgets.iter().any(|(id, _)| id == "notice:previewOnly:info"), "{why}");
diff --git a/crates/ui-egui/src/widgets.rs b/crates/ui-egui/src/widgets.rs
index c18f7a749..4373990b2 100644
--- a/crates/ui-egui/src/widgets.rs
+++ b/crates/ui-egui/src/widgets.rs
@@ -397,7 +397,7 @@ pub fn preview_only_explanation(reason: &str) -> String {
             "This raw file may be damaged or incomplete ({}). Try copying it from the card again, then use Reload from Disk. You're editing the camera's embedded JPEG preview, which already includes the camera's picture style (e.g. Monochrome) and white balance.",
             preview_only_variant(reason)
         ),
-        PreviewOnlyCause::Variant => crate::i18n::tr_format!(
+        PreviewOnlyCause::Variant | PreviewOnlyCause::Unreadable => crate::i18n::tr_format!(
             "LightCraft can't decode this raw variant yet ({}). You're editing the camera's embedded JPEG preview, which already includes the camera's picture style (e.g. Monochrome) and white balance.",
             preview_only_variant(reason)
         ),
diff --git a/docs/mcp.md b/docs/mcp.md
index 6a7de29fe..69f706e3a 100644
--- a/docs/mcp.md
+++ b/docs/mcp.md
@@ -405,9 +405,10 @@ build) → `{checked, updated, cleared}`. Like the app's recheck, it isn't an un
 develop settings and history.
 
 When a sample file could help a later version decode such a raw (a variant the decoder doesn't
-handle yet, whose original isn't offline; never a file with `previewOnlyDamaged`, nor a codec refused for licensing),
-`catalog.query` also gives `previewOnlySample: {url, guidance}`: where to submit one and what to know
-first (the site publishes every file under CC0). It is `null` otherwise.
+handle yet, whose original isn't offline; never a file with `previewOnlyDamaged`, nor any other decoder failure that
+most likely means damage or a size limit, nor a codec refused for licensing), `catalog.query` also gives
+`previewOnlySample: {url, guidance}`: where to submit one and what to know first (the site publishes every file,
+with its metadata, under CC0). It is `null` otherwise.
 
 ## Resources
 
diff --git a/docs/whats-new.md b/docs/whats-new.md
index 48b8fae47..4d310b2db 100644
--- a/docs/whats-new.md
+++ b/docs/whats-new.md
@@ -15,9 +15,9 @@
 
 ### Help add support for a raw LightCraft can't decode
 - The **Preview only** notice in the Edit and Info panels now says how to submit a sample file of a raw variant
-  LightCraft can't decode yet, with a link to raw.pixls.us. The site publishes every file under CC0, so only send
-  your own test shots you don't mind sharing. A damaged file, an offline one, or a codec LightCraft has no licence
-  for gets no such link (issue #650).
+  LightCraft can't decode yet, with a link to raw.pixls.us. The site publishes every file, with its metadata, under
+  CC0, so only send your own test shots you don't mind sharing. A file that is most likely damaged or over a size
+  limit, an offline one, or a codec LightCraft has no licence for gets no such link (issue #650).
 
 ### Imported virtual copies keep their own keywords and caption
 - File ▸ Import Lightroom Catalog… no longer gives a virtual copy its original's keywords or caption when the copy
```
