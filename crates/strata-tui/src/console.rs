//! The terminal of the UI. The UI takes it at the start, and gives it back at the end. It gives it
//! back also after a panic, before the message of the panic, so the message shows on the terminal.

use std::io;
use std::panic::{self, AssertUnwindSafe, PanicHookInfo};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use crossterm::cursor::{Hide, Show};
use crossterm::execute;
use crossterm::terminal::{
    EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode,
};

/// A terminal that the UI takes and gives back.
pub trait Console {
    /// Take the terminal for the UI.
    ///
    /// # Errors
    ///
    /// An error of the terminal.
    fn take(&mut self) -> io::Result<()>;

    /// Give the terminal back, as it was before [`Console::take`].
    ///
    /// # Errors
    ///
    /// An error of the terminal.
    fn give_back(&mut self) -> io::Result<()>;
}

/// The terminal of this process: raw mode, the alternate screen, and no cursor while the UI runs.
#[derive(Debug, Default)]
pub struct Crossterm;

impl Console for Crossterm {
    fn take(&mut self) -> io::Result<()> {
        enable_raw_mode()?;
        execute!(io::stdout(), EnterAlternateScreen, Hide)
    }

    fn give_back(&mut self) -> io::Result<()> {
        disable_raw_mode()?;
        execute!(io::stdout(), LeaveAlternateScreen, Show)
    }
}

/// A console, and whether the UI holds it now. A second give back does nothing.
struct Held<C> {
    console: C,
    taken: bool,
}

impl<C: Console> Held<C> {
    fn give_back(&mut self) -> io::Result<()> {
        if !self.taken {
            return Ok(());
        }
        self.taken = false;
        self.console.give_back()
    }
}

/// The hook of a panic, as the standard library keeps it.
type Hook = dyn Fn(&PanicHookInfo<'_>) + Sync + Send + 'static;

/// Run `body` with `console` taken, and give the console back when `body` returns.
///
/// A panic of `body` gives the console back too. The hook of the panic gives it back first, and
/// then prints the message with the hook that was there before. The previous hook is back when
/// this function returns.
///
/// # Errors
///
/// An error of the take, or of the give back after `body` returns.
///
/// # Panics
///
/// A panic of `body` goes on after the console is back.
pub fn with_console<C, T>(console: C, body: impl FnOnce() -> T) -> io::Result<T>
where
    C: Console + Send + 'static,
{
    let held = Arc::new(Mutex::new(Held {
        console,
        taken: false,
    }));
    {
        let mut held = lock(&held);
        held.taken = true;
        if let Err(e) = held.console.take() {
            // a take can fail half way, as with the raw mode on and no alternate screen. The error
            // of the take is the one to report, so the error of this give back goes.
            let _ = held.give_back();
            return Err(e);
        }
    }
    let previous: Arc<Hook> = Arc::from(panic::take_hook());
    let in_hook = Arc::clone(&held);
    let before = Arc::clone(&previous);
    panic::set_hook(Box::new(move |info| {
        // the lock is free unless the panic is in a give back; the hook then waits for no lock.
        // A hook has no place to report an error of the terminal, so the error goes.
        if let Ok(mut held) = in_hook.try_lock() {
            let _ = held.give_back();
        }
        before(info);
    }));
    let outcome = panic::catch_unwind(AssertUnwindSafe(body));
    panic::set_hook(Box::new(move |info| previous(info)));
    let back = lock(&held).give_back();
    match outcome {
        Ok(value) => back.map(|()| value),
        Err(payload) => panic::resume_unwind(payload),
    }
}

/// The lock of `held`. A panic while another thread held it changes no state that this reads.
fn lock<C>(held: &Mutex<Held<C>>) -> MutexGuard<'_, Held<C>> {
    held.lock().unwrap_or_else(PoisonError::into_inner)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A console that writes each call into a list.
    struct Calls(Arc<Mutex<Vec<&'static str>>>);

    impl Console for Calls {
        fn take(&mut self) -> io::Result<()> {
            self.0.lock().unwrap().push("take");
            Ok(())
        }

        fn give_back(&mut self) -> io::Result<()> {
            self.0.lock().unwrap().push("give back");
            Ok(())
        }
    }

    #[test]
    fn the_terminal_comes_back_after_the_ui_and_after_a_panic_of_the_ui() {
        let calls = Arc::new(Mutex::new(Vec::new()));
        let value = with_console(Calls(Arc::clone(&calls)), || 7).unwrap();
        assert_eq!(value, 7);
        assert_eq!(*calls.lock().unwrap(), ["take", "give back"]);

        // the hook before the UI notes the message of the panic in the same list
        let calls = Arc::new(Mutex::new(Vec::new()));
        let in_message = Arc::clone(&calls);
        let original = panic::take_hook();
        panic::set_hook(Box::new(move |_| {
            in_message.lock().unwrap().push("message")
        }));
        let seen = Arc::clone(&calls);
        let outcome = panic::catch_unwind(move || {
            with_console(Calls(seen), || -> u8 { panic!("the UI fails") })
        });
        drop(panic::take_hook());
        panic::set_hook(original);
        assert!(outcome.is_err(), "the panic goes on after the give back");
        // the terminal is back before the message, and the end of the run does not give it back again
        assert_eq!(*calls.lock().unwrap(), ["take", "give back", "message"]);
    }
}
