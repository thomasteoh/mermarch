//! Runs ELK, which gives up on a few graphs by panicking. It catches that
//! itself and it comes back as an error, except in a browser, where nothing can
//! be caught and the module ends. The page then starts another, and says which
//! runs failed. They fail again here before they start, so the drawing goes on
//! as it would anywhere else.

use serde_json::Value;

#[cfg(target_arch = "wasm32")]
mod runs {
    use std::cell::{Cell, RefCell};
    use std::collections::BTreeSet;

    thread_local! {
        static NEXT: Cell<u32> = const { Cell::new(0) };
        static NOW: Cell<Option<u32>> = const { Cell::new(None) };
        static FAILED: RefCell<BTreeSet<u32>> = const { RefCell::new(BTreeSet::new()) };
    }

    /// Starts counting again, for a new drawing.
    pub fn expect(failed: impl IntoIterator<Item = u32>) {
        NEXT.set(0);
        NOW.set(None);
        FAILED.set(failed.into_iter().collect());
    }

    /// The run that hasn't finished, if any.
    pub fn unfinished() -> Option<u32> {
        NOW.get()
    }

    /// Notes a run as started. False when it's known to fail.
    pub fn start() -> bool {
        let n = NEXT.replace(NEXT.get() + 1);
        let fine = !FAILED.with_borrow(|f| f.contains(&n));
        NOW.set(fine.then_some(n));
        fine
    }

    pub fn finish() {
        NOW.set(None);
    }
}

#[cfg(target_arch = "wasm32")]
pub use runs::{expect, unfinished};

pub fn run(graph: Value) -> Result<Value, String> {
    #[cfg(target_arch = "wasm32")]
    if !runs::start() {
        return Err("ELK stopped".into());
    }
    let done = elk_layout::layout_value(graph, "{}").map_err(|e| format!("{e:?}"));
    #[cfg(target_arch = "wasm32")]
    runs::finish();
    done
}
