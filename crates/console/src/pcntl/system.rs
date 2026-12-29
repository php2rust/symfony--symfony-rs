//! The signals that the operating system gives to this process, over
//! `signal-hook`. An action only sets a flag, which [`take()`] reads.
//!
//! PHP runs a handler between two statements of any script. Here a handler
//! runs only where the code asks for it, so the process listens to a signal
//! only from the first time the code asks: a command that never does still
//! ends at Ctrl+C.
//!
//! Upstream: none

use std::io;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use signal_hook::low_level::unregister;
use signal_hook::{SigId, flag};

use super::{
    SIGALRM, SIGFPE, SIGHUP, SIGILL, SIGINT, SIGPIPE, SIGQUIT, SIGSEGV, SIGTERM, SignalDisposition,
    TABLE_SIZE, UNCATCHABLE,
};
use crate::application::lock;

/// What the process does at one signal.
struct Action {
    id: SigId,
    disposition: Disposition,
    received: Arc<AtomicBool>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Disposition {
    Default,
    Ignore,
    Handler,
}

/// The signals that the process listens to, or did.
static ACTIONS: Mutex<[Option<Action>; TABLE_SIZE]> = Mutex::new([const { None }; TABLE_SIZE]);

/// Whether the number is the same signal on this system, and one that the
/// system lets a program handle. `signal-hook` refuses the signals of a
/// fault in the program.
fn is_supported(signal: i64) -> bool {
    if [SIGILL, SIGFPE, SIGSEGV].contains(&signal) || UNCATCHABLE.contains(&signal) {
        false
    } else if cfg!(target_os = "linux") {
        true
    } else if cfg!(windows) {
        [SIGINT, SIGTERM].contains(&signal)
    } else {
        [SIGHUP, SIGINT, SIGQUIT, SIGPIPE, SIGALRM, SIGTERM].contains(&signal)
    }
}

/// Makes the system follow the dispositions of the caller. With `start`,
/// also for the signals the process does not listen to yet.
pub(super) fn follow(signal: i64, wanted: &SignalDisposition, start: bool) -> io::Result<()> {
    let wanted = match wanted {
        SignalDisposition::Default => Disposition::Default,
        SignalDisposition::Ignore => Disposition::Ignore,
        SignalDisposition::Handler(_) => Disposition::Handler,
    };
    let (Ok(index), Ok(number)) = (usize::try_from(signal), i32::try_from(signal)) else {
        return Ok(());
    };
    let mut actions = lock(&ACTIONS);
    let Some(action) = actions.get_mut(index) else {
        return Ok(());
    };
    match action {
        Some(action) if action.disposition == wanted => return Ok(()),
        None if !start || wanted == Disposition::Default => return Ok(()),
        _ => {}
    }
    if !is_supported(signal) {
        return Ok(());
    }

    let received = Arc::new(AtomicBool::new(false));
    // The new action comes first: without one, a signal does nothing.
    let id = if wanted == Disposition::Default {
        flag::register_conditional_default(number, Arc::new(AtomicBool::new(true)))?
    } else {
        flag::register(number, Arc::clone(&received))?
    };
    let previous = action.replace(Action {
        id,
        disposition: wanted,
        received,
    });
    drop(actions);
    if let Some(previous) = previous {
        unregister(previous.id);
    }
    Ok(())
}

/// Whether the system gave the signal since the last call.
pub(super) fn take(signal: i64) -> bool {
    let actions = lock(&ACTIONS);
    let action = usize::try_from(signal).ok().and_then(|i| actions.get(i));
    action
        .and_then(Option::as_ref)
        .is_some_and(|action| action.received.swap(false, Ordering::SeqCst))
}
