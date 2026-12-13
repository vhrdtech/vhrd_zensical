//! The diagram file, `NAME.diagram.toml`: how a book draws one board snapshot.
//!
//! The author writes it beside the snapshot. It names the board's elements in the book's words, gathers them in
//! groups and declares the views a page can show:
//!
//! ```toml
//! format = 1
//! board = "b153.board.toml"           # the snapshot, from this file's folder
//! sides = ["front", "back"]           # the sides drawn; default both
//! turn = 90                           # degrees the board is turned counter-clockwise, 0, 90, 180 or 270; default 0
//!
//! [elements]                          # a footprint by its reference, or a region by its label
//! J401 = { label = "USB-C receptacle", note = "to your computer" }
//! SW1 = { label = "Reset", shape = "button" }   # how a part is drawn; default: told from its footprint
//! D1 = { label = "Power", colour = "green" }     # its body filled: red, green, blue, amber, purple or teal
//! hub = { block = "USB Hub", label = "USB hub" }
//! power = { room = "Power" }
//!
//! [groups]                            # elements and footprint references
//! usb = ["J401", "J101", "hub"]
//!
//! [views.power]                       # a named view; every key optional
//! sides = ["front"]
//! show = ["power", "connectors"]      # only these; default: every element, the connectors when none
//! hide = ["J101"]
//! dim = ["usb"]
//! highlight = ["Q201"]
//! ```
//!
//! A name in a group, a view or a page's block is an element, a group, one of [`super::SETS`] (`connectors`,
//! `rooms`, `blocks`) or a footprint's reference. An element without `room` or `block` is the footprint its key
//! names; a region element, and a group, never take a footprint's reference as their name. Every name is
//! [`super::is_name`]: ASCII letters, digits and `_.-`.
//!
//! What a figure draws ([`Diagram::select`]): `show` of the page's block, else of its view, else the default;
//! `dim` and `highlight` of both add their items; `hide` of both removes its items, which wins over the others,
//! and `highlight` wins over `dim`. Unknown keys are refused; `tests/fixtures/board/ok.diagram.toml` is the
//! layout's snapshot.

use super::snapshot::Snapshot;
use super::{Deg, Layer, SETS, SNAPSHOT_SUFFIX, Side, is_line, is_name};
use crate::FILE_BYTES_MAX;
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

/// The version of the file's layout; a file of another is refused
pub const FORMAT: u32 = 1;

/// Elements, groups or views a diagram declares at most, each
pub const ENTRIES_MAX: usize = 1_000;

/// Names a group or a list holds at most
pub const LIST_MAX: usize = 1_000;

/// How a diagram draws its snapshot
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Diagram {
    /// The snapshot, from the diagram file's folder; ends with [`SNAPSHOT_SUFFIX`]
    pub board: String,
    /// The sides drawn when a view names none, in order
    pub sides: Vec<Side>,
    /// How far the figure turns the board
    pub turn: Turn,
    /// The named elements by name
    pub elements: BTreeMap<String, Element>,
    /// The groups by name: element names and footprint references
    pub groups: BTreeMap<String, Vec<String>>,
    /// The views by name
    pub views: BTreeMap<String, View>,
}

/// How far a figure turns the board, counter-clockwise as the reader sees it
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Turn {
    /// As the board file lies
    #[default]
    None,
    /// A quarter turn: the board's top edge goes to the left
    Quarter,
    /// A half turn
    Half,
    /// Three quarters: the board's top edge goes to the right
    ThreeQuarters,
}

impl Turn {
    /// The turn of an angle: 0, 90, 180 or 270 degrees
    pub fn of(angle: Deg) -> Option<Self> {
        [Self::None, Self::Quarter, Self::Half, Self::ThreeQuarters]
            .into_iter()
            .zip([0.0, 90.0, 180.0, 270.0])
            .find(|&(_, at)| angle.0 == at)
            .map(|(turn, _)| turn)
    }
}

/// An element of the board in the book's words
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Element {
    /// What the figure calls it; none: the renderer's default
    pub label: Option<String>,
    /// A short note shown with the label
    pub note: Option<String>,
    /// What on the board it is
    pub target: Target,
    /// How a footprint is drawn; none: the renderer tells it from the footprint
    pub shape: Option<Shape>,
    /// The colour a footprint's body is filled with, as an LED's light; none: not filled
    pub colour: Option<Colour>,
}

