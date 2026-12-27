//! The queue between the native menu bar and the window (macOS), and the Quit chosen in it.
//!
//! The menu's callback only queues what was chosen; the window runs it on its next pass. A Quit
//! is also counted in the host's [`QuitIntent`], which must still see it when the window will
//! never read the queue again: it closed because its GPU device was lost, or its renderer
//! panicked (issue #6901). Plain Rust, built and tested on every platform; only `native_menu`
//! (macOS) uses it in the app.

use std::sync::mpsc::{self, Receiver, Sender};

use crate::quit_intent::QuitIntent;

/// The menu bar's Quit LightCraft item.
pub const QUIT: &str = "app.quit";

/// The menu's end: what the person chose, in order.
pub struct MenuSender {
    tx: Sender<String>,
    quit: QuitIntent,
}

impl MenuSender {
    /// Queue a chosen item. A Quit counts as asked for from here on, before the window reads it,
    /// and still counts when the window is gone and nothing will read it.
    pub fn send(&self, key: String) {
        if key == QUIT {
            self.quit.menu_chosen();
        }
        let _ = self.tx.send(key);
    }
}

/// The window's end.
pub struct MenuQueue {
    rx: Receiver<String>,
    quit: QuitIntent,
}

impl MenuQueue {
    /// The next chosen item, if any. A Quit read here is the window's to carry out from now on
    /// (the window's part of the [`QuitIntent`] counts it while it does).
    pub fn next(&self) -> Option<String> {
        let key = self.rx.try_recv().ok()?;
        if key == QUIT {
            self.quit.menu_read();
        }
        Some(key)
    }
}

/// A queue whose Quits `quit` counts.
pub fn channel(quit: QuitIntent) -> (MenuSender, MenuQueue) {
    let (tx, rx) = mpsc::channel();
    (MenuSender { tx, quit: quit.clone() }, MenuQueue { rx, quit })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// #6901: a Quit chosen in the menu is seen by the host until the window reads it, without
    /// reading (or running) anything else in the queue; read by the window, it is the window's.
    #[test]
    fn a_menu_quit_is_seen_until_the_window_reads_it() {
        let intent = QuitIntent::default();
        let (sender, queue) = channel(intent.clone());
        assert!(!intent.asked());
        sender.send("photo.rotateLeft".into());
        assert!(!intent.asked(), "only Quit is an intent to quit");
        sender.send(QUIT.into());
        sender.send("photo.rotateRight".into());
        assert!(intent.asked(), "chosen and not read: the host sees it");
        assert!(intent.asked(), "seeing it reads nothing from the queue");
        assert_eq!(queue.next().as_deref(), Some("photo.rotateLeft"));
        assert!(intent.asked());
        assert_eq!(queue.next().as_deref(), Some(QUIT));
        assert!(!intent.asked(), "read by the window: counted by what the window carries out, not here");
        assert_eq!(queue.next().as_deref(), Some("photo.rotateRight"));
        assert_eq!(queue.next(), None);
    }

    /// #6901: Quit chosen twice and read once still counts; one chosen after the window is gone
    /// (nothing reads the queue) counts too.
    #[test]
    fn every_quit_chosen_counts() {
        let intent = QuitIntent::default();
        let (sender, queue) = channel(intent.clone());
        sender.send(QUIT.into());
        sender.send(QUIT.into());
        assert_eq!(queue.next().as_deref(), Some(QUIT));
        assert!(intent.asked(), "the second is not read yet");
        assert_eq!(queue.next().as_deref(), Some(QUIT));
        assert!(!intent.asked());
        drop(queue);
        sender.send(QUIT.into());
        assert!(intent.asked(), "the window is gone");
    }
}
