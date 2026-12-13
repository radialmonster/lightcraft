//! Issue #1001: profile files of the other app (XMP with `crs:PresetType="Look"`) are profiles,
//! never presets, whichever import they come through, and the presets that name them use them.

use std::path::PathBuf;

use serde_json::{Value, json};

use crate::Session;

fn temp_dir(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("lc-look-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// A synthetic profile file shaped like the ones packs ship: attributes, then the localized
/// name/group children. `table`: carry an `RGBTable` id and its (opaque, made-up) encoded table.
fn look_xmp(name: &str, group: Option<&str>, uuid: &str, highlights: i32, table: bool) -> String {
    let table_attrs = if table {
        let id = "0123456789ABCDEF0123456789ABCDEF";
        // printable filler standing in for the encoded table (it isn't decoded)
        let body: String = (0..4096).map(|i| char::from(b'!' + (i % 90) as u8)).filter(|c| !matches!(c, '"' | '&' | '<' | '>')).collect();
        format!(r#"crs:RGBTable="{id}" crs:Table_{id}="{body}""#)
    } else {
        String::new()
    };
    let group = group.map(|g| format!(r#"<crs:Group><rdf:Alt><rdf:li xml:lang="x-default">{g}</rdf:li></rdf:Alt></crs:Group>"#)).unwrap_or_default();
    format!(
        r#"<x:xmpmeta xmlns:x="adobe:ns:meta/"><rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#">
 <rdf:Description rdf:about="" xmlns:crs="http://ns.adobe.com/camera-raw-settings/1.0/"
   crs:PresetType="Look" crs:Cluster="Pack Cluster" crs:UUID="{uuid}" crs:SupportsAmount="True"
   crs:SupportsColor="True" crs:SupportsMonochrome="True" crs:SupportsHighDynamicRange="True"
   crs:SupportsNormalDynamicRange="True" crs:SupportsSceneReferred="True" crs:SupportsOutputReferred="True"
   crs:CameraModelRestriction="" crs:Copyright="Someone" crs:ContactInfo="someone@example.com" crs:Version="15.0"
   crs:ProcessVersion="11.0" crs:Highlights2012="{highlights}" crs:ConvertToGrayscale="False" {table_attrs} crs:HasSettings="True">
  <crs:Name><rdf:Alt><rdf:li xml:lang="x-default">{name}</rdf:li></rdf:Alt></crs:Name>
  <crs:ShortName><rdf:Alt><rdf:li xml:lang="x-default">{name}</rdf:li></rdf:Alt></crs:ShortName>
  <crs:SortName><rdf:Alt><rdf:li xml:lang="x-default">{name}</rdf:li></rdf:Alt></crs:SortName>
  {group}
  <crs:Description><rdf:Alt><rdf:li xml:lang="x-default">A test profile</rdf:li></rdf:Alt></crs:Description>
 </rdf:Description></rdf:RDF></x:xmpmeta>"#
    )
}

/// A develop preset naming a profile through `crs:Look`.
fn preset_xmp(name: &str, uuid: &str, look: &str, look_group: &str, look_uuid: &str) -> String {
    format!(
        r#"<x:xmpmeta xmlns:x="adobe:ns:meta/"><rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#">
 <rdf:Description rdf:about="" xmlns:crs="http://ns.adobe.com/camera-raw-settings/1.0/"
   crs:PresetType="Normal" crs:UUID="{uuid}" crs:Exposure2012="0" crs:GrainAmount="20" crs:HasSettings="True">
  <crs:Name><rdf:Alt><rdf:li xml:lang="x-default">{name}</rdf:li></rdf:Alt></crs:Name>
  <crs:Look><rdf:Description crs:Name="{look}" crs:Amount="0.5" crs:UUID="{look_uuid}">
   <crs:Group><rdf:Alt><rdf:li xml:lang="x-default">{look_group}</rdf:li></rdf:Alt></crs:Group>
  </rdf:Description></crs:Look>
 </rdf:Description></rdf:RDF></x:xmpmeta>"#
    )
}

const MB1: &str = "AAAABBBBCCCCDDDDEEEEFFFF00001111";
const NOTE_TABLE: &str = "imported; its colour table isn't supported yet, so only its settings apply";

fn rows(r: &Value, key: &str) -> Vec<Value> {
    r[key].as_array().cloned().unwrap_or_default()
}

#[test]
fn profile_import_takes_a_look_xmp_as_a_profile() {
    let src = temp_dir("pimport");
    std::fs::write(src.join("mb1.xmp"), look_xmp("mb1 profile", Some("Erich B&amp;W"), MB1, -40, true)).unwrap();
    std::fs::write(src.join("plain.xmp"), look_xmp("plain", None, "", -10, false)).unwrap();
    let mut s = Session::new();
    let presets_before = s.presets.len();
    let r = s.execute("profile.import", &json!({"paths": [src.join("mb1.xmp").to_string_lossy(), src.join("plain.xmp").to_string_lossy()]})).unwrap();
    assert_eq!(rows(&r, "failed"), Vec::<Value>::new(), "{r}");
    let got = rows(&r, "imported");
    assert_eq!(got.len(), 2, "{r}");
    assert_eq!((got[0]["name"].as_str(), got[0]["group"].as_str()), (Some("mb1 profile"), Some("Erich B&W")));
    assert_eq!((got[0]["colorTable"].as_str(), got[0]["note"].as_str()), (Some("unsupported"), Some(NOTE_TABLE)), "{r}");
    // no group: the pack's cluster; no table: nothing to say about one
    assert_eq!((got[1]["group"].as_str(), got[1].get("colorTable"), got[1]["note"].as_str()), (Some("Pack Cluster"), None, Some("imported")));
    assert!(!r.to_string().contains("RGBTable") && !r.to_string().contains("Table_"), "no field-name noise: {r}");
    assert_eq!(s.presets.len(), presets_before, "a profile is never a preset");
    let id = got[0]["id"].as_str().unwrap().to_string();
    let p = s.lut_profiles.iter().find(|p| p.id == id).unwrap();
    let look = p.look.as_ref().unwrap();
    assert_eq!(
        (look.uuid.as_str(), look.supports_amount, look.color_table.as_deref()),
        (&*MB1.to_ascii_lowercase(), true, Some("0123456789abcdef0123456789abcdef"))
    );
    assert_eq!(look.settings["light"]["highlights"], json!(-40.0));
    // listed and choosable, marked as missing its colour table
    let list = s.execute("profiles.list", &json!({})).unwrap();
    let listed = list.as_array().unwrap().iter().find(|x| x["id"] == id.as_str()).cloned().unwrap();
    assert_eq!(listed["colorTable"], json!("unsupported"), "{listed}");
    let _ = std::fs::remove_dir_all(&src);
}

/// A preset import that holds both a profile and a preset naming it (either order): the profile
/// goes to the profiles, the preset uses it and says its colour table isn't supported yet.
#[test]
fn preset_import_routes_look_files_to_profiles_in_either_order() {
    for reversed in [false, true] {
        let src = temp_dir(&format!("preorder-{reversed}"));
        let look = src.join("mb1.xmp");
        let preset = src.join("b&w soft.xmp");
        std::fs::write(&look, look_xmp("mb1 profile", Some("Erich B&amp;W"), MB1, -40, true)).unwrap();
        std::fs::write(&preset, preset_xmp("BW Soft", "p1", "mb1 profile", "Erich B&amp;W", MB1)).unwrap();
        let mut paths = vec![look.to_string_lossy().to_string(), preset.to_string_lossy().to_string()];
        if reversed {
            paths.reverse();
        }
        let mut s = Session::new();
        let r = s.execute("preset.import", &json!({"paths": paths})).unwrap();
        let presets = rows(&r, "imported");
        assert_eq!(presets.len(), 1, "only the preset is a preset: {r}");
        let profiles = rows(&r, "profiles");
        assert_eq!(profiles.len(), 1, "{r}");
        let id = profiles[0]["id"].as_str().unwrap();
        assert_eq!(profiles[0]["note"], json!(NOTE_TABLE));
        assert_eq!(presets[0]["profile"]["id"], json!(id), "{r}");
        assert_eq!(presets[0]["unmapped"], json!(["Profile “mb1 profile”: its colour table isn't supported yet"]), "{r}");
        assert!(!r.to_string().contains("RGBTable"), "{r}");
        assert_eq!(rows(&r, "failed"), Vec::<Value>::new());
        let p = s.presets.iter().find(|p| p.name == "BW Soft").unwrap();
        assert_eq!((p.settings["profile"]["id"].as_str(), p.settings["profile"]["amount"].as_f64()), (Some(id), Some(50.0)));
        let _ = std::fs::remove_dir_all(&src);
    }
}

#[test]
fn zips_mixing_presets_and_profiles_split_them_in_either_order() {
    let look = look_xmp("mb1 profile", Some("Erich B&amp;W"), MB1, -40, true);
    let preset = preset_xmp("BW Soft", "p1", "mb1 profile", "Erich B&amp;W", MB1);
    for reversed in [false, true] {
        let mut entries: Vec<(&str, &[u8])> = vec![("Pack/Profiles/mb1.xmp", look.as_bytes()), ("Pack/Presets/bw-soft.xmp", preset.as_bytes())];
        if reversed {
            entries.reverse();
        }
        let src = temp_dir(&format!("zip-{reversed}"));
        let zip = src.join("pack.zip");
        std::fs::write(&zip, crate::preset_import::tests::zip(&entries, true)).unwrap();
        // the preset import of the zip
        let mut s = Session::new();
        let r = s.execute("preset.import", &json!({"paths": [zip.to_string_lossy()]})).unwrap();
        assert_eq!((rows(&r, "imported").len(), rows(&r, "profiles").len(), rows(&r, "failed").len()), (1, 1, 0), "{r}");
        let id = r["profiles"][0]["id"].as_str().unwrap().to_string();
        assert_eq!(r["imported"][0]["profile"]["id"], json!(id), "{r}");
        // the app imports a zip through both commands, profiles first: one profile, still used
        let mut s = Session::new();
        let p = s.execute("profile.import", &json!({"paths": [zip.to_string_lossy()]})).unwrap();
        assert_eq!((rows(&p, "imported").len(), rows(&p, "failed").len()), (1, 0), "the preset in it isn't a profile: {p}");
        let r = s.execute("preset.import", &json!({"paths": [zip.to_string_lossy()]})).unwrap();
        assert_eq!(rows(&r, "profiles")[0]["existing"], json!(true), "{r}");
        assert_eq!(s.lut_profiles.len(), 1);
        assert_eq!(r["imported"][0]["profile"]["id"], p["imported"][0]["id"], "{r}");
        let _ = std::fs::remove_dir_all(&src);
    }
}

/// Two profiles of one name in different groups: the preset's UUID picks its own even when its
/// group would pick the other.
#[test]
fn uuid_match_beats_a_same_name_profile_in_another_group() {
    let src = temp_dir("uuid");
    std::fs::write(src.join("a.xmp"), look_xmp("Portra", Some("Pack A"), "11111111111111111111111111111111", -10, false)).unwrap();
    std::fs::write(src.join("b.xmp"), look_xmp("Portra", Some("Pack B"), "22222222222222222222222222222222", -20, false)).unwrap();
    std::fs::write(src.join("p.xmp"), preset_xmp("Uses B", "p9", "Portra", "Pack A", "22222222222222222222222222222222")).unwrap();
    let mut s = Session::new();
    let r = s.execute("profile.import", &json!({"paths": [src.join("a.xmp").to_string_lossy(), src.join("b.xmp").to_string_lossy()]})).unwrap();
    let b = r["imported"][1]["id"].as_str().unwrap().to_string();
    assert_eq!(r["imported"][1]["group"], json!("Pack B"));
    let r = s.execute("preset.import", &json!({"paths": [src.join("p.xmp").to_string_lossy()]})).unwrap();
    assert_eq!(r["imported"][0]["profile"]["id"], json!(b), "{r}");
    assert_eq!(r["imported"][0]["unmapped"], json!([]), "no table, nothing missing: {r}");
    let _ = std::fs::remove_dir_all(&src);
}

/// A profile's own settings render at its amount, on top of the photo's, like our built-in profiles.
#[test]
fn look_settings_apply_at_the_profile_amount() {
    let src = temp_dir("amount");
    std::fs::write(src.join("hl.xmp"), look_xmp("Highlights Down", Some("Amount Test"), "33333333333333333333333333333333", -40, false)).unwrap();
    let mut s = Session::with_demo();
    let r = s.execute("profile.import", &json!({"paths": [src.join("hl.xmp").to_string_lossy()]})).unwrap();
    let id = r["imported"][0]["id"].as_str().unwrap().to_string();
    let photo = s.catalog.photos().next().unwrap().id;
    s.execute("library.select", &json!({"ids": [photo.0]})).unwrap();
    s.execute("develop.set", &json!({"control": "light.highlights", "value": 10})).unwrap();
    let own = s.develop_of(photo).unwrap().light.highlights;
    for (amount, want) in [(0.0, own), (50.0, own - 20.0), (100.0, own - 40.0), (200.0, own - 80.0)] {
        s.execute("develop.profile", &json!({"id": id, "amount": amount})).unwrap();
        let d = s.develop_of(photo).unwrap();
        assert_eq!(d.light.highlights, own, "the photo's own value is kept");
        let e = lightcraft_pipeline::profiles::effective(&d);
        assert_eq!(e.light.highlights, want.clamp(-100.0, 100.0), "amount {amount}");
    }
    let looked = s.render_now(photo, 48, 32).unwrap().image;
    s.execute("develop.profile", &json!({"id": id, "amount": 0})).unwrap();
    assert_ne!(s.render_now(photo, 48, 32).unwrap().image.data, looked.data, "the settings render");
    let _ = std::fs::remove_dir_all(&src);
}

/// A library keeps its Look profiles (and their settings) across a restart.
#[test]
fn look_profiles_survive_a_restart() {
    let src = temp_dir("restart-src");
    let lib = temp_dir("restart-lib");
    std::fs::write(src.join("mb1.xmp"), look_xmp("mb1 profile", Some("Erich"), MB1, -40, true)).unwrap();
    let mut s = Session::new().with_fs();
    s.open_library(&lib, true).unwrap();
    let r = s.execute("profile.import", &json!({"paths": [src.join("mb1.xmp").to_string_lossy()]})).unwrap();
    let id = r["imported"][0]["id"].as_str().unwrap().to_string();
    let saved = s.lut_profiles.clone();
    let file = PathBuf::from(&saved[0].file);
    assert!(file.starts_with(&lib) && file.is_file(), "the library keeps a copy of the file: {}", file.display());
    s.close_library().unwrap();
    drop(s);
    // a new process: nothing registered until the library opens
    lightcraft_pipeline::profiles::unregister_look(&id);
    let mut s = Session::new().with_fs();
    s.open_library(&lib, false).unwrap();
    assert_eq!(s.lut_profiles, saved);
    let mut d = lightcraft_develop::DevelopSettings::default();
    d.profile.id = id.clone();
    assert_eq!(lightcraft_pipeline::profiles::effective(&d).light.highlights, -40.0, "its settings render again");
    // deleting it removes the copy and the settings
    s.execute("profile.deleteImported", &json!({"id": id})).unwrap();
    assert!(!file.exists());
    assert_eq!(lightcraft_pipeline::profiles::effective(&d).light.highlights, 0.0);
    s.close_library().unwrap();
    let _ = std::fs::remove_dir_all(&src);
    let _ = std::fs::remove_dir_all(&lib);
}

/// Saved profile lists from before Look profiles still load, as LUT profiles.
#[test]
fn old_saved_profile_entries_still_load() {
    let old = json!({"id": "lut:films-portra", "name": "Portra", "group": "Films", "file": "/x/Profiles/films-portra.cube"});
    let p: crate::cmd::lut_profiles::LutProfile = serde_json::from_value(old.clone()).unwrap();
    assert_eq!(p.look, None);
    assert_eq!(serde_json::to_value(&p).unwrap(), old, "a LUT entry saves as it did");
}