/// A colour of the figures' stylesheet a part is filled with
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Colour {
    /// Red
    Red,
    /// Green
    Green,
    /// Blue
    Blue,
    /// Amber, as a yellow or orange light
    Amber,
    /// Purple
    Purple,
    /// Teal
    Teal,
}

impl Colour {
    /// Its class in `vz-figures.css`, which fills a shape
    #[must_use]
    pub const fn class(self) -> &'static str {
        match self {
            Self::Red => "red",
            Self::Green => "green",
            Self::Blue => "blue",
            Self::Amber => "amber",
            Self::Purple => "purple",
            Self::Teal => "teal",
        }
    }
}

/// How a figure draws a part
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Shape {
    /// A rounded box of its body
    Box,
    /// A connector's shell: its body's outline, square-cornered
    Shell,
    /// A connector's pads, a dot each
    Pads,
    /// An LED: its body at its true size, filled in its colour
    Led,
    /// A circle the size of its body, as a push button
    Button,
}

/// What on the board an element is
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Target {
    /// The footprint whose reference is the element's name
    Footprint,
    /// Every region of a layer with this label
    Region(Layer, String),
}

/// A named view
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct View {
    /// The sides it draws; none: the diagram's
    pub sides: Option<Vec<Side>>,
    /// What it shows, hides, dims and highlights
    pub lists: Lists,
}

/// What a view or a page's block shows, hides, dims and highlights, by name
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Lists {
    /// Only these; none: the view's, or the default
    pub show: Option<Vec<String>>,
    /// Left out
    pub hide: Vec<String>,
    /// Drawn faint, without labels
    pub dim: Vec<String>,
    /// Drawn in the accent colour
    pub highlight: Vec<String>,
}

impl Lists {
    /// Every name, in order of `show`, `hide`, `dim`, `highlight`
    pub fn names(&self) -> impl Iterator<Item = &String> {
        self.show
            .iter()
            .flatten()
            .chain(&self.hide)
            .chain(&self.dim)
            .chain(&self.highlight)
    }
}

/// One thing a figure draws
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Item {
    /// A footprint, by reference
    Footprint(String),
    /// Every region of a layer with a label
    Region(Layer, String),
}

/// How a figure draws an item
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Look {
    /// As usual, with its label
    Plain,
    /// Faint, without its label
    Dim,
    /// In the accent colour, with its label
    Highlight,
}

