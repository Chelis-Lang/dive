//! SIGINT, SIGTERM and SIGHUP to the cancel flag of an in-process symbolic
//! check, as `check.py`'s supervisor turns them into its `interrupted` row.
//!
//! While a [`Watch`] is alive, each of the three signals sets its flag and
//! the check stops with exit 4. Once it is dropped, the signals end the
//! process as they did before, so a Core run after `auto` falls back is
//! interrupted as any other command.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

/// The signals the supervisor watches.
#[cfg(unix)]
const WATCHED: [i32; 3] = [
    signal_hook::consts::SIGINT,
    signal_hook::consts::SIGTERM,
    signal_hook::consts::SIGHUP,
];

/// The cancel flag of one check and the switch that hands the signals back
/// to their default action.
pub(super) struct Watch {
    flag: Arc<AtomicBool>,
    done: Arc<AtomicBool>,
}

impl Watch {
    /// Routes the signals to a new flag. A signal whose handler cannot be
    /// registered keeps its default action.
    pub(super) fn install() -> Self {
        let flag = Arc::new(AtomicBool::new(false));
        let done = Arc::new(AtomicBool::new(false));
        #[cfg(unix)]
        for signal in WATCHED {
            // The default action runs first once the check is over; until
            // then the signal only sets the flag.
            if signal_hook::flag::register_conditional_default(signal, Arc::clone(&done)).is_ok() {
                let _ = signal_hook::flag::register(signal, Arc::clone(&flag));
            }
        }
        Self { flag, done }
    }

    /// The flag the signals set.
    pub(super) fn flag(&self) -> Arc<AtomicBool> {
        Arc::clone(&self.flag)
    }
}

impl Drop for Watch {
    fn drop(&mut self) {
        self.done.store(true, Ordering::SeqCst);
    }
}

#[cfg(all(test, unix))]
mod tests {
    use std::sync::atomic::Ordering;

    use super::Watch;

    #[test]
    fn a_signal_sets_the_flag() -> std::io::Result<()> {
        let watch = Watch::install();
        let flag = watch.flag();
        assert!(!flag.load(Ordering::SeqCst));
        signal_hook::low_level::raise(signal_hook::consts::SIGHUP)?;
        assert!(flag.load(Ordering::SeqCst));
        drop(watch);
        Ok(())
    }
}
