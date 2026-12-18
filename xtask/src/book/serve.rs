//! The serve of one chapter, for `just playground`: the settings to export and the wait, or the
//! command that the chapter opens on the terminal.

use super::{EXAMPLE_KEY, Mode, PROJECT_LISTING, Runner, TENANT, die};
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

    pub(super) fn serve_wait(&mut self) -> ! {
        if let Some(command) = self.open.take() {
            self.open_on_terminal(&command);
        }
        let project = self
            .env
            .iter()
            .find(|(k, _)| k == "PALETTE_PROJECT")
            .map(|(_, v)| v.clone())
            .unwrap_or_default();
        let listing = self.tenant.doc(TENANT, PROJECT_LISTING);
        let text = std::fs::read_to_string(&listing).unwrap_or_default();
        let doc: serde_json::Value = serde_json::from_str(&text).unwrap_or(serde_json::json!({}));
        let items = doc["items"].as_array().cloned().unwrap_or_default();
        let others: Vec<String> = items
            .iter()
            .map(|p| {
                format!(
                    "#   {}  {}",
                    p["metadata"]["name"].as_str().unwrap_or_default(),
                    p["metadata"]["uid"].as_str().unwrap_or_default()
                )
            })
            .collect();
        let scope = if project.is_empty() {
            // An empty value, not `unset`: strata reads ~/.palette.env when a variable is unset,
            // so `unset` leaves a real project in place. An empty one says tenant scope.
            "export PALETTE_PROJECT_UID=                  # this chapter is tenant scope\n\
             export PALETTE_PROJECT=                    # an empty value beats a ~/.palette.env"
                .to_string()
        } else {
            let uid = items
                .iter()
                .find(|p| p["metadata"]["name"] == serde_json::json!(project))
                .map(|p| {
                    p["metadata"]["uid"]
                        .as_str()
                        .unwrap_or_default()
                        .to_string()
                })
                .unwrap_or_default();
            format!(
                "export PALETTE_PROJECT={project}              # the book names the project\n\
                 export PALETTE_PROJECT_UID={uid}            # or its uid, which has priority"
            )
        };
        let chapter = match &self.mode {
            Mode::Serve { chapter, .. } => chapter.clone(),
            _ => self.chapter.clone(),
        };
        println!(
            "\nThe tenant of the chapter \"{chapter}\" is served on this machine. Export these, \
             and the commands of\nthe book run as the book prints them:\n\n\
             export PALETTE_API=http://127.0.0.1:{}\n\
             export PALETTE_API_KEY={EXAMPLE_KEY}\n\
             export STRATA_REPORT_URL={}   # the stand-in for the endpoint of the report\n{scope}\n\n\
             # every project of this tenant, for a page that reads more than one:\n{}\n\n\
             They beat a ~/.palette.env that names a real tenant. When a page describes a change \
             to this\ntenant -- an edit in place, a version bump, a second publish under one name \
             -- the playground\nserves the tenant as the steps before that change see it. For \
             example:\n\n  strata list\n  strata compare aws-stack@1.0.0 aws-stack@1.1.0\n  \
             strata snapshot aws-stack@1.1.0 -o dev.json && strata verify dev.json\n  \
             strata compare dev.json cluster:payments\n  strata consumers aws-stack@1.1.0\n\n\
             Nothing here reaches Palette, and nothing costs anything. Stop with Ctrl-C.",
            self.port,
            self.report_endpoint(),
            others.join("\n")
        );
        loop {
            std::thread::sleep(std::time::Duration::from_secs(1));
            if self.server.try_wait().ok().flatten().is_some() {
                std::process::exit(0);
            }
        }
    }
}
