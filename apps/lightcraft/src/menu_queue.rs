//! The queue between the native menu bar and the window (macOS), and the Quit chosen in it.
//!
//! The menu's callback only queues what was chosen; the window runs it on its next pass. A Quit
//! is also an intent the host must still see when the window will never read the queue again: it
//! closed because its GPU device was lost, or its renderer panicked (issue #6901). Plain Rust,
//! built and tested on every platform; only `native_menu` (macOS) uses it in the app.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};

/// The menu bar's Quit LightCraft item.
pub const QUIT: &str = "app.quit";

/// Quits chosen in the menu bar that the window has not read yet. Clones share one count: the
/// host keeps one to decide what follows a lost window, the queue's ends keep the others.
#[derive(Clone, Default)]
pub struct QuitIntent(Arc<AtomicUsize>);

impl QuitIntent {
    /// A Quit was chosen and the window has not read it (it never will, if it closed on a lost
    /// device or its renderer panicked): the person asked to quit.
    pub fn pending(&self) -> bool {
        self.0.load(Ordering::SeqCst) > 0
    }
}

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
            self.quit.0.fetch_add(1, Ordering::SeqCst);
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
    /// The next chosen item, if any. A Quit read here is the window's to obey from now on.
    pub fn next(&self) -> Option<String> {
        let key = self.rx.try_recv().ok()?;
        if key == QUIT {
            let _ = self.quit.0.fetch_update(Ordering::SeqCst, Ordering::SeqCst, |n| n.checked_sub(1));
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
        assert!(!intent.pending());
        sender.send("photo.rotateLeft".into());
        assert!(!intent.pending(), "only Quit is an intent to quit");
        sender.send(QUIT.into());
        sender.send("photo.rotateRight".into());
        assert!(intent.pending(), "chosen and not read: the host sees it");
        assert!(intent.pending(), "seeing it reads nothing from the queue");
        assert_eq!(queue.next().as_deref(), Some("photo.rotateLeft"));
        assert!(intent.pending());
        assert_eq!(queue.next().as_deref(), Some(QUIT));
        assert!(!intent.pending(), "read by the window: it obeys it (or asks first) itself");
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
        assert!(intent.pending(), "the second is not read yet");
        assert_eq!(queue.next().as_deref(), Some(QUIT));
        assert!(!intent.pending());
        drop(queue);
        sender.send(QUIT.into());
        assert!(intent.pending(), "the window is gone");
    }
}
