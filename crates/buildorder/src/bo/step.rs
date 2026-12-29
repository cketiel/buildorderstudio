//! A step of a build order: an order given at a moment, and what it waits for.

use replay::build_order::{Item, Source, Status};
use replay::data;
use replay::header::Race;
use replay::position::{Position, TilePosition};

use super::names::source_of;
use super::{Place, item_from_name, item_name};

/// One step: an order given at a moment.
#[derive(Clone, Debug, PartialEq)]
pub struct Step {
    /// Its moment.
    pub frame: u32,
    /// Supply used before the order, in half units.
    pub supply_x2: u16,
    /// Supply available before the order, in half units.
    pub cap_x2: u16,
    /// The supply was typed by the user: it is kept, and the steps after it
    /// count from it.
    pub manual_supply: bool,
    /// What is ordered.
    pub item: Item,
    /// Upgrade level (1–3); 0 for everything else.
    pub level: u8,
    /// The author's note.
    pub note: String,
    /// What happened to the order in the game (only steps saved from a
    /// replay are anything but `Ok`).
    pub status: Status,
    /// When a cancelled or lost order stopped being there.
    pub end_frame: Option<u32>,
    /// What the order waits for, when it is written that way ("when the
    /// Spawning Pool finishes"): its moment can be worked out from it.
    pub anchor: Option<Anchor>,
    /// Where the building goes, when it is said (`@at(natural)`).
    pub place: Option<Place>,
    /// Its exact tile on the map of the file, when it comes from a replay (`@tile(12,34)`).
    pub tile: Option<TilePosition>,
    /// Where the unit goes when it is made, in pixels of the map of the file (`@rally(1200,340)`).
    pub rally: Option<Position>,
}

impl Step {
    /// A new step, carried out, whose supply is worked out later.
    pub fn new(frame: u32, item: Item, level: u8) -> Step {
        Step {
            frame,
            supply_x2: 0,
            cap_x2: 0,
            manual_supply: false,
            item,
            level,
            note: String::new(),
            status: Status::Ok,
            end_frame: None,
            anchor: None,
            place: None,
            tile: None,
            rally: None,
        }
    }

    /// Whether the step puts a building somewhere: not the ones made from another (a Lair, a Sunken Colony)
    /// or added to it (a Machine Shop), which are where that one is.
    pub fn goes_somewhere(&self) -> bool {
        const NO_RACE: Race = Race::Other(u8::MAX);
        match self.item {
            Item::Building(id) => !data::ADDONS.contains(&id) && source_of(self.item, NO_RACE) == Source::Build,
            _ => false,
        }
    }

    /// The tile as written in a step line.
    pub(super) fn tile_text(tile: TilePosition) -> String {
        format!("@tile({},{})", tile.x, tile.y)
    }

    /// Reads what is between the brackets of [`Self::tile_text`].
    pub(super) fn parse_tile(text: &str) -> Option<TilePosition> {
        let (x, y) = text.split_once(',')?;
        Some(TilePosition::new(x.trim().parse().ok()?, y.trim().parse().ok()?))
    }

    /// The order went through in the game: it counts for supply and for the
    /// tech tree (a lost building counted until it was gone).
    pub fn carried_out(&self) -> bool {
        matches!(self.status, Status::Ok | Status::Lost)
    }
}

/// What a step waits for (see `docs/FILE-FORMATS.md`): written after the item
/// as `@done(Spawning Pool)`, `@pct(50 Lair)`, `@gas(100)` or `@min(300)`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Anchor {
    /// When an item ordered before finishes.
    Done(Item, u8),
    /// When an item ordered before is that far done (per cent).
    Percent(u8, Item, u8),
    /// When the player has that much gas.
    Gas(u16),
    /// When the player has that many minerals.
    Minerals(u16),
}

impl Anchor {
    /// The anchor as written in a step line.
    pub fn text(self) -> String {
        match self {
            Anchor::Done(item, level) => format!("@done({})", item_name(item, level)),
            Anchor::Percent(pct, item, level) => format!("@pct({pct} {})", item_name(item, level)),
            Anchor::Gas(n) => format!("@gas({n})"),
            Anchor::Minerals(n) => format!("@min({n})"),
        }
    }

    /// Reads what [`Self::text`] writes.
    pub fn parse(text: &str) -> Option<Anchor> {
        let text = text.trim();
        let (kind, rest) = text.strip_prefix('@')?.split_once('(')?;
        let arg = rest.strip_suffix(')')?.trim();
        match kind.trim() {
            "done" => item_from_name(arg).map(|(i, l)| Anchor::Done(i, l)),
            "pct" => {
                let (pct, name) = arg.split_once(' ')?;
                let (i, l) = item_from_name(name)?;
                Some(Anchor::Percent(pct.trim().parse().ok().filter(|p| *p <= 100)?, i, l))
            }
            "gas" => arg.parse().ok().map(Anchor::Gas),
            "min" => arg.parse().ok().map(Anchor::Minerals),
            _ => None,
        }
    }
}
