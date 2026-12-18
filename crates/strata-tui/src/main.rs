//! The strata-tui command line: the UI on a terminal, or one screen with `--print`. `strata tui`
//! and `strata` on a terminal run this binary.

use std::io::{self, IsTerminal, Write};
use std::process::ExitCode;
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::Duration;

use clap::Parser;
use crossterm::event::{self, Event, KeyEventKind};
use ratatui::Terminal;
use ratatui::backend::CrosstermBackend;
use strata::BOOK_URL;
use strata::config::Config;
use strata::term::color::{ColorMode, Paint, Stream};
use strata::term::progress::error_line;
use strata_tui::TOOL_NAME;
use strata_tui::app::{App, Header, View};
use strata_tui::console::{Crossterm, with_console};
use strata_tui::print::{self, read_all};
use strata_tui::read::{Answer, Read, Reader, RolesAnswer, Settings};
use strata_tui::screen::Screen;
use strata_tui::write::{self, Written};

/// The glob of the records when `--records` names none: the folder of the records of the book.
const DEFAULT_RECORDS: &str = "releases/**/*.json";

/// How long the UI waits for a key before it draws the answers that came.
const KEY_WAIT: Duration = Duration::from_millis(100);

#[derive(Parser)]
#[command(
    name = TOOL_NAME,
    version,
    disable_help_flag = true,
    about = "Show the answers of strata on screens in a terminal: the records, and what Palette holds now",
    after_help = format!("The book: {BOOK_URL}commands/tui.html")
)]
struct Cli {
    /// The record files, as a pattern in quotes
    #[arg(long, value_name = "GLOB", default_value = DEFAULT_RECORDS)]
    records: String,
    /// The project of the reads, by uid; an empty value is tenant scope
    #[arg(long, value_name = "UID", conflicts_with = "project_name")]
    project: Option<String>,
    /// The project of the reads, by name
    #[arg(long, value_name = "NAME")]
    project_name: Option<String>,
    /// Write one screen to standard output with no UI, and exit. Name it as : does, such as :records,
    /// :profiles, :clusters, :registries, :packs, ':packs NAME', or ':compare A B'
    #[arg(long, value_name = "SCREEN")]
    print: Option<String>,
    /// With --print: write the document of each command that the screen and its rows hold
    #[arg(long, requires = "print")]
    json: bool,
    /// With --print: press each key of KEYS on the screen before the write, as a person types them,
    /// such as $'/aws-stack\ns\n'. A line break is Enter
    #[arg(long, value_name = "KEYS", requires = "print")]
    keys: Option<String>,
    /// Print help
    #[arg(short, long, action = clap::ArgAction::HelpShort)]
    help: Option<bool>,
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    let settings = Settings {
        records: cli.records.clone(),
        project: cli.project.clone(),
        project_name: cli.project_name.clone(),
    };
    let header = Header::of(&settings, Config::from_env().ok().as_ref());
    let result = match &cli.print {
        Some(screen) => print_screen(screen, cli.json, cli.keys.as_deref(), header, settings),
        None => interactive(header, settings),
    };
    result.unwrap_or_else(|message| {
        let paint = Paint::resolve(ColorMode::Auto, Stream::Stderr);
        eprintln!("{}", error_line(TOOL_NAME, &message, &paint));
        ExitCode::from(2)
    })
}

/// `--print SCREEN`: run the reads of the screen, press `keys`, and write the view. With `json`,
/// run the reads of each row too, and write each document. Exit 2 after the screen when a read or a
/// write failed. A read fails when it gave no document, or when the command of a document exits 2
/// on it. `--print` asks Palette a question only when the screen names it, such as
/// `':compare A B --repave'`, or when `keys` press its key. After `keys`, standard error gets the
/// status line too, such as the note of a write, or the command of a path that is open.
fn print_screen(
    screen: &str,
    json: bool,
    keys: Option<&str>,
    header: Header,
    settings: Settings,
) -> Result<ExitCode, String> {
    let view = View::named(screen)
        .ok_or_else(|| format!("no screen '{screen}': the screens are {}", Screen::listed()))?;
    let mut app = App::at(header, &settings, view);
    let mut reader = Reader::new(settings);
    read_all(&mut app, &mut reader);
    if let Some(keys) = keys {
        print::press(&mut app, &mut reader, keys);
    }
    let text = if json {
        app.ask_details();
        read_all(&mut app, &mut reader);
        let printed = print::printed(&app);
        let mut text = serde_json::to_string_pretty(&printed).map_err(|e| e.to_string())?;
        text.push('\n');
        text
    } else {
        print::text(&app)
    };
    io::stdout()
        .write_all(text.as_bytes())
        .map_err(|e| e.to_string())?;
    let failures = app.failures();
    // the status line, such as the note of a write, or the command of a path that the keys leave
    // open. A failure has its own line below.
    if keys.is_some()
        && let Some(status) = strata_tui::draw::status_text(&app)
        && !failures.contains(&status)
    {
        eprintln!("{status}");
    }
    for line in &failures {
        let paint = Paint::resolve(ColorMode::Auto, Stream::Stderr);
        eprintln!("{}", error_line(TOOL_NAME, line, &paint));
    }
    Ok(ExitCode::from(if failures.is_empty() { 0 } else { 2 }))
}