/// What one figure draws: the board's outline on each side, and these items
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Selection {
    /// The sides, in order
    pub sides: Vec<Side>,
    /// The items and how each is drawn
    pub items: BTreeMap<Item, Look>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    format: u32,
    board: String,
    sides: Option<Vec<Side>>,
    #[serde(default)]
    turn: Deg,
    #[serde(default)]
    elements: BTreeMap<String, RawElement>,
    #[serde(default)]
    groups: BTreeMap<String, Vec<String>>,
    #[serde(default)]
    views: BTreeMap<String, RawView>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawElement {
    label: Option<String>,
    note: Option<String>,
    room: Option<String>,
    block: Option<String>,
    shape: Option<Shape>,
    colour: Option<Colour>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawView {
    sides: Option<Vec<Side>>,
    show: Option<Vec<String>>,
    #[serde(default)]
    hide: Vec<String>,
    #[serde(default)]
    dim: Vec<String>,
    #[serde(default)]
    highlight: Vec<String>,
}

/// Why a text is no diagram file
#[derive(Debug)]
pub enum DiagramError {
    /// The text is longer than [`FILE_BYTES_MAX`]
    TooLarge,
    /// TOML syntax, a missing or unknown key, a value of the wrong type
    Parse(toml::de::Error),
    /// A `format` other than [`FORMAT`]
    Format {
        /// The format as written
        found: u32,
    },
    /// A `board` that is no relative path to a `.board.toml` file
    Board {
        /// As written
        board: String,
    },
    /// More of a kind than its limit
    TooMany {
        /// What
        what: &'static str,
        /// The limit
        max: usize,
    },
    /// A name that is no [`is_name`]: of an element, group or view, or in a list
    Name {
        /// Where: `element`, `group usb`, `view power`
        at: String,
        /// The name as written
        name: String,
    },
    /// An element or group named like one of [`SETS`], or a group named like an element
    Taken {
        /// The name
        name: String,
    },
    /// An element with both `room` and `block`
    RoomAndBlock {
        /// The element
        element: String,
    },
    /// A label, note or region label that is blank or spans lines
    Text {
        /// The element
        element: String,
        /// The key
        key: &'static str,
    },
    /// A side list that is empty or names a side twice
    Sides {
        /// Where: `the diagram`, `view power`
        at: String,
    },
    /// A group without members
    EmptyGroup {
        /// The group
        group: String,
    },
    /// A `shape` or `colour` on a region element
    RegionPart {
        /// The element
        element: String,
        /// The key: `shape` or `colour`
        key: &'static str,
    },
    /// A `turn` other than 0, 90, 180 or 270
    Turn {
        /// As written
        found: Deg,
    },
}

impl fmt::Display for DiagramError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooLarge => write!(f, "a diagram file is {FILE_BYTES_MAX} bytes at most"),
            Self::Parse(e) => write!(f, "{e}"),
            Self::Format { found } => {
                write!(
                    f,
                    "format {found} is not the diagram file's format {FORMAT}"
                )
            }
            Self::Board { board } => write!(
                f,
                "board \"{board}\" is no relative path to a `{SNAPSHOT_SUFFIX}` snapshot, such as \"b153{SNAPSHOT_SUFFIX}\""
            ),
            Self::TooMany { what, max } => write!(f, "more than {max} {what}"),
            Self::Name { at, name } => write!(
                f,
                "{at}: \"{name}\" is no name: ASCII letters, digits and `_.-`, {} at most",
                super::NAME_CHARS_MAX
            ),
            Self::Taken { name } => write!(
                f,
                "\"{name}\" is taken: by an element, or as one of {}",
                SETS.join(", ")
            ),
            Self::RoomAndBlock { element } => write!(
                f,
                "element \"{element}\" names a room and a block; an element is one of them"
            ),
            Self::Text { element, key } => write!(
                f,
                "element \"{element}\": its {key} is blank or spans lines"
            ),
            Self::Sides { at } => {
                write!(f, "{at}: a side list names front, back or both, each once")
            }
            Self::EmptyGroup { group } => write!(f, "group \"{group}\" has no members"),
            Self::RegionPart { element, key } => write!(
                f,
                "element \"{element}\": a {key} draws a footprint, not a region"
            ),
            Self::Turn { found } => write!(
                f,
                "turn = {}: the board turns by 0, 90, 180 or 270 degrees",
                found.0
            ),
        }
    }
}

impl std::error::Error for DiagramError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Parse(e) => Some(e),
            _ => None,
        }
    }
}

/// A name of a diagram that its snapshot does not resolve
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ResolveError {
    /// A name that is no element, group, set or footprint reference; in a group, no element or reference
    Unknown {
        /// Where: `group usb`, `view power`, `the block`
        at: String,
        /// The name
        name: String,
    },
    /// A footprint element whose name is no footprint's reference
    NoFootprint {
        /// The element
        element: String,
    },
    /// A region element whose label no region of its layer has
    NoRegion {
        /// The element
        element: String,
        /// The layer
        layer: Layer,
        /// The label
        label: String,
    },
    /// A region element or a group named like a footprint
    Shadows {
        /// The name
        name: String,
    },
    /// A view the diagram does not declare
    NoView {
        /// The view
        view: String,
    },
}

impl fmt::Display for ResolveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unknown { at, name } => write!(
                f,
                "{at}: \"{name}\" names no element, group, set ({}) or footprint of the board",
                SETS.join(", ")
            ),
            Self::NoFootprint { element } => write!(
                f,
                "element \"{element}\": the board has no footprint of this reference; a region element names its `room` or `block`"
            ),
            Self::NoRegion {
                element,
                layer,
                label,
            } => write!(
                f,
                "element \"{element}\": no region of the board's {layer} is labelled \"{label}\""
            ),
            Self::Shadows { name } => write!(
                f,
                "\"{name}\" is a footprint's reference; a region element or group takes another name"
            ),
            Self::NoView { view } => write!(f, "the diagram declares no view \"{view}\""),
        }
    }
}

