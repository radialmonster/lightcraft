//! Profile files of the other app: XMP with `crs:PresetType="Look"` (issue #1001).
//!
//! Such a file is a profile, not a develop preset: it has a name, a group (`crs:Group`, else the
//! pack's `crs:Cluster`), a UUID that presets name it by, develop settings of its own (applied at
//! the profile's amount, like our built-in profiles' looks) and usually a colour table
//! (`crs:RGBTable` naming a `crs:Table_<id>`). Both imports route these files here, whether
//! picked one by one, in a folder or inside a zip, so packs that mix presets and profiles work.
//!
//! The colour table's encoding isn't read yet: a profile that has one is kept with its settings
//! and marked as missing its colour table, and the library keeps a copy of the file so a later
//! version can read it. Only the user's own files are read; no profile content ships with
//! LightCraft.

use std::path::Path;

use serde_json::{Value, json};

use crate::cmd::lut_profiles::{LookInfo, LutProfile};
use crate::crs::Props;

/// Most bytes of one profile file (packs' are a few hundred KB).
pub const MAX_LOOK_BYTES: u64 = 64 << 20;

/// What the import says about a profile it kept: imported, and whether its colour table is missing.
pub fn note(look: &LookInfo) -> &'static str {
    if look.color_table.is_some() { "imported; its colour table isn't supported yet, so only its settings apply" } else { "imported" }
}

/// One profile file read.
#[derive(Clone, Debug)]
pub struct LookFile {
    pub name: String,
    /// `crs:Group`, else `crs:Cluster`, else the folder / zip it came from.
    pub group: String,
    pub look: LookInfo,
    /// The file itself, kept in the library.
    pub bytes: Vec<u8>,
}

fn first(props: &Props, key: &str) -> Option<String> {
    props.get(key).and_then(|v| v.first()).map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
}

/// A quick look before parsing, so presets aren't parsed twice: a profile file names its type.
fn says_look(bytes: &[u8]) -> bool {
    let has = |needle: &[u8]| bytes.windows(needle.len()).any(|w| w == needle);
    has(b"PresetType") && has(b"Look")
}

/// Read `bytes` (file `name`) as a profile file. `None`: not one (a develop preset, a photo's
/// sidecar…); `Err`: one that can't be read. `dir_group` is its folder's or zip's name.
pub fn parse(name: &str, bytes: &[u8], dir_group: Option<String>) -> Option<Result<LookFile, String>> {
    if !name.to_ascii_lowercase().ends_with(".xmp") || !says_look(bytes) {
        return None;
    }
    let text = String::from_utf8_lossy(bytes);
    let d = match lightcraft_meta::parse_xmp(text.trim_start_matches('\u{feff}')) {
        Ok(d) => d,
        // a damaged file that announced itself as a profile
        Err(e) => return Some(Err(e.to_string())),
    };
    let props = &d.properties;
    if !first(props, "crs:PresetType").is_some_and(|t| t.eq_ignore_ascii_case("look")) {
        return None;
    }
    let stem = Path::new(name).file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "Profile".into());
    let name = first(props, "crs:Name").unwrap_or(stem);
    let group = first(props, "crs:Group")
        .or_else(|| first(props, "crs:Cluster"))
        .or_else(|| dir_group.as_deref().and_then(crate::preset_import::group_from_dir))
        .unwrap_or_else(|| "Imported".into());
    let (settings, _) = crate::crs::to_partial_report(props, Some(&d.values), crate::crs::Target::Any, crate::crs_masks::DEFAULT_ASPECT);
    let settings = if settings.as_object().is_none_or(serde_json::Map::is_empty) { Value::Null } else { settings };
    let look = LookInfo {
        uuid: first(props, "crs:UUID").map(|u| u.to_ascii_lowercase()).unwrap_or_default(),
        supports_amount: !first(props, "crs:SupportsAmount").is_some_and(|v| v.eq_ignore_ascii_case("false")),
        settings,
        color_table: first(props, "crs:RGBTable").map(|t| t.to_ascii_lowercase()),
    };
    Some(Ok(LookFile { name, group, look, bytes: bytes.to_vec() }))
}

/// The profile files inside a zip (`label`: the zip's path, for failures), with the zip's name as
/// the group of those in no named folder.
pub fn in_zip(label: &str, entries: &[(String, Vec<u8>)], found: &mut Vec<LookFile>, failed: &mut Vec<Value>) {
    let zip_group = Path::new(label).file_stem().map(|n| n.to_string_lossy().to_string());
    for (inner, data) in entries {
        let dir = inner.rsplit_once('/').map(|(d, _)| d.to_string()).filter(|d| crate::preset_import::group_from_dir(d).is_some());
        match parse(inner, data, dir.or_else(|| zip_group.clone())) {
            Some(Ok(l)) => found.push(l),
            Some(Err(e)) => failed.push(json!([format!("{label}/{inner}"), e])),
            None => {}
        }
    }
}

