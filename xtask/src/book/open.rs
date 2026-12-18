//! The command that the playground of a chapter opens on the terminal, in place of the wait.

use super::{Runner, die};
use crate::process::CommandExt;

impl Runner {
    /// Open the command of [`Runner::open`] on the terminal of this process, and exit with its
    /// exit code. The stand-in stops when this process ends.
    pub(super) fn open_on_terminal(&self, command: &str) -> ! {
        println!(
            "\nThe tenant of the chapter \"{}\" is served on this machine, and `{command}` opens on \
             it. Quit with q.",
            self.chapter
        );
        let mut c = self.bash(command);
        // the UI reads the kind of the terminal, which the settings of a step do not hold
        if let Ok(term) = std::env::var("TERM") {
            c.env("TERM", term);
        }
        match c.spawn_locked().and_then(|mut ui| ui.wait()) {
            Ok(status) => std::process::exit(status.code().unwrap_or(1)),
            Err(e) => die(&format!("'{command}' does not run: {e}")),
        }
    }
}
