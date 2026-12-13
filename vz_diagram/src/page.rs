//! A page's board blocks ([`vz_core::board::block`]) drawn: each block's diagram file and snapshot read through the
//! caller, its view selected and rendered, its figure written in place of the block.
//!
//! The build ([`Boards::expand`]) and `vz check` ([`Boards::draw`]) go through the same [`Boards`], so a page fails
//! both on the same problem in the same words. The figure is HTML with `markdown="1"` (the `md_in_html`
//! extension) for its caption; the SVG sits in it as raw HTML. A labelled block's figure has its label as `id` and
//! always a `figcaption`, where the numbers extension puts its number.

use crate::{Fault, Figure, RenderError, render};
use std::collections::BTreeMap;
use std::collections::btree_map::Entry;
use std::fmt;
use std::rc::Rc;
use vz_core::board::DIAGRAM_SUFFIX;
use vz_core::board::block::{self, BlockError, BoardBlock};
use vz_core::board::diagram::{Diagram, DiagramError, ResolveError};
use vz_core::board::snapshot::{Snapshot, SnapshotError};
use vz_core::svg_geometry::TextMetrics;

/// The text of a file by its path from the project root, as the caller reads it: `Ok(None)` when it is not there,
/// why when it does not read
pub type Read<'a> = dyn FnMut(&str) -> Result<Option<String>, String> + 'a;

/// Why a file of a board diagram is refused
#[derive(Debug)]
pub enum FileFault {
    /// No such file
    Missing,
    /// It is there but does not read
    Unreadable(String),
    /// It is no diagram file
    Diagram(DiagramError),
    /// It is no snapshot
    Snapshot(SnapshotError),
    /// The diagram file names things its snapshot does not have
    Names(Vec<ResolveError>),
}

impl fmt::Display for FileFault {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Missing => f.write_str("no such file"),
            Self::Unreadable(why) => write!(f, "unreadable: {why}"),
            Self::Diagram(e) => write!(f, "{e}"),
            Self::Snapshot(e) => write!(f, "{e}"),
            Self::Names(errors) => {
                let all: Vec<String> = errors.iter().map(ToString::to_string).collect();
                f.write_str(&all.join("; "))
            }
        }
    }
}

/// Why a block cannot be drawn
#[derive(Debug, Clone)]
pub enum BlockFault {
    /// It does not read
    Block(BlockError),
    /// Its diagram file or snapshot is missing or refused
    File {
        /// The file, from the project root
        path: String,
        /// Why; shared by every block that shows the diagram
        fault: Rc<FileFault>,
    },
    /// Its view, or a name in its lists, is none of the diagram
    Select(ResolveError),
    /// The view or the block names footprints on no side the view draws
    OffSide(Vec<String>),
    /// The view cannot be drawn
    Render(RenderError),
}

/// A block of a page that cannot be drawn
#[derive(Debug, Clone)]
pub struct Problem {
    /// The page, under the docs folder
    pub page: String,
    /// The block's opening line, or the line of it that does not read
    pub line: usize,
    /// Why
    pub fault: BlockFault,
}

impl fmt::Display for Problem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self { page, line, fault } = self;
        match fault {
            // a block error names its line itself
            BlockFault::Block(e) => write!(f, "{page}: {e}"),
            BlockFault::File { path, fault } => write!(f, "{page}: line {line}: `{path}`: {fault}"),
            BlockFault::Select(e) => write!(f, "{page}: line {line}: {e}"),
            BlockFault::OffSide(names) => write!(
                f,
                "{page}: line {line}: {} on a side of the board the view does not draw",
                names.join(", ")
            ),
            BlockFault::Render(e) => write!(f, "{page}: line {line}: {e}"),
        }
    }
}

impl std::error::Error for Problem {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match &self.fault {
            BlockFault::Block(e) => Some(e),
            BlockFault::Select(e) => Some(e),
            BlockFault::Render(e) => Some(e),
            BlockFault::File { .. } | BlockFault::OffSide(_) => None,
        }
    }
}

/// A block of a page and its figure, or why it cannot be drawn
pub type DrawnBlock = (BoardBlock, Result<Figure, Problem>);

/// A diagram file with the snapshot it draws, every name of the one found in the other
struct Board {
    diagram: Diagram,
    snapshot: Snapshot,
}

/// A refused file and why, for [`BlockFault::File`]
type Refused = (String, Rc<FileFault>);

/// The board diagrams of a book, each read once
pub struct Boards<'a> {
    /// The folder of the diagram files, from the project root, without a trailing `/`
    folder: &'a str,
    metrics: &'a dyn TextMetrics,
    read: &'a mut Read<'a>,
    /// The diagrams read so far, by name
    loaded: BTreeMap<String, Result<Rc<Board>, Refused>>,
    /// The files read so far, from the project root
    files: Vec<String>,
}

impl<'a> Boards<'a> {
    /// The diagrams under `folder` (a path from the project root), their text measured in `metrics`, their files
    /// read with `read`
    pub fn new(folder: &'a str, metrics: &'a dyn TextMetrics, read: &'a mut Read<'a>) -> Self {
        Self {
            folder: folder.trim_start_matches("./").trim_end_matches('/'),
            metrics,
            read,
            loaded: BTreeMap::new(),
            files: Vec::new(),
        }
    }

    /// The diagram files and snapshots the drawn blocks named, from the project root, in the order they were read
    pub fn files(&self) -> &[String] {
        &self.files
    }

