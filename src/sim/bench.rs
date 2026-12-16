//! Resource samples for the `bench` development scenario.
//!
//! A sample is one line on standard output with the process's own memory and
//! CPU counters as the kernel reports them, so two builds can be compared
//! along the same scripted timeline.

use std::cell::Cell;
use std::fs;
use std::rc::Rc;
use std::time::Instant;

use gtk::prelude::*;

thread_local! {
    /// The running stopwatch and the name of what it times.
    static STAMP: Cell<Option<(&'static str, Instant)>> = const { Cell::new(None) };
}

fn field_kb(text: &str, name: &str) -> u64 {
    text.lines()
        .find_map(|line| line.strip_prefix(name)?.strip_prefix(':'))
        .and_then(|rest| rest.split_whitespace().next())
        .and_then(|value| value.parse().ok())
        .unwrap_or(0)
}

/// CPU time used so far (user + system), in milliseconds.
fn cpu_ms() -> u64 {
    let stat = fs::read_to_string("/proc/self/stat").unwrap_or_default();
    // The command name may contain spaces; the numeric fields follow its ")".
    let fields: Vec<&str> = stat
        .rsplit_once(')')
        .map(|(_, rest)| rest.split_whitespace().collect())
        .unwrap_or_default();
    let ticks = |index: usize| -> u64 {
        fields
            .get(index)
            .and_then(|value| value.parse().ok())
            .unwrap_or(0)
    };
    // utime and stime are fields 14 and 15; the kernel counts 100 per second.
    (ticks(11) + ticks(12)) * 10
}

/// Prints one sample: `BENCH <name> rss=… pss=… private=… anon=… hwm=… threads=… cpu_ms=…`
/// (memory in kB).
pub fn sample(name: &str) {
    let rollup = fs::read_to_string("/proc/self/smaps_rollup").unwrap_or_default();
    let status = fs::read_to_string("/proc/self/status").unwrap_or_default();
    println!(
        "BENCH {name} rss={} pss={} private={} anon={} hwm={} threads={} cpu_ms={}",
        field_kb(&rollup, "Rss"),
        field_kb(&rollup, "Pss"),
        field_kb(&rollup, "Private_Clean") + field_kb(&rollup, "Private_Dirty"),
        field_kb(&rollup, "Anonymous"),
        field_kb(&status, "VmHWM"),
        field_kb(&status, "Threads"),
        cpu_ms(),
    );
}

/// Starts the stopwatch for the next window to appear.
pub fn stamp(name: &'static str) {
    STAMP.set(Some((name, Instant::now())));
}

/// Prints `BENCH-FRAME <name> window=<label> ms=…` whenever the window has put
/// its first frame on screen after a [`stamp`]: the time a user waits for it.
pub fn watch_first_frame(window: &gtk::Window, label: &'static str) {
    window.connect_map(move |window| {
        let Some(clock) = window.frame_clock() else {
            return;
        };
        let handler = Rc::new(Cell::new(None));
        let slot = handler.clone();
        let id = clock.connect_after_paint(move |clock| {
            let Some(id) = slot.take() else {
                return;
            };
            clock.disconnect(id);
            if let Some((name, start)) = STAMP.take() {
                println!(
                    "BENCH-FRAME {name} window={label} ms={:.1}",
                    start.elapsed().as_secs_f64() * 1_000.0
                );
            }
        });
        handler.set(Some(id));
    });
}
