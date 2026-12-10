//! `jumanji check`: list what in a set of notes would not show as written in
//! the reader, as `file:line: problem`.
//!
//! A third front end over `core`, beside `shell::gtk` and `publish`: the same
//! parse and the same renderers, no window. It imports no `gtk` / `glib` /
//! `gio` / `webkit6`, and `main` hands over to it before anything initialises
//! GTK, so it runs without a display. What counts as a problem is
//! `core::check`'s; this module reads files and prints.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use crate::core::check::{self, Files, Ids, Lookup};
use crate::core::config::{self, Config};
use crate::core::vault::{self, VaultIndex};

/// Check notes for what would not show as written: math that fails to
/// typeset, diagrams that fail to draw, dead links, links to missing anchors,
/// and `[[text]](url)`, which is a wikilink and not a link.
///
/// Prints one line per problem, `FILE:LINE: problem`, and exits with 1 if
/// there is any, 0 if there is none. Wikilinks resolve in the vault the
/// reader would use for each note (the nearest folder with `.obsidian`, else
/// with `.git`, else the note's own folder).
#[derive(Debug, clap::Args)]
#[command(after_help = "\
Examples:
  jumanji check notes.md          check one note
  jumanji check docs/             check every note under docs/

Exit status: 0 no problems, 1 problems found, 2 a path could not be read.")]
pub struct Args {
    /// Notes to check, or folders to check every note under (files ignored
    /// by git are skipped).
    #[arg(value_name = "PATH", required = true)]
    paths: Vec<PathBuf>,
}

/// Run `jumanji check`.
pub fn run(args: &Args) -> ExitCode {
    let config = load_config();
    let look = config.options.diagram_look;
    let renderers = &config.options.renderers;
    let rendered_externally = |lang: &str| renderers.contains_key(lang);

    let mut unreadable = false;
    let mut notes = Vec::new();
    for path in &args.paths {
        if path.is_dir() {
            notes.extend(
                vault::scan(path)
                    .into_iter()
                    .filter(|entry| vault::is_note(&entry.rel_path))
                    .map(|entry| path.join(entry.rel_path)),
            );
        } else if path.is_file() {
            notes.push(path.clone());
        } else {
            eprintln!("jumanji check: {}: no such file or folder", path.display());
            unreadable = true;
        }
    }

    let mut indexes: HashMap<PathBuf, VaultIndex> = HashMap::new();
    let mut files = Disk::default();
    let mut problems = 0;
    for note in &notes {
        let md = match fs::read(note) {
            Ok(bytes) => String::from_utf8_lossy(&bytes).into_owned(),
            Err(err) => {
                eprintln!("jumanji check: {}: {err}", note.display());
                unreadable = true;
                continue;
            }
        };
        let source = absolute(note);
        let root = vault::root_for(&source);
        let index = indexes
            .entry(root.clone())
            .or_insert_with(|| VaultIndex::build(root.clone(), vault::scan(&root)));
        for finding in check::check(&md, &source, index, look, &rendered_externally, &mut files) {
            println!("{}:{}: {}", note.display(), finding.line, finding.problem);
            problems += 1;
        }
    }

    let noun = |n: usize, one: &str, many: &str| format!("{n} {}", if n == 1 { one } else { many });
    eprintln!(
        "{} in {}",
        noun(problems, "problem", "problems"),
        noun(notes.len(), "note", "notes")
    );
    match (unreadable, problems) {
        (true, _) => ExitCode::from(2),
        (false, 0) => ExitCode::SUCCESS,
        (false, _) => ExitCode::FAILURE,
    }
}

/// The user's configuration, for the options that change what renders (the
/// diagram look, external fence renderers). A broken one is reported and the
/// defaults are used, as the reader does.
fn load_config() -> Config {
    match Config::load(config::xdg_config_dir().as_deref()) {
        Ok(loaded) => {
            if let Some(warning) = loaded.warning() {
                eprintln!("warning: {warning}");
            }
            loaded.config
        }
        Err(err) => {
            eprintln!("warning: {err}; checking with the default configuration");
            Config::default()
        }
    }
}

/// `path` made absolute and canonical, as the reader opens it.
fn absolute(path: &Path) -> PathBuf {
    path.canonicalize().unwrap_or_else(|_| path.to_path_buf())
}

/// The file system, with each linked note's ids read once.
#[derive(Default)]
struct Disk {
    notes: HashMap<PathBuf, Ids>,
}

impl Files for Disk {
    fn lookup(&mut self, path: &Path) -> Lookup<'_> {
        if !path.exists() {
            return Lookup::Missing;
        }
        if !vault::is_note(path) || path.is_dir() {
            return Lookup::File;
        }
        Lookup::Note(self.notes.entry(path.to_path_buf()).or_insert_with(|| {
            fs::read(path)
                .map(|bytes| check::ids(&String::from_utf8_lossy(&bytes)))
                .unwrap_or_default()
        }))
    }
}
