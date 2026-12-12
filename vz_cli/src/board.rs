//! `vz board`: the board diagrams' files. `vz board pull` writes a board snapshot from a `KiCad` board, or with
//! `--check` says whether a snapshot still holds its board.

use crate::registry::Registered;
use crate::written::{Did, Written, report, write_checked};
use clap::{ArgMatches, Command, FromArgMatches};
use std::error::Error;
use std::path::PathBuf;
use vc_ui::{Exit, Paint};
use vz_board::Freshness;

#[derive(clap::Args)]
struct PullArgs {
    /// The `KiCad` board (`.kicad_pcb`); with --check, the board the snapshot names when left out
    #[arg(required_unless_present = "check", value_hint = clap::ValueHint::FilePath)]
    board: Option<PathBuf>,
    /// The snapshot to write (`docs/figures/NAME.board.toml`)
    #[arg(long, value_hint = clap::ValueHint::FilePath)]
    to: PathBuf,
    /// Write nothing; fail when the board changed since the snapshot was pulled; a board that is not there is
    /// reported, not failed
    #[arg(long)]
    check: bool,
}

pub(crate) fn command() -> Command {
    Command::new("board")
        .about("Pull and check the board snapshots of board diagrams")
        .display_order(80)
        .subcommand_required(true)
        .arg_required_else_help(true)
        .subcommand(
            <PullArgs as clap::Args>::augment_args(
                Command::new("pull")
                    .about("Write a board snapshot from a KiCad board, or check that it still holds it"),
            )
            .after_help(
                "Examples:\n  vz board pull ../hw/b153/b153.kicad_pcb --to docs/figures/b153.board.toml\n  vz board pull --check --to docs/figures/b153.board.toml",
            ),
        )
}

pub(crate) fn run(matches: &ArgMatches) -> Result<Exit, Box<dyn Error>> {
    match matches.subcommand() {
        Some(("pull", sub)) => pull(&PullArgs::from_arg_matches(sub)?),
        _ => Err("no board command given (`vz board --help` lists them)".into()),
    }
}

fn pull(args: &PullArgs) -> Result<Exit, Box<dyn Error>> {
    let paint = Paint::stdout();
    if args.check {
        let freshness = vz_board::check(&args.to, args.board.as_deref())?;
        let (did, what) = match &freshness {
            Freshness::Fresh { board } => (Did::Checked, format!("{} unchanged", board.display())),
            Freshness::Stale { board } => (
                Did::Stale,
                format!("{} changed: pull it again", board.display()),
            ),
            Freshness::Unreachable { board } => (
                Did::Checked,
                format!("{} is not here: not compared", board.display()),
            ),
        };
        report(
            paint,
            &Written {
                did,
                path: args.to.clone(),
                what,
            },
        );
        return Ok(if did == Did::Stale {
            Exit::FAILURE
        } else {
            Exit::SUCCESS
        });
    }
    let board = args
        .board
        .as_deref()
        .expect("clap requires the board without --check");
    let pulled = vz_board::pull(board, &args.to)?;
    let text = vz_board::to_toml(&pulled.snapshot, &args.to)?;
    let s = &pulled.snapshot;
    let what = format!(
        "{}, {}, {}, {} KB",
        count(s.footprints.len(), "footprint"),
        count(s.regions.len(), "region"),
        count(s.holes.len(), "hole"),
        text.len().div_ceil(1024)
    );
    let written = write_checked(&args.to, &text, what, false)?;
    notes(paint, &pulled.notes);
    report(paint, &written);
    Ok(Exit::SUCCESS)
}

/// `n` things of a kind, the noun plural unless one
fn count(n: usize, noun: &str) -> String {
    if n == 1 {
        format!("1 {noun}")
    } else {
        format!("{n} {noun}s")
    }
}

/// Prints what the snapshot left out, one line each
#[expect(
    clippy::print_stdout,
    reason = "a command's report is its own output, printed in this one place"
)]
fn notes(paint: Paint, notes: &[vz_board::Note]) {
    for n in notes {
        // spirit-level: allow(print-in-library) vz_cli carries the vz binary's whole logic (AGENTS.md section 5);
        // this is a command's own report, printed in this one place
        println!("{} {n}", paint.warn("note"));
    }
}

inventory::submit! { Registered { command, run } }