impl std::error::Error for ResolveError {}

impl Diagram {
    /// Parses a diagram file
    ///
    /// # Errors
    ///
    /// The text is too large, no diagram file or of another format, names a malformed snapshot path, holds a
    /// malformed name, side list or text, or more of a kind than its limit.
    pub fn parse(text: &str) -> Result<Self, DiagramError> {
        if text.len() > FILE_BYTES_MAX {
            return Err(DiagramError::TooLarge);
        }
        let file: File = toml::from_str(text).map_err(DiagramError::Parse)?;
        if file.format != FORMAT {
            return Err(DiagramError::Format { found: file.format });
        }
        board_ok(&file.board)?;
        for (what, len) in [
            ("elements", file.elements.len()),
            ("groups", file.groups.len()),
            ("views", file.views.len()),
        ] {
            if len > ENTRIES_MAX {
                return Err(DiagramError::TooMany {
                    what,
                    max: ENTRIES_MAX,
                });
            }
        }
        let sides = side_list(file.sides, "the diagram")?.unwrap_or(vec![Side::Front, Side::Back]);
        let turn = Turn::of(file.turn).ok_or(DiagramError::Turn { found: file.turn })?;
        let mut elements = BTreeMap::new();
        for (name, raw) in file.elements {
            let element = element(&name, raw)?;
            elements.insert(name, element);
        }
        for (group, members) in &file.groups {
            group_ok(&elements, group, members)?;
        }
        let mut views = BTreeMap::new();
        for (name, raw) in file.views {
            let view = view(&name, raw)?;
            views.insert(name, view);
        }
        Ok(Self {
            board: file.board,
            sides,
            turn,
            elements,
            groups: file.groups,
            views,
        })
    }

    /// Every name of the diagram its snapshot does not resolve, in file order of kind: elements, groups, views
    pub fn check(&self, snapshot: &Snapshot) -> Vec<ResolveError> {
        let mut problems = Vec::new();
        for (name, element) in &self.elements {
            match &element.target {
                Target::Footprint => {
                    if snapshot.footprint(name).is_none() {
                        problems.push(ResolveError::NoFootprint {
                            element: name.clone(),
                        });
                    }
                }
                Target::Region(layer, label) => {
                    if snapshot.footprint(name).is_some() {
                        problems.push(ResolveError::Shadows { name: name.clone() });
                    }
                    if !snapshot.labels(*layer).contains(label.as_str()) {
                        problems.push(ResolveError::NoRegion {
                            element: name.clone(),
                            layer: *layer,
                            label: label.clone(),
                        });
                    }
                }
            }
        }
        for (group, members) in &self.groups {
            if snapshot.footprint(group).is_some() {
                problems.push(ResolveError::Shadows {
                    name: group.clone(),
                });
            }
            for member in members {
                if self.member(snapshot, member).is_none() {
                    problems.push(ResolveError::Unknown {
                        at: format!("group {group}"),
                        name: member.clone(),
                    });
                }
            }
        }
        for (view, v) in &self.views {
            for name in v.lists.names() {
                if self.expand(snapshot, name).is_none() {
                    problems.push(ResolveError::Unknown {
                        at: format!("view {view}"),
                        name: name.clone(),
                    });
                }
            }
        }
        problems
    }

