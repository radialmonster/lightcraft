//! Safe start (issue #260): a launch whose window's renderer came up but which never presented
//! its first frame — it died, panicked or hung and was ended while opening the library, setting
//! up its window or drawing — leaves the window-init marker behind with the phase it was in
//! (`window_gpu::Phase`). Started the same way again it would most likely fail the same way, so
//! the next launch starts safely instead, for this launch only:
//!
//! - GPU rendering is off (photos render on the CPU); the saved preference is left as it is.
//! - Nothing from the last session is restored that may have caused it: the view opens on the
//!   Photo Grid rather than the photo last shown in Detail, and when the launch died opening the
//!   library, the library is not opened by itself — the list of recent libraries is shown, from
//!   which the same one can be opened again (a library named on the command line or in
//!   `LIGHTCRAFT_LIBRARY` is still opened: that was asked for now).
//! - A notice says why and how to go back: the next start is a normal one.
//!
//! The marker machinery (its lock against a second copy starting at the same time, its hand-off on
//! a relaunch) is the window renderer's, in `window_gpu`.

use crate::window_gpu::Phase;
use lightcraft_ui_egui::panels::library_problem::Launch;

/// This launch starts safely because the last one never presented its first frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct SafeStart {
    /// What the last launch was doing when it stopped.
    pub(crate) died: Phase,
}

/// Whether this launch starts safely: the last launch left a phase behind (`launch_died`,
/// `window_gpu::Chosen`). Not when it was restarted after its GPU device was lost: that restart
/// is a known cause, already handled (GPU rendering off) and explained.
pub(crate) fn decide(launch_died: Option<Phase>, gpu_lost_restart: bool) -> Option<SafeStart> {
    launch_died.filter(|_| !gpu_lost_restart).map(|died| SafeStart { died })
}

impl SafeStart {
    /// The library to open: the recent libraries to choose from instead of the one the last launch
    /// died opening. Only for the library chosen by the settings (the last one opened, or the
    /// default location): one named for this launch (`--library`, `LIGHTCRAFT_LIBRARY`, a catalog
    /// opened from the file manager) or a `--memory` session is opened as asked; `launch_plan`
    /// offers the Alt choice for exactly the former.
    pub(crate) fn launch(self, launch: Launch) -> Launch {
        match launch {
            Launch::Open { dir: Some(_), alt_asks: true, .. } if self.died == Phase::Library => Launch::Ask,
            other => other,
        }
    }

    /// For the user: what happened, what is different now, and the way back.
    pub(crate) fn notice(self, asks_for_library: bool, log_file: Option<&std::path::Path>) -> String {
        let library =
            if asks_for_library { ", the library it was opening is not opened by itself (choose it from the list to open it again)" } else { "" };
        let log = log_file.map(|p| format!(" What happened is in the log file, {}.", p.display())).unwrap_or_default();
        format!(
            "LightCraft did not finish starting last time: it stopped while {}. To be safe, this start has GPU rendering off{library} and opens on \
             the Photo Grid. Your settings are unchanged, and the next start is a normal one: quit and start LightCraft again to go back.{log}",
            self.died.doing(),
        )
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn open(alt_asks: bool) -> Launch {
        Launch::Open { dir: Some(PathBuf::from("/photos/library")), alt_asks, remembered: true }
    }

    /// Only a launch that left a phase behind makes the next one safe, and not when the restart
    /// after a lost GPU device already explains it.
    #[test]
    fn a_launch_that_never_drew_makes_the_next_one_safe() {
        assert_eq!(decide(None, false), None, "the last launch drew its first frame (or died in its renderer)");
        for phase in [Phase::Library, Phase::Interface, Phase::FirstFrame] {
            assert_eq!(decide(Some(phase), false), Some(SafeStart { died: phase }));
            assert_eq!(decide(Some(phase), true), None, "restarted after a lost GPU device");
        }
    }

    /// A launch that died opening the library lists the recent libraries instead of opening it
    /// again; one named for this launch is still opened, and a later phase opens the library.
    #[test]
    fn the_library_that_stopped_the_launch_is_not_opened_by_itself() {
        let library = SafeStart { died: Phase::Library };
        assert_eq!(library.launch(open(true)), Launch::Ask);
        assert_eq!(library.launch(Launch::Ask), Launch::Ask);
        let none = Launch::Open { dir: None, alt_asks: true, remembered: false };
        assert_eq!(library.launch(none.clone()), none, "nowhere to keep a library: the problem window says so");
        for phase in [Phase::Interface, Phase::FirstFrame] {
            assert_eq!(SafeStart { died: phase }.launch(open(true)), open(true));
        }
        // what `launch_plan` makes of a library named for this launch, and of --memory
        let settings = lightcraft_ui_egui::state::AppSettings { library_path: "/photos/library".into(), ..Default::default() };
        let plan = |memory, flag: Option<&str>, env: Option<&str>| {
            lightcraft_ui_egui::panels::library_problem::launch_plan(memory, flag.map(PathBuf::from), env.map(PathBuf::from), Some(&settings), None)
        };
        assert_eq!(library.launch(plan(false, None, None)), Launch::Ask, "the library last opened");
        for named in [plan(false, Some("/other"), None), plan(false, None, Some("/other")), plan(true, None, None)] {
            assert_eq!(library.launch(named.clone()), named, "named for this launch, or --memory");
        }
    }

    /// The notice names what the last launch was doing, what this one does differently, the way
    /// back and the log file.
    #[test]
    fn the_notice_says_why_and_the_way_back() {
        let log = PathBuf::from("/logs/lightcraft.log");
        let n = SafeStart { died: Phase::Library }.notice(true, Some(&log));
        for part in [
            "opening the library",
            "GPU rendering off",
            "choose it from the list",
            "Photo Grid",
            "next start is a normal one",
            "/logs/lightcraft.log",
        ] {
            assert!(n.contains(part), "{part}: {n}");
        }
        let n = SafeStart { died: Phase::FirstFrame }.notice(false, None);
        assert!(n.contains("drawing its first frame") && !n.contains("choose it") && !n.contains("log file"), "{n}");
    }
}