/// The profile files among `paths` for `profile.import`: files, folders (searched) and zips.
/// An `.xmp` named on its own that isn't a profile is reported; in folders and zips, presets
/// beside the profiles are passed over (packs mix them).
pub fn scan(paths: &[String], found: &mut Vec<LookFile>, failed: &mut Vec<Value>) {
    let read = |p: &Path| lightcraft_catalog::safe_file::read_regular(p, MAX_LOOK_BYTES).map_err(|e| e.to_string());
    let stem = |f: &Path| f.file_stem().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    for p in paths {
        let path = Path::new(p);
        if path.is_dir() {
            let xmp = |f: &Path| f.extension().is_some_and(|x| x.eq_ignore_ascii_case("xmp"));
            for f in crate::walk::files_in(path, None, crate::walk::Limits::default(), xmp).files {
                let group = f.parent().and_then(|d| d.file_name()).map(|n| n.to_string_lossy().to_string());
                match read(&f).map(|b| parse(&f.to_string_lossy(), &b, group)) {
                    Ok(Some(Ok(l))) => found.push(l),
                    Ok(Some(Err(e))) | Err(e) => failed.push(json!([stem(&f), e])),
                    Ok(None) => {}
                }
            }
        } else if path.extension().is_some_and(|x| x.eq_ignore_ascii_case("zip")) {
            // (zip read failures are `cube_files`' to report)
            if let Ok(b) = lightcraft_catalog::safe_file::read_regular(path, crate::preset_import::MAX_ZIP_TOTAL as u64)
                && let Ok(entries) = crate::preset_import::read_zip(&b)
            {
                in_zip(p, &entries, found, failed);
            }
        } else if path.extension().is_some_and(|x| x.eq_ignore_ascii_case("xmp")) {
            match read(path).map(|b| parse(p, &b, None)) {
                Ok(Some(Ok(l))) => found.push(l),
                Ok(Some(Err(e))) | Err(e) => failed.push(json!([stem(path), e])),
                Ok(None) => failed.push(json!([stem(path), "a develop preset, not a profile (import it with Import Presets)"])),
            }
        }
    }
}

/// Add `found` to the profile list `list` (with the copies kept in `dir`, the library's
/// `Profiles/` folder, when it is on disk). A profile already there (same UUID, else same name
/// and group) is updated in place and keeps its id. Returns the import rows.
pub fn merge(list: &mut Vec<LutProfile>, found: Vec<LookFile>, dir: Option<&Path>) -> Result<Vec<Value>, String> {
    let mut rows: Vec<Value> = Vec::new();
    for l in found {
        let same = list.iter().position(|p| {
            p.look.as_ref().is_some_and(|x| {
                if !x.uuid.is_empty() && !l.look.uuid.is_empty() { x.uuid == l.look.uuid } else { p.name == l.name && p.group == l.group }
            })
        });
        let unchanged = same.and_then(|i| list.get(i)).is_some_and(|p| p.name == l.name && p.group == l.group && p.look.as_ref() == Some(&l.look));
        let id = match same.and_then(|i| list.get(i)) {
            Some(p) => p.id.clone(),
            None => {
                let slug = crate::presets::slug(&format!("{}-{}", l.group, l.name));
                let mut id = format!("lut:{slug}");
                let mut n = 2;
                while list.iter().any(|p| p.id == id) {
                    id = format!("lut:{slug}-{n}");
                    n += 1;
                }
                id
            }
        };
        let mut row = json!({"id": id, "name": l.name, "group": l.group, "note": note(&l.look)});
        if l.look.color_table.is_some() {
            row["colorTable"] = json!("unsupported");
        }
        if !l.look.supports_amount {
            row["supportsAmount"] = json!(false);
        }
        if unchanged {
            row["existing"] = json!(true);
        } else {
            let file = match dir {
                Some(d) => {
                    let f = d.join(format!("{}.xmp", id.trim_start_matches("lut:")));
                    lightcraft_catalog::safe_file::write_atomic(&f, &l.bytes).map_err(|e| format!("{}: {e}", f.display()))?;
                    f.to_string_lossy().to_string()
                }
                None => String::new(),
            };
            let entry = LutProfile { id: id.clone(), name: l.name, group: l.group, file, look: Some(l.look) };
            match same.and_then(|i| list.get_mut(i)) {
                Some(p) => {
                    *p = entry;
                    row["updated"] = json!(true);
                }
                None => list.push(entry),
            }
        }
        // twice in one batch (a folder and its zip): one row
        if let Some(r) = rows.iter_mut().find(|r| r["id"] == row["id"]) {
            *r = row;
        } else {
            rows.push(row);
        }
    }
    Ok(rows)
}

/// Register a Look profile's settings with the pipeline (what it renders at its amount).
pub fn register(p: &LutProfile) {
    if let Some(l) = &p.look {
        lightcraft_pipeline::profiles::register_look(&p.id, lightcraft_pipeline::profiles::LookSettings::from_partial(&l.settings));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn presets_and_sidecars_are_not_profiles() {
        let preset = br#"<x:xmpmeta xmlns:x="adobe:ns:meta/"><rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#">
          <rdf:Description rdf:about="" xmlns:crs="http://ns.adobe.com/camera-raw-settings/1.0/" crs:PresetType="Normal" crs:Name="Look Good"/>
          </rdf:RDF></x:xmpmeta>"#;
        assert!(parse("Look Good.xmp", preset, None).is_none());
        assert!(parse("x.cube", b"PresetType Look", None).is_none());
        assert!(matches!(parse("broken.xmp", b"<x:xmpmeta crs:PresetType=\"Look\"", None), Some(Err(_))));
    }

    #[test]
    fn element_form_and_fallbacks() {
        let x = br#"<x:xmpmeta xmlns:x="adobe:ns:meta/"><rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#">
          <rdf:Description rdf:about="" xmlns:crs="http://ns.adobe.com/camera-raw-settings/1.0/">
           <crs:PresetType>Look</crs:PresetType><crs:SupportsAmount>False</crs:SupportsAmount><crs:Contrast2012>+12</crs:Contrast2012>
          </rdf:Description></rdf:RDF></x:xmpmeta>"#;
        let l = parse("/p/Moody Films/Dark One.xmp", x, Some("Moody Films".into())).unwrap().unwrap();
        assert_eq!(
            (l.name.as_str(), l.group.as_str(), l.look.supports_amount, l.look.color_table.as_deref()),
            ("Dark One", "Moody Films", false, None)
        );
        assert_eq!(l.look.settings["light"]["contrast"], json!(12.0));
    }
}