    /// What a figure of view `view` (none: the diagram's default) draws, with a page block's `lists` on top
    ///
    /// # Errors
    ///
    /// The view is not declared, or a name of the view or the lists does not resolve.
    pub fn select(
        &self,
        snapshot: &Snapshot,
        view: Option<&str>,
        lists: &Lists,
    ) -> Result<Selection, ResolveError> {
        let empty = View::default();
        let (at, v) = match view {
            Some(name) => (format!("view {name}"), self.view(name)?),
            None => (String::new(), &empty),
        };
        let both = |pick: fn(&Lists) -> &Vec<String>| -> Result<BTreeSet<Item>, ResolveError> {
            let mut out = self.items(snapshot, pick(&v.lists), &at)?;
            out.extend(self.items(snapshot, pick(lists), "the block")?);
            Ok(out)
        };
        let shown = self.shown(snapshot, &v.lists, &at, lists)?;
        let hidden = both(|l| &l.hide)?;
        let dimmed = both(|l| &l.dim)?;
        let highlighted = both(|l| &l.highlight)?;
        let mut out = BTreeMap::new();
        for item in shown.into_iter().chain(dimmed.iter().cloned()) {
            out.insert(item, Look::Plain);
        }
        for item in &dimmed {
            out.insert(item.clone(), Look::Dim);
        }
        for item in highlighted {
            out.insert(item, Look::Highlight);
        }
        for item in &hidden {
            out.remove(item);
        }
        Ok(Selection {
            sides: v.sides.clone().unwrap_or_else(|| self.sides.clone()),
            items: out,
        })
    }

    /// The items a figure starts from: the block's `show`, else the view's, else the default
    fn shown(
        &self,
        snapshot: &Snapshot,
        view: &Lists,
        at: &str,
        block: &Lists,
    ) -> Result<BTreeSet<Item>, ResolveError> {
        match (&block.show, &view.show) {
            (Some(show), _) => self.items(snapshot, show, "the block"),
            (None, Some(show)) => self.items(snapshot, show, at),
            (None, None) => Ok(self.default_items(snapshot)),
        }
    }

    /// The view named `name`
    fn view(&self, name: &str) -> Result<&View, ResolveError> {
        self.views.get(name).ok_or_else(|| ResolveError::NoView {
            view: name.to_owned(),
        })
    }

    /// The items `names` stand for; `at` names the list in an error
    fn items(
        &self,
        snapshot: &Snapshot,
        names: &[String],
        at: &str,
    ) -> Result<BTreeSet<Item>, ResolveError> {
        let mut out = BTreeSet::new();
        for name in names {
            out.extend(
                self.expand(snapshot, name)
                    .ok_or_else(|| ResolveError::Unknown {
                        at: at.to_owned(),
                        name: name.clone(),
                    })?,
            );
        }
        Ok(out)
    }

    /// The element that names an item, with its name
    pub fn element_of(&self, item: &Item) -> Option<(&str, &Element)> {
        match item {
            Item::Footprint(reference) => self
                .elements
                .get_key_value(reference)
                .filter(|(_, e)| e.target == Target::Footprint)
                .map(|(k, e)| (k.as_str(), e)),
            Item::Region(layer, label) => self
                .elements
                .iter()
                .find(
                    |(_, e)| matches!(&e.target, Target::Region(l, t) if l == layer && t == label),
                )
                .map(|(k, e)| (k.as_str(), e)),
        }
    }

    /// The default drawing: every block region, every connector, every element
    fn default_items(&self, snapshot: &Snapshot) -> BTreeSet<Item> {
        if self.elements.is_empty() {
            return Self::set(snapshot, "connectors");
        }
        let mut out = BTreeSet::new();
        for name in self.elements.keys() {
            out.extend(self.member(snapshot, name));
        }
        out
    }

    /// A name's items: an element, a group, a set or a footprint
    fn expand(&self, snapshot: &Snapshot, name: &str) -> Option<BTreeSet<Item>> {
        if let Some(members) = self.groups.get(name) {
            return members
                .iter()
                .map(|m| self.member(snapshot, m))
                .collect::<Option<BTreeSet<Item>>>();
        }
        if SETS.contains(&name) {
            return Some(Self::set(snapshot, name));
        }
        self.member(snapshot, name)
            .map(|item| BTreeSet::from([item]))
    }

    /// An element's or a footprint's item
    fn member(&self, snapshot: &Snapshot, name: &str) -> Option<Item> {
        match self.elements.get(name).map(|e| &e.target) {
            Some(Target::Region(layer, label)) => Some(Item::Region(*layer, label.clone())),
            Some(Target::Footprint) | None => snapshot
                .footprint(name)
                .map(|f| Item::Footprint(f.reference.clone())),
        }
    }