/// A job of the thread of the reads: a read of Palette, or a write of a key.
enum Job {
    /// A read that a key asked for.
    Read(Read),
    /// A file that a key writes. A record and a candidate read Palette first.
    Write(write::Write),
}

/// What a job of the thread of the reads gave.
enum Done {
    /// The answer of a read.
    Read(Read, Answer),
    /// The result of a write.
    Write(write::Write, Written),
}

/// The UI on the terminal, until a key quits it.
///
/// A read of Palette waits for the network, so the reads run on a thread of their own. The writes
/// of the keys run there too, because a record reads Palette. The UI draws and reads the keys
/// while a read waits, and the row shows that its read waits.
fn interactive(header: Header, settings: Settings) -> Result<ExitCode, String> {
    if !io::stdin().is_terminal() || !io::stdout().is_terminal() {
        return Err(
            "the UI needs a terminal on standard input and standard output: run it on a terminal, or give --print SCREEN"
                .to_string(),
        );
    }
    let mut app = App::new(header, &settings, Screen::Records);
    let (ask, asked) = mpsc::channel::<Job>();
    let (tell, told) = mpsc::channel::<Done>();
    let (tell_roles, roles) = mpsc::channel::<RolesAnswer>();
    std::thread::spawn(move || {
        let mut reader = Reader::new(settings);
        // the header waits for the roles one time, before the first read of a screen. The UI can
        // end before the answer, and then no one waits for it.
        let _ = tell_roles.send(reader.roles());
        for job in asked {
            let done = match job {
                Job::Read(read) => {
                    let answer = reader.read(&read);
                    Done::Read(read, answer)
                }
                Job::Write(write) => {
                    let written = reader.write(&write);
                    Done::Write(write, written)
                }
            };
            if tell.send(done).is_err() {
                return;
            }
        }
    });
    with_console(Crossterm, || run(&mut app, &ask, &told, &roles))
        .and_then(|ran| ran)
        .map_err(|e| format!("the terminal: {e}"))?;
    Ok(ExitCode::SUCCESS)
}

/// Draw `app`, give it each key, each answer, each result of a write, and the roles of the key.
/// Send each read and each write that it asks for to `ask`.
fn run(
    app: &mut App,
    ask: &Sender<Job>,
    told: &Receiver<Done>,
    roles: &Receiver<RolesAnswer>,
) -> io::Result<()> {
    let mut terminal = Terminal::new(CrosstermBackend::new(io::stdout()))?;
    // the colors of a diff follow the rule of the report of strata, such as NO_COLOR
    let colors = Paint::resolve(ColorMode::Auto, Stream::Stdout).is_on();
    while !app.quit() {
        let reads = app.take_wanted().into_iter().map(Job::Read);
        let writes = app.take_writes().into_iter().map(Job::Write);
        for job in reads.chain(writes) {
            // the thread of the reads ends only when this loop drops its sender
            let _ = ask.send(job);
        }
        terminal.draw(|frame| strata_tui::draw::frame(frame, app, colors))?;
        if event::poll(KEY_WAIT)?
            && let Event::Key(key) = event::read()?
            && key.kind == KeyEventKind::Press
        {
            app.key(key);
        }
        if let Ok(answer) = roles.try_recv() {
            app.answer_roles(answer);
        }
        while let Ok(done) = told.try_recv() {
            match done {
                Done::Read(read, answer) => app.answer(read, answer),
                Done::Write(write, written) => app.written(write, written),
            }
        }
    }
    Ok(())
}
