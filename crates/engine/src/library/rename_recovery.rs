//! Bridge the gap between moving originals and durably recording the catalog operation.
//! Only the catalog is repaired at open. Never execute filesystem commands from a journal.
use std::{collections::HashMap, fs, io, path::Path};

use crate::{EngineError, Op, PhotoId, Result, Session, cmd::missing, rename};
use lightcraft_catalog::Source;
use serde::{Deserialize, Serialize};

pub(super) const INTENT: &str = "rename-pending.json";

#[derive(Serialize, Deserialize)]
struct Intent {
    id: PhotoId,
    from: String,
    to: String,
    share: rename::StemShare,
}

impl Session {
    pub(crate) fn remember_file_moves(&mut self, moves: &[(String, String)], op: &Op, shares: &rename::StemShares) -> Result<()> {
        if moves.is_empty() || self.library.as_ref().is_none_or(|lib| lib.folder.is_none()) {
            return Ok(());
        }
        // Make the starting paths durable too, including any pending relinks.
        if !self.pending_log.is_empty() || self.library.as_ref().is_some_and(|lib| lib.rename_pending) {
            self.persist()?;
        }
        self.flush_log()?;
        let Some(lib) = self.library.as_mut() else { return Ok(()) };
        if lib.blocked.contains(&INTENT) {
            return Err(EngineError::Other(format!("Cannot overwrite unreadable {INTENT} in the library")));
        }
        let sources: HashMap<_, _> = moves.iter().map(|(a, b)| (b, a)).collect();
        let intents: Vec<_> = rename::file_sources(op)
            .into_iter()
            .filter_map(|(id, to)| {
                let from = (*sources.get(&to)?).clone();
                let share = rename::share_of(shares, &from, &to).unwrap_or_default();
                Some(Intent { id, from, to, share })
            })
            .collect();
        let bytes = serde_json::to_vec(&intents).map_err(|e| EngineError::Other(e.to_string()))?;
        lib.files.write_atomic(INTENT, &bytes).map_err(|e| EngineError::Other(format!("cannot record the file move: {e}")))?;
        lib.rename_pending = true;
        Ok(())
    }

    pub(super) fn recover_file_moves(&mut self) {
        let Some(lib) = self.library.as_mut().filter(|lib| lib.folder.is_some()) else { return };
        let intents = match lib
            .files
            .read(INTENT)
            .and_then(|data| data.map(|v| serde_json::from_slice::<Vec<Intent>>(&v).map_err(io::Error::other)).transpose())
        {
            Ok(None) => return,
            Ok(Some(intents)) => intents,
            Err(e) => {
                lib.blocked.push(INTENT);
                lib.settings_warnings.push(format!("Cannot read interrupted rename: {e}"));
                return;
            }
        };
        let mut ops = Vec::new();
        let mut unverified = 0;
        let mut shares = rename::StemShares::new();
        for Intent { id, from, to, share } in intents {
            let Some(photo) = self.catalog.photo(id) else { continue };
            let Source::File { path } = &photo.source else { continue };
            let other = if *path == from {
                shares.insert((from, to.clone()), share);
                to
            } else if *path == to {
                shares.insert((from.clone(), to), share);
                from
            } else {
                continue;
            };
            // A disconnected volume or a permissions failure is not evidence of a move.
            if !fs::symlink_metadata(path).is_err_and(|e| e.kind() == io::ErrorKind::NotFound) {
                continue;
            }
            if Path::new(path).parent().is_some_and(Path::is_dir)
                && fs::symlink_metadata(&other).is_ok_and(|m| m.is_file())
                && missing::stored_hash(photo).is_some_and(|hash| missing::file_hash(&other).as_deref() == Some(hash))
                && let Some(name) = Path::new(&other).file_name().and_then(|n| n.to_str())
            {
                ops.push(Op::SetFile { id, file_name: name.to_owned(), source: Source::File { path: other } });
            } else {
                unverified += 1;
            }
        }
        lib.settings_warnings
            .push(format!("Interrupted rename. {} verified path corrections, {unverified} unverified. Check originals and sidecars.", ops.len()));
        lib.rename_pending = true;
        let result = if ops.is_empty() {
            Ok(())
        } else {
            self.commit("Recover interrupted rename", Op::Batch { ops }).map(|()| {
                if let Some(step) = self.undo.last_mut() {
                    rename::repair_inverse_names(&mut step.op);
                    step.stem_shares = shares;
                }
            })
        };
        if let Err(e) = result.and_then(|()| self.persist())
            && let Some(lib) = self.library.as_mut()
        {
            lib.settings_warnings.push(format!("Cannot save interrupted rename recovery: {e}"));
        }
    }
}