    /// The items of one of [`SETS`]
    fn set(snapshot: &Snapshot, name: &str) -> BTreeSet<Item> {
        match name {
            "connectors" => snapshot
                .footprints
                .iter()
                .filter(|f| f.connector)
                .map(|f| Item::Footprint(f.reference.clone()))
                .collect(),
            "rooms" | "blocks" => {
                let layer = if name == "rooms" {
                    Layer::Rooms
                } else {
                    Layer::Blocks
                };
                snapshot
                    .labels(layer)
                    .into_iter()
                    .map(|label| Item::Region(layer, label.to_owned()))
                    .collect()
            }
            _ => BTreeSet::new(),
        }
    }
}

fn name_ok(at: &str, name: &str) -> Result<(), DiagramError> {
    if is_name(name) {
        Ok(())
    } else {
        Err(DiagramError::Name {
            at: at.to_owned(),
            name: name.to_owned(),
        })
    }
}

fn list_ok(at: &str, names: &[String]) -> Result<(), DiagramError> {
    if names.len() > LIST_MAX {
        return Err(DiagramError::TooMany {
            what: "names in a list",
            max: LIST_MAX,
        });
    }
    names.iter().try_for_each(|n| name_ok(at, n))
}

fn side_list(sides: Option<Vec<Side>>, at: &str) -> Result<Option<Vec<Side>>, DiagramError> {
    match sides {
        Some(s) if s.is_empty() || (s.len() == 2 && s[0] == s[1]) || s.len() > 2 => {
            Err(DiagramError::Sides { at: at.to_owned() })
        }
        sides => Ok(sides),
    }
}

/// Checks the snapshot path of a diagram file
fn board_ok(board: &str) -> Result<(), DiagramError> {
    let ok = crate::sources::is_page(board)
        && board
            .strip_suffix(SNAPSHOT_SUFFIX)
            .is_some_and(|stem| !stem.is_empty() && !stem.ends_with('/'));
    if ok {
        Ok(())
    } else {
        Err(DiagramError::Board {
            board: board.to_owned(),
        })
    }
}

/// Checks group `group` with `members` against the diagram's elements
fn group_ok(
    elements: &BTreeMap<String, Element>,
    group: &str,
    members: &[String],
) -> Result<(), DiagramError> {
    name_ok("group", group)?;
    if elements.contains_key(group) || SETS.contains(&group) {
        return Err(DiagramError::Taken {
            name: group.to_owned(),
        });
    }
    if members.is_empty() {
        return Err(DiagramError::EmptyGroup {
            group: group.to_owned(),
        });
    }
    list_ok(&format!("group {group}"), members)
}

/// The view `name` of a diagram file
fn view(name: &str, raw: RawView) -> Result<View, DiagramError> {
    name_ok("view", name)?;
    let at = format!("view {name}");
    let view = View {
        sides: side_list(raw.sides, &at)?,
        lists: Lists {
            show: raw.show,
            hide: raw.hide,
            dim: raw.dim,
            highlight: raw.highlight,
        },
    };
    for list in [view.lists.show.as_deref().unwrap_or(&[]), &view.lists.hide]
        .into_iter()
        .chain([view.lists.dim.as_slice(), &view.lists.highlight])
    {
        list_ok(&at, list)?;
    }
    Ok(view)
}

