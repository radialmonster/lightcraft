//! Import anyway (`importAnyway`): a file whose content the library has becomes a photo of its own when it is chosen,
//! and never when it is a library photo's file under another name.

use std::path::{Path, PathBuf};

use lightcraft_catalog::PhotoId;
use serde_json::{Value, json};

use super::import_move::write_png;
use crate::Session;

fn temp_dir(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("lc-anyway-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn import(s: &mut Session, paths: &[&Path], extra: Value) -> Value {
    let mut p = json!({ "paths": paths });
    if let (Some(o), Some(e)) = (p.as_object_mut(), extra.as_object()) {
        o.extend(e.clone());
    }
    s.execute("library.import", &p).unwrap()
}

fn hash(s: &Session, id: u64) -> String {
    s.catalog.photo(PhotoId(id)).unwrap().content_hash.clone().unwrap()
}

/// A library photo `lib/a.png` and `src/x.png`, a copy of its bytes.
fn library_and_copy(tag: &str) -> (PathBuf, Session, u64, PathBuf) {
    let d = temp_dir(tag);
    let (a, x) = (d.join("lib/a.png"), d.join("src/x.png"));
    write_png(&a, 41);
    std::fs::create_dir_all(x.parent().unwrap()).unwrap();
    std::fs::copy(&a, &x).unwrap();
    let mut s = Session::new().with_fs();
    let r = import(&mut s, &[&a], json!({}));
    let original = r["imported"][0].as_u64().unwrap();
    (d, s, original, x)
}

#[test]
fn a_chosen_content_duplicate_is_imported_as_a_photo_of_its_own() {
    let (d, mut s, original, x) = library_and_copy("in-place");
    let r = import(&mut s, &[&x], json!({}));
    assert_eq!(r["duplicates"][0]["existing"], original, "not chosen: a duplicate as before: {r}");
    let r = import(&mut s, &[&x], json!({"importAnyway": [x]}));
    let id = r["imported"][0].as_u64().unwrap_or_else(|| panic!("chosen: imported: {r}"));
    assert_ne!(id, original);
    let (old, new) = (hash(&s, original), hash(&s, id));
    assert_eq!(new, format!("{old}:dup{id}"), "the content form Photo ▸ Duplicate gives");
    // another file with these bytes is still a duplicate of the library's photo, not of the new one
    let y = d.join("src/y.png");
    std::fs::copy(&x, &y).unwrap();
    let scan = s.execute("library.importPreview", &json!({"paths": [y]})).unwrap();
    assert_eq!(scan["candidates"][0]["existing"], original, "{scan}");
    let r = import(&mut s, &[&y], json!({}));
    assert_eq!(r["duplicates"][0]["existing"], original, "{r}");
    // the file imported anyway is the new photo's: importing it again, chosen or not, adds nothing
    let r = import(&mut s, &[&x], json!({"importAnyway": [x]}));
    assert_eq!((r["imported"].as_array().map(Vec::len), &r["duplicates"][0]["reason"]), (Some(0), &json!("path")), "{r}");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn undoing_an_import_anyway_leaves_the_library_photo_and_a_later_import_can_take_it_again() {
    let (d, mut s, original, x) = library_and_copy("undo");
    let r = import(&mut s, &[&x], json!({"importAnyway": [x]}));
    let id = r["imported"][0].as_u64().unwrap();
    s.execute("edit.undo", &json!({})).unwrap();
    assert!(s.catalog.photo(PhotoId(id)).is_none_or(|p| p.deleted), "undone");
    assert!(s.catalog.photo(PhotoId(original)).is_some_and(|p| !p.deleted), "the library's photo stays");
    let r = import(&mut s, &[&x], json!({}));
    assert_eq!(r["duplicates"][0]["existing"], original, "{r}");
    let r = import(&mut s, &[&x], json!({"importAnyway": [x]}));
    assert_eq!(r["imported"].as_array().map(Vec::len), Some(1), "{r}");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn copy_and_move_import_a_chosen_duplicate_as_a_copy_and_keep_its_source() {
    for mode in ["copy", "move"] {
        let (d, mut s, original, x) = library_and_copy(mode);
        let dest = d.join("dest");
        let r = import(&mut s, &[&x], json!({"importAnyway": [x], "mode": mode, "destination": dest}));
        let id = r["imported"][0].as_u64().unwrap_or_else(|| panic!("{mode}: {r}"));
        let lightcraft_catalog::Source::File { path } = &s.catalog.photo(PhotoId(id)).unwrap().source else { panic!() };
        assert!(Path::new(path).starts_with(&dest) && Path::new(path).exists(), "{mode}: a copy in the destination: {path}");
        assert!(x.exists(), "{mode}: the source stays");
        assert!(hash(&s, id).starts_with(&format!("{}:dup", hash(&s, original))), "{mode}");
        if mode == "move" {
            let kept = r["kept"].as_array().into_iter().flatten().any(|k| k["path"] == json!(x));
            assert!(kept, "a move says why the source stays: {r}");
        }
        let _ = std::fs::remove_dir_all(d);
    }
}

/// The library photo's own file under another name is never imported as a second photo: a Move would remove it, and
/// two records would write one sidecar.
#[cfg(unix)]
#[test]
fn a_library_photos_file_under_another_name_stays_a_duplicate() {
    let (d, mut s, original, _) = library_and_copy("names");
    let a = d.join("lib/a.png");
    let (hard, soft, dotted) = (d.join("src/hard.png"), d.join("src/soft.png"), d.join("lib/./a.png"));
    std::fs::hard_link(&a, &hard).unwrap();
    std::os::unix::fs::symlink(&a, &soft).unwrap();
    for (f, mode) in [(&hard, "add"), (&soft, "add"), (&dotted, "add"), (&hard, "move"), (&soft, "move")] {
        let dest = d.join("dest");
        let r = import(&mut s, &[f], json!({"importAnyway": [f], "mode": mode, "destination": dest}));
        assert_eq!(r["imported"].as_array().map(Vec::len), Some(0), "{f:?} {mode}: {r}");
        assert_eq!(r["duplicates"][0]["existing"], original, "{f:?} {mode}: {r}");
        assert!(a.exists(), "{f:?} {mode}: the library's file stays");
    }
    let _ = std::fs::remove_dir_all(d);
}

/// A library photo with no stored hash whose file now has another photo's content: that file, reached through a
/// linked folder, is still that photo's file and stays a duplicate; a real copy of the same size is imported.
#[cfg(unix)]
#[test]
fn a_library_photos_file_with_no_stored_hash_stays_a_duplicate_under_another_name() {
    let (d, mut s, original, x) = library_and_copy("unhashed");
    let p = d.join("other/p.png");
    write_png(&p, 42);
    let r = import(&mut s, &[&p], json!({}));
    let unhashed = PhotoId(r["imported"][0].as_u64().unwrap());
    std::fs::copy(d.join("lib/a.png"), &p).unwrap();
    let ph = s.catalog.photo(unhashed).unwrap();
    let file_size = std::fs::metadata(&p).unwrap().len();
    let (width, height, preview_only, preview_checked) = (ph.width, ph.height, ph.preview_only.clone(), ph.preview_checked.clone());
    let op = lightcraft_catalog::Op::SetContent { id: unhashed, width, height, file_size, content_hash: None, preview_only, preview_checked };
    s.catalog.apply(op).unwrap();
    let link = d.join("link");
    std::os::unix::fs::symlink(d.join("other"), &link).unwrap();
    let linked = link.join("p.png");
    for mode in ["add", "move"] {
        let r = import(&mut s, &[&linked], json!({"importAnyway": [linked], "mode": mode, "destination": d.join("dest")}));
        assert_eq!(r["imported"].as_array().map(Vec::len), Some(0), "{mode}: {r}");
        assert_eq!(r["duplicates"][0]["existing"], original, "{mode}: {r}");
        assert!(p.exists(), "{mode}: the library's file stays");
    }
    let r = import(&mut s, &[&x], json!({"importAnyway": [x]}));
    assert_eq!(r["imported"].as_array().map(Vec::len), Some(1), "a real copy of that size still goes in: {r}");
    let _ = std::fs::remove_dir_all(d);
}

/// Two chosen files with one new content: the first is the original, the second a photo of its own; a hard link to
/// the first is that file and stays a duplicate.
#[test]
fn in_one_batch_the_first_file_stays_the_original() {
    let d = temp_dir("batch");
    let (x, y) = (d.join("x.png"), d.join("y.png"));
    write_png(&x, 42);
    std::fs::copy(&x, &y).unwrap();
    let mut paths = vec![x.clone(), y.clone()];
    #[cfg(unix)]
    {
        let z = d.join("z.png");
        std::fs::hard_link(&x, &z).unwrap();
        paths.push(z);
    }
    let mut s = Session::new().with_fs();
    let refs: Vec<&Path> = paths.iter().map(PathBuf::as_path).collect();
    let r = import(&mut s, &refs, json!({"importAnyway": paths}));
    let ids: Vec<u64> = r["imported"].as_array().unwrap().iter().filter_map(Value::as_u64).collect();
    assert_eq!(ids.len(), 2, "{r}");
    let (first, second) = (hash(&s, ids[0]), hash(&s, ids[1]));
    assert!(!first.contains(":dup") && second.starts_with(&format!("{first}:dup")), "{first} {second}");
    // (and names the first file's photo, not the one imported anyway)
    #[cfg(unix)]
    assert_eq!((&r["duplicates"][0]["path"], &r["duplicates"][0]["existing"]), (&json!(paths[2]), &json!(ids[0])), "{r}");
    let _ = std::fs::remove_dir_all(d);
}

/// A match in Recently Deleted follows the choice for deleted photos.
#[test]
fn a_match_in_recently_deleted_is_not_imported_anyway() {
    let (d, mut s, original, x) = library_and_copy("deleted");
    s.execute("photo.delete", &json!({"ids": [original]})).unwrap();
    let r = import(&mut s, &[&x], json!({"importAnyway": [x], "onDeleted": "skip"}));
    assert_eq!(r["imported"].as_array().map(Vec::len), Some(0), "{r}");
    assert_eq!(r["duplicates"][0]["existingDeleted"], true, "{r}");
    let _ = std::fs::remove_dir_all(d);
}

/// A chosen file reads its own sidecar, as a new file does (a duplicate's is not looked up).
#[test]
fn a_chosen_duplicate_keeps_its_own_sidecar() {
    let (d, mut s, original, x) = library_and_copy("sidecar");
    let xmp = r#"<x:xmpmeta xmlns:x="adobe:ns:meta/"><rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#"><rdf:Description rdf:about="" xmlns:xmp="http://ns.adobe.com/xap/1.0/" xmp:Rating="4"/></rdf:RDF></x:xmpmeta>"#;
    std::fs::write(d.join("src/x.xmp"), xmp).unwrap();
    let r = import(&mut s, &[&x], json!({"importAnyway": [x]}));
    let id = r["imported"][0].as_u64().unwrap();
    let rating = |id: u64| s.catalog.photo(PhotoId(id)).unwrap().rating;
    assert!(rating(id) > rating(original), "{r}");
    let _ = std::fs::remove_dir_all(d);
}

/// A file imported anyway leaves the content to the library's photo: another file with it later in the same import
/// is a duplicate of that photo.
#[test]
fn a_later_file_in_the_same_import_still_matches_the_library_photo() {
    let (d, mut s, original, x) = library_and_copy("same-import");
    let y = d.join("src/y.png");
    std::fs::copy(&x, &y).unwrap();
    let r = import(&mut s, &[&x, &y], json!({"importAnyway": [x]}));
    assert_eq!(r["imported"].as_array().map(Vec::len), Some(1), "{r}");
    assert_eq!((&r["duplicates"][0]["path"], &r["duplicates"][0]["existing"]), (&json!(y), &json!(original)), "{r}");
    let _ = std::fs::remove_dir_all(d);
}
