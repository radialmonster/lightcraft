//! Import anyway ([`super::ImportOptions::import_anyway`]): a file whose content the library, or an earlier file of
//! this import, already has is imported as a photo of its own, as long as it is not one of those files under
//! another name.

use std::collections::{HashMap, HashSet};
use std::path::Path;

use lightcraft_catalog::{Photo, PhotoId, Source};

/// The files a person chose to import although their content is known, and what they must not be.
#[derive(Default)]
pub(super) struct Anyway {
    /// The chosen paths, as [`super::job::normalize_import_path`] spells them.
    chosen: HashSet<String>,
    /// Content (without a Duplicate's `:dup<id>`) → the library's photos with it: (photo, in Recently Deleted, file).
    library: HashMap<String, Vec<(PhotoId, bool, String)>>,
    /// Content → the files this import already takes with it.
    arrived: HashMap<String, Vec<String>>,
}

/// The content a stored hash stands for: a Duplicate's own hash is the original's plus `:dup<id>`.
fn base(hash: &str) -> &str {
    hash.split(':').next().unwrap_or(hash)
}

impl Anyway {
    pub(super) fn new(paths: &HashSet<String>) -> Self {
        Anyway { chosen: paths.iter().map(|p| super::job::normalize_import_path(p)).collect(), ..Default::default() }
    }

    pub(super) fn chose(&self, path: &str) -> bool {
        !self.chosen.is_empty() && self.chosen.contains(&super::job::normalize_import_path(path))
    }

    /// Remember a library photo's file by its content (only when something was chosen).
    pub(super) fn note_library(&mut self, p: &Photo) {
        if let (false, Some(hash), Source::File { path }) = (self.chosen.is_empty(), &p.content_hash, &p.source) {
            self.library.entry(base(hash).to_owned()).or_default().push((p.id, p.deleted, path.clone()));
        }
    }

    /// A file this import takes (only when something was chosen).
    pub(super) fn note_arrived(&mut self, hash: Option<&String>, path: &str) {
        if let (false, Some(hash)) = (self.chosen.is_empty(), hash) {
            self.arrived.entry(base(hash).to_owned()).or_default().push(path.to_owned());
        }
    }

    /// Whether `path`, whose content `hash` is that of `existing` (`None`: an earlier file of this import), is imported
    /// anyway: it was chosen, the match is not in Recently Deleted (that follows [`super::OnDeleted`]), and it is
    /// known not to be the file of any photo or earlier file with this content, nor of a library photo of its size
    /// with no stored hash (`unhashed`; `None`: too many to tell). A file whose identity can't be told is not imported.
    pub(super) fn lets_in(&self, path: &str, hash: &str, existing: Option<PhotoId>, unhashed: Option<&[(PhotoId, String)]>) -> bool {
        let (true, Some(unhashed)) = (self.chose(path), unhashed) else {
            return false;
        };
        let photos = self.library.get(base(hash)).map(Vec::as_slice).unwrap_or_default();
        let matched = existing.is_none_or(|id| photos.iter().any(|(p, deleted, _)| *p == id && !deleted));
        let mut others = photos
            .iter()
            .map(|(_, _, file)| file)
            .chain(self.arrived.get(base(hash)).into_iter().flatten())
            .chain(unhashed.iter().map(|(_, file)| file));
        matched && others.all(|file| lightcraft_catalog::safe_file::same_file_identity(Path::new(path), Path::new(file)) == Some(false))
    }
}