fn element(name: &str, raw: RawElement) -> Result<Element, DiagramError> {
    name_ok("element", name)?;
    if SETS.contains(&name) {
        return Err(DiagramError::Taken {
            name: name.to_owned(),
        });
    }
    let text = |key, value: &Option<String>| match value {
        Some(v) if !is_line(v) => Err(DiagramError::Text {
            element: name.to_owned(),
            key,
        }),
        _ => Ok(()),
    };
    text("label", &raw.label)?;
    text("note", &raw.note)?;
    text("room", &raw.room)?;
    text("block", &raw.block)?;
    let target = match (raw.room, raw.block) {
        (Some(_), Some(_)) => {
            return Err(DiagramError::RoomAndBlock {
                element: name.to_owned(),
            });
        }
        (Some(room), None) => Target::Region(Layer::Rooms, room),
        (None, Some(block)) => Target::Region(Layer::Blocks, block),
        (None, None) => Target::Footprint,
    };
    if target != Target::Footprint {
        let key = if raw.shape.is_some() {
            Some("shape")
        } else {
            raw.colour.map(|_| "colour")
        };
        if let Some(key) = key {
            return Err(DiagramError::RegionPart {
                element: name.to_owned(),
                key,
            });
        }
    }
    Ok(Element {
        label: raw.label,
        note: raw.note,
        target,
        shape: raw.shape,
        colour: raw.colour,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const BOARD: &str = "format = 1\nboard = \"b.kicad_pcb\"\nsha256 = \"0000000000000000000000000000000000000000000000000000000000000000\"\n[outline]\nstart = [0.0, 0.0]\nedges = [{ to = [4.0, 0.0] }, { to = [4.0, 2.0] }, { to = [0.0, 0.0] }]\n\
        [[footprint]]\nref = \"J1\"\nside = \"front\"\nat = [1.0, 1.0]\nconnector = true\n\
        [[footprint]]\nref = \"J2\"\nside = \"back\"\nat = [1.0, 1.0]\nconnector = true\n\
        [[footprint]]\nref = \"U1\"\nside = \"front\"\nat = [2.0, 1.0]\n\
        [[footprint]]\nref = \"R1\"\nside = \"front\"\nat = [3.0, 1.0]\n\
        [[region]]\nlayer = \"blocks\"\nside = \"front\"\nlabel = \"USB Hub\"\npoints = [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0]]\n\
        [[region]]\nlayer = \"rooms\"\nside = \"front\"\nlabel = \"Power\"\npoints = [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0]]\n";

    const HEAD: &str = "format = 1\nboard = \"b.board.toml\"\n";

    fn snapshot() -> Snapshot {
        Snapshot::parse(BOARD).unwrap()
    }

    fn diagram(rest: &str) -> Diagram {
        Diagram::parse(&format!("{HEAD}{rest}")).unwrap()
    }

    fn fp(r: &str) -> Item {
        Item::Footprint(r.to_owned())
    }

    #[test]
    fn the_default_draws_the_elements_or_else_the_connectors() {
        let d = diagram("[elements]\nU1 = { label = \"MCU\" }\npower = { room = \"Power\" }\n");
        assert_eq!(d.check(&snapshot()), []);
        let s = d.select(&snapshot(), None, &Lists::default()).unwrap();
        assert_eq!(s.sides, [Side::Front, Side::Back]);
        let items: Vec<&Item> = s.items.keys().collect();
        assert_eq!(
            items,
            [&fp("U1"), &Item::Region(Layer::Rooms, "Power".to_owned())]
        );
        let bare = diagram("");
        let all = bare.select(&snapshot(), None, &Lists::default()).unwrap();
        let items: Vec<&Item> = all.items.keys().collect();
        assert_eq!(
            items,
            [&fp("J1"), &fp("J2")],
            "without elements: the connectors"
        );
        assert!(s.items.values().all(|l| *l == Look::Plain));
        let (name, e) = d.element_of(&fp("U1")).unwrap();
        assert_eq!((name, e.label.as_deref()), ("U1", Some("MCU")));
        assert_eq!(
            d.element_of(&Item::Region(Layer::Rooms, "Power".to_owned()))
                .unwrap()
                .0,
            "power"
        );
        assert!(d.element_of(&fp("J1")).is_none());
    }

    #[test]
    fn a_block_overrides_show_and_adds_to_the_view() {
        let d = diagram(
            "[groups]\nusb = [\"J1\", \"J2\"]\n[views.v]\nsides = [\"back\"]\nshow = [\"usb\", \"U1\"]\ndim = [\"J1\"]\n",
        );
        let snap = snapshot();
        let s = d.select(&snap, Some("v"), &Lists::default()).unwrap();
        assert_eq!(s.sides, [Side::Back]);
        assert_eq!(
            s.items,
            BTreeMap::from([
                (fp("J1"), Look::Dim),
                (fp("J2"), Look::Plain),
                (fp("U1"), Look::Plain)
            ])
        );
        let page = Lists {
            show: Some(vec!["U1".to_owned()]),
            hide: vec!["U1".to_owned()],
            dim: vec!["R1".to_owned()],
            highlight: vec!["J1".to_owned()],
        };
        let s = d.select(&snap, Some("v"), &page).unwrap();
        assert_eq!(
            s.items,
            BTreeMap::from([(fp("J1"), Look::Highlight), (fp("R1"), Look::Dim)])
        );
    }

    #[test]
    fn unresolved_names_are_reported() {
        let d = diagram(
            "[elements]\nJ9 = {}\nhub = { block = \"Hub\" }\nU1 = { room = \"Power\" }\n[groups]\nR1 = [\"J1\"]\nusb = [\"connectors\"]\n[views.v]\nhide = [\"nope\"]\n",
        );
        let got: Vec<String> = d
            .check(&snapshot())
            .iter()
            .map(ToString::to_string)
            .collect();
        assert_eq!(
            got,
            [
                "element \"J9\": the board has no footprint of this reference; a region element names its `room` or `block`",
                "\"U1\" is a footprint's reference; a region element or group takes another name",
                "element \"hub\": no region of the board's blocks is labelled \"Hub\"",
                "\"R1\" is a footprint's reference; a region element or group takes another name",
                "group usb: \"connectors\" names no element, group, set (connectors, rooms, blocks) or footprint of the board",
                "view v: \"nope\" names no element, group, set (connectors, rooms, blocks) or footprint of the board",
            ]
        );
        let lists = Lists {
            dim: vec!["Q1".to_owned()],
            ..Lists::default()
        };
        assert_eq!(
            d.select(&snapshot(), None, &lists).unwrap_err().to_string(),
            "the block: \"Q1\" names no element, group, set (connectors, rooms, blocks) or footprint of the board"
        );
        assert_eq!(
            d.select(&snapshot(), Some("w"), &Lists::default())
                .unwrap_err(),
            ResolveError::NoView {
                view: "w".to_owned()
            }
        );
    }

    #[test]
    fn malformed_diagrams_are_refused() {
        for (text, want) in [
            (
                "format = 2\nboard = \"b.board.toml\"\n".to_owned(),
                "format 2",
            ),
            (
                HEAD.replace("b.board.toml", "../b.board.toml"),
                "board \"../b.board.toml\"",
            ),
            (
                HEAD.replace("b.board.toml", "b.toml"),
                "is no relative path",
            ),
            (
                HEAD.replace("b.board.toml", ".board.toml"),
                "is no relative path",
            ),
            (format!("{HEAD}colour = 1\n"), "unknown field"),
            (format!("{HEAD}sides = []\n"), "the diagram: a side list"),
            (
                format!("{HEAD}sides = [\"front\", \"front\"]\n"),
                "the diagram: a side list",
            ),
            (
                format!("{HEAD}[elements]\n\"U 1\" = {{}}\n"),
                "element: \"U 1\" is no name",
            ),
            (
                format!("{HEAD}[elements]\nrooms = {{}}\n"),
                "\"rooms\" is taken",
            ),
            (
                format!("{HEAD}[elements]\np = {{ room = \"Power\", colour = \"red\" }}\n"),
                "a colour draws a footprint, not a region",
            ),
            (
                format!("{HEAD}[elements]\nD1 = {{ colour = \"pink\" }}\n"),
                "unknown variant",
            ),
            (
                format!("{HEAD}[elements]\nx = {{ room = \"A\", block = \"B\" }}\n"),
                "names a room and a block",
            ),
            (
                format!("{HEAD}[elements]\nx = {{ label = \" \" }}\n"),
                "its label is blank",
            ),
            (
                format!("{HEAD}[elements]\nx = {{ note = \"a\\nb\" }}\n"),
                "its note is blank or spans",
            ),
            (
                format!("{HEAD}[elements]\nx = {{}}\n[groups]\nx = [\"U1\"]\n"),
                "\"x\" is taken",
            ),
            (
                format!("{HEAD}[groups]\ng = []\n"),
                "group \"g\" has no members",
            ),
            (
                format!("{HEAD}[groups]\ng = [\"a b\"]\n"),
                "group g: \"a b\" is no name",
            ),
            (
                format!("{HEAD}[views.v]\ndim = [\"a,b\"]\n"),
                "view v: \"a,b\" is no name",
            ),
            (format!("{HEAD}[views.v]\nzoom = 2\n"), "unknown field"),
        ] {
            let e = Diagram::parse(&text).unwrap_err().to_string();
            assert!(e.contains(want), "{text}\n{e}");
        }
    }
}