    /// The blocks of page `page`, whose text is `text`, each drawn or why not
    ///
    /// # Errors
    ///
    /// A block of the page does not read, so none of them is known.
    pub fn draw(&mut self, page: &str, text: &str) -> Result<Vec<DrawnBlock>, Problem> {
        let blocks = block::find(text).map_err(|e| Problem {
            page: page.to_owned(),
            line: e.line(),
            fault: BlockFault::Block(e),
        })?;
        Ok(blocks
            .into_iter()
            .map(|block| {
                let figure = self.figure(&block).map_err(|fault| Problem {
                    page: page.to_owned(),
                    line: block.line,
                    fault,
                });
                (block, figure)
            })
            .collect())
    }

    /// The lines of page `page` with each board block written as its figure
    ///
    /// # Errors
    ///
    /// The first block that does not read or cannot be drawn.
    pub fn expand(&mut self, lines: Vec<String>, page: &str) -> Result<Vec<String>, Problem> {
        let drawn = self.draw(page, &lines.join("\n"))?;
        if drawn.is_empty() {
            return Ok(lines);
        }
        let mut out = Vec::with_capacity(lines.len());
        let mut next = 0;
        for (block, figure) in drawn {
            out.extend(lines[next..block.line - 1].iter().cloned());
            out.extend(written(&block, &figure?));
            next = block.end;
        }
        out.extend(lines[next..].iter().cloned());
        Ok(out)
    }

    /// The figure of one block
    fn figure(&mut self, block: &BoardBlock) -> Result<Figure, BlockFault> {
        let board = self
            .board(&block.diagram)
            .map_err(|(path, fault)| BlockFault::File { path, fault })?;
        let Board { diagram, snapshot } = board.as_ref();
        let view = block.view.as_deref();
        let selection = diagram
            .select(snapshot, view, &block.lists)
            .map_err(BlockFault::Select)?;
        let figure = render(snapshot, diagram, &selection, self.metrics, &name(block))
            .map_err(BlockFault::Render)?;
        // a set, a group or the default may reach over to the other side; a part named by itself is meant to show
        let mut off: Vec<String> = view
            .and_then(|v| diagram.views.get(v))
            .map(|v| &v.lists)
            .into_iter()
            .chain([&block.lists])
            .flat_map(vz_core::board::diagram::Lists::names)
            .filter(|name| figure.off_side.contains(*name))
            .cloned()
            .collect();
        off.sort();
        off.dedup();
        if off.is_empty() {
            Ok(figure)
        } else {
            Err(BlockFault::OffSide(off))
        }
    }

    /// The diagram named `name` with its snapshot, read the first time it is asked for
    fn board(&mut self, name: &str) -> Result<Rc<Board>, Refused> {
        match self.loaded.entry(name.to_owned()) {
            Entry::Occupied(found) => found.get().clone(),
            Entry::Vacant(slot) => {
                let path = join(self.folder, &format!("{name}{DIAGRAM_SUFFIX}"));
                slot.insert(load(path, self.read, &mut self.files).map(Rc::new))
                    .clone()
            }
        }
    }
}

/// What a block draws, as the figure's title and a finding name it: `board b153, view power`
pub fn name(block: &BoardBlock) -> String {
    match &block.view {
        Some(view) => format!("board {}, view {view}", block.diagram),
        None => format!("board {}", block.diagram),
    }
}

/// The faults of `figure` no layout rule of a book's figures looks for, each the rule and the texts involved; the
/// others are the rules' own findings on its SVG ([`vz_figures::check_book`])
pub fn own_faults(figure: &Figure) -> Vec<String> {
    figure
        .faults
        .iter()
        .filter(|fault| !vz_figures::Rule::ALL.iter().any(|r| r.name() == fault.rule))
        .map(|Fault { rule, what }| format!("{rule} {what}"))
        .collect()
}

/// The path of `file` in `folder`; an empty folder or `.` is the project root
fn join(folder: &str, file: &str) -> String {
    if folder.is_empty() || folder == "." {
        file.to_owned()
    } else {
        format!("{folder}/{file}")
    }
}

/// Reads the diagram file at `path` and the snapshot it names beside it
fn load(path: String, read: &mut Read<'_>, files: &mut Vec<String>) -> Result<Board, Refused> {
    let mut text = |path: &str| {
        files.push(path.to_owned());
        match read(path) {
            Ok(Some(text)) => Ok(text),
            Ok(None) => Err((path.to_owned(), Rc::new(FileFault::Missing))),
            Err(why) => Err((path.to_owned(), Rc::new(FileFault::Unreadable(why)))),
        }
    };
    let diagram = Diagram::parse(&text(&path)?)
        .map_err(|e| (path.clone(), Rc::new(FileFault::Diagram(e))))?;
    let folder = path.rsplit_once('/').map_or("", |(folder, _)| folder);
    let beside = join(folder, &diagram.board);
    let snapshot = Snapshot::parse(&text(&beside)?)
        .map_err(|e| (beside.clone(), Rc::new(FileFault::Snapshot(e))))?;
    let unknown = diagram.check(&snapshot);
    if unknown.is_empty() {
        Ok(Board { diagram, snapshot })
    } else {
        Err((path, Rc::new(FileFault::Names(unknown))))
    }
}

/// The lines of a drawn block's figure
fn written(block: &BoardBlock, figure: &Figure) -> Vec<String> {
    let id = block
        .label
        .as_ref()
        .map_or_else(String::new, |label| format!(" id=\"{label}\""));
    let mut out = vec![
        format!("<figure class=\"vz-figure\"{id} markdown=\"1\">"),
        "<div markdown=\"0\">".to_owned(),
    ];
    out.extend(figure.svg.lines().map(str::to_owned));
    out.push("</div>".to_owned());
    if !block.caption.is_empty() || block.label.is_some() {
        out.push(format!(
            "<figcaption markdown=\"span\">{}</figcaption>",
            block.caption
        ));
    }
    out.push("</figure>".to_owned());
    out
}
