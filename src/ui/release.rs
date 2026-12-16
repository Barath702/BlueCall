//! Gives back what hidden windows hold.
//!
//! Hiding a GTK window only unmaps it. Its surface, its renderer and the
//! renderer's caches (compiled shaders, glyph and texture atlases, frame
//! buffers) stay allocated, and they are by far the largest part of
//! BlueCall's memory once a window has been on screen. BlueCall's windows are
//! hidden most of the time, so once all of them have been hidden for a while
//! they are unrealised and the freed heap is handed back to the system. GTK
//! realises a window again when it is shown next, exactly as it does the
//! first time; the widgets and their state are untouched.

use std::cell::RefCell;
use std::time::Instant;

use gtk::glib;
use gtk::prelude::*;
use tracing::debug;

/// How long hidden windows keep their resources, in seconds. Within this
/// time a call back or a reopened dialer appears as instantly as ever.
const RELEASE_DELAY_SECS: u32 = 30;

thread_local! {
    /// The windows of the interface thread that are released while hidden.
    static WINDOWS: RefCell<Vec<gtk::Window>> = const { RefCell::new(Vec::new()) };
    /// The timer that will release them, while one is pending.
    static PENDING: RefCell<Option<glib::SourceId>> = const { RefCell::new(None) };
}

/// Registers a window whose display resources are released while it is hidden.
pub fn manage(window: &gtk::Window) {
    WINDOWS.with_borrow_mut(|windows| windows.push(window.clone()));
}

/// A managed window is about to be shown: nothing is released for now.
pub fn keep() {
    if let Some(source) = PENDING.take() {
        source.remove();
    }
}

/// A managed window was hidden: release the windows unless one of them is
/// needed again soon.
pub fn release_later() {
    keep();
    let source = glib::timeout_add_seconds_local_once(RELEASE_DELAY_SECS, || {
        PENDING.take();
        release_now();
    });
    PENDING.set(Some(source));
}

fn release_now() {
    let windows = WINDOWS.with_borrow(|windows| windows.clone());
    // The renderer's caches are shared by all windows and live as long as
    // one of them is realised.
    if windows.iter().any(|window| window.is_visible()) {
        return;
    }
    let start = Instant::now();
    let mut released = 0;
    for window in windows.iter().filter(|window| window.is_realized()) {
        gtk::prelude::WidgetExt::unrealize(window);
        released += 1;
    }
    if released == 0 {
        return;
    }
    trim_heap();
    debug!(
        windows = released,
        elapsed_ms = start.elapsed().as_millis() as u64,
        "released the hidden windows' display resources"
    );
}

/// The allocator keeps freed memory for reuse; without this the process
/// would stay as large as it was with its windows on screen.
#[cfg(target_env = "gnu")]
fn trim_heap() {
    use std::os::raw::c_int;

    extern "C" {
        /// glibc: returns unused heap pages to the kernel.
        fn malloc_trim(pad: usize) -> c_int;
    }
    // SAFETY: `malloc_trim` has no preconditions and is thread-safe.
    unsafe {
        malloc_trim(0);
    }
}

#[cfg(not(target_env = "gnu"))]
fn trim_heap() {}
