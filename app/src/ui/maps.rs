//! The Maps space: the filters in the side bar and, in the place of the documents, the known maps, as pictures or in a
//! table, or one of them with its distances.
//!
//! [`MapsSpace`] keeps what is searched, sorted and open; [`layout`] places everything, [`hit`] finds what is under the
//! pointer and [`paint_side`] and [`paint_main`] draw it.

mod paint;
mod place;

use std::cmp::Ordering;

use maps::card::latest_season;
use maps::{Card, KnownMap, LadderFile, MapId, Routes, Spot, Stop, Table, Terrain};
use replay::ids::UnitType;
use replay::position::TILE_SIZE;

use crate::i18n::fill;
use crate::strings as s;
use crate::ui::map_view::{DistanceChoice, Input, Layer, Layers, MapState, Scene};

pub(crate) use paint::{Shown, paint_main, paint_side};
pub(crate) use place::{Hit, Move, ROW_H, Rects, Step, dragged, hit, layout, thumb};

/// Maps remembered as seen, and shown in the side bar.
const SEEN_KEPT: usize = 5;

/// What a map has to do with the ladder; the maps are listed in this order.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub(crate) enum Group {
    /// On the ladder now.
    Season,
    /// On the ladder in earlier seasons.
    Earlier,
    /// Never on the ladder.
    Never,
}

impl Group {
    const ALL: [Group; 3] = [Group::Season, Group::Earlier, Group::Never];

    fn title(self, count: usize) -> String {
        let t = s::tr();
        match self {
            Group::Season => fill(t.maps_group_season, &[&latest_season(), &count]),
            Group::Earlier => fill(t.maps_group_ladder, &[&count]),
            Group::Never => fill(t.maps_group_other, &[&count]),
        }
    }

    /// The words of its filter.
    fn label(self) -> String {
        let t = s::tr();
        match self {
            Group::Season => fill(t.maps_season, &[&latest_season()]),
            Group::Earlier => t.maps_earlier.to_owned(),
            Group::Never => t.maps_never.to_owned(),
        }
    }
}

/// Which of the maps with the same name this one is.
#[derive(Clone, Copy)]
struct Variant {
    number: usize,
    of: usize,
}

/// A known map, as the space shows it.
pub(crate) struct Entry {
    pub map: &'static KnownMap,
    pub card: &'static Card,
    /// The name players know it by.
    pub name: String,
    group: Group,
    variant: Option<Variant>,
    tileset: &'static str,
    /// Pixels a Zealot goes between the two mains nearest each other; `None` when no trip was measured.
    near: Option<u32>,
}

impl Entry {
    pub(crate) fn file(&self) -> Option<&'static LadderFile> {
        self.card.ladder.as_ref()
    }

    /// Tiles between the two mains nearest each other.
    fn near_tiles(&self, decimals: usize) -> Option<String> {
        self.near.map(|pixels| s::decimal(f64::from(pixels) / f64::from(TILE_SIZE), decimals))
    }

    fn size(&self) -> String {
        format!("{} × {}", self.map.width, self.map.height)
    }

    /// Its seasons on the ladder: one, or the first and the last.
    fn seasons(&self) -> Option<String> {
        let file = self.file()?;
        Some(if file.first_season == file.last_season {
            file.first_season.to_string()
        } else {
            fill(s::tr().maps_season_range, &[&file.first_season, &file.last_season])
        })
    }

    fn author(&self) -> &str {
        if self.card.author.is_empty() { s::tr().maps_author_unknown } else { &self.card.author }
    }

    /// Size and distance between mains, under its picture.
    fn summary(&self) -> String {
        let t = s::tr();
        let near = self.near_tiles(0).map_or_else(|| t.maps_unmeasured.to_owned(), |tiles| fill(t.maps_near, &[&tiles]));
        format!("{} · {near}", self.size())
    }

    /// What is told under its name when it is open.
    fn subtitle(&self) -> String {
        let t = s::tr();
        let players = fill(t.maps_player_count, &[&self.map.bases.len()]);
        let ladder = self.seasons().map_or_else(|| t.maps_never_on_ladder.to_owned(), |seasons| fill(t.maps_on_ladder, &[&seasons]));
        [self.author(), &players, &self.size(), self.tileset, &ladder].join(" · ")
    }
}

/// A name without the number of players some maps begin theirs with: `(4)Nostalgic` is Nostalgic.
fn tidy(name: &str) -> &str {
    match name.as_bytes() {
        [b'(', b'1'..=b'8', b')', ..] => name[3..].trim_start(),
        _ => name,
    }
}

/// Pixels a Zealot goes between the two mains nearest each other.
fn nearest_mains(map: &KnownMap) -> Option<u32> {
    let routes = Routes::of(map.id)?;
    let main = |base: &maps::Base| Stop { base: base.number, spot: Spot::Main };
    let trips = map.bases.iter().flat_map(|a| map.bases.iter().map(move |b| (a, b))).filter(|(a, b)| a.number != b.number);
    trips.filter_map(|(a, b)| routes.walk(main(a), main(b), UnitType::ZEALOT, false)).map(|walk| walk.length).min()
}

/// The known maps, by name.
fn entries() -> Vec<Entry> {
    let known = Table::builtin().maps();
    let name = |map: &KnownMap| if map.aka.is_empty() { tidy(&map.title).to_owned() } else { map.aka.clone() };
    let names: Vec<String> = known.iter().map(name).collect();
    let mut entries: Vec<Entry> = known
        .iter()
        .enumerate()
        .filter_map(|(i, map)| {
            let card = Card::of(map.id)?;
            let group = match &card.ladder {
                Some(file) if file.last_season == latest_season() => Group::Season,
                Some(_) => Group::Earlier,
                None => Group::Never,
            };
            let of = names.iter().filter(|n| **n == names[i]).count();
            let number = names[..=i].iter().filter(|n| **n == names[i]).count();
            let variant = (of > 1).then_some(Variant { number, of });
            let tileset = Terrain::of_known(map).tileset_name();
            Some(Entry { map, card, name: names[i].clone(), group, variant, tileset, near: nearest_mains(map) })
        })
        .collect();
    entries.sort_by_key(|e| (e.name.to_lowercase(), e.variant.map(|v| v.number)));
    entries
}

/// What is in the place of the documents.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub(crate) enum Main {
    #[default]
    Documents,
    /// The maps found, as pictures or in a table.
    List,
    /// One map.
    Sheet,
}

/// How the maps found are shown.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub(crate) enum View {
    #[default]
    Gallery,
    Table,
}

/// What the maps are sorted by.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub(crate) enum Order {
    #[default]
    Ladder,
    Name,
    Near,
    Author,
    Players,
    Size,
    Tileset,
    Seasons,
}

impl Order {
    /// Those the gallery offers.
    const OF_GALLERY: [Order; 3] = [Order::Ladder, Order::Name, Order::Near];

    /// Compares two maps; those that lack what is compared go last, whichever the direction.
    fn compare(self, a: &Entry, b: &Entry, reversed: bool) -> Ordering {
        let turned = |order: Ordering| if reversed { order.reverse() } else { order };
        let lacking = |a: bool, b: bool| a.cmp(&b);
        let name = |e: &Entry| e.name.to_lowercase();
        let first = match self {
            Order::Ladder => turned(a.group.cmp(&b.group)),
            Order::Name => turned(name(a).cmp(&name(b))),
            Order::Near => lacking(a.near.is_none(), b.near.is_none()).then_with(|| turned(a.near.cmp(&b.near))),
            Order::Author => {
                let author = |e: &Entry| e.card.author.to_lowercase();
                lacking(a.card.author.is_empty(), b.card.author.is_empty()).then_with(|| turned(author(a).cmp(&author(b))))
            }
            Order::Players => turned(a.map.bases.len().cmp(&b.map.bases.len())),
            Order::Size => {
                let area = |e: &Entry| u32::from(e.map.width) * u32::from(e.map.height);
                turned(area(a).cmp(&area(b)))
            }
            Order::Tileset => turned(a.tileset.cmp(b.tileset)),
            Order::Seasons => {
                // The latest first.
                let seasons = |e: &Entry| e.file().map(|f| (std::cmp::Reverse(f.last_season), f.first_season));
                lacking(a.file().is_none(), b.file().is_none()).then_with(|| turned(seasons(a).cmp(&seasons(b))))
            }
        };
        first.then_with(|| name(a).cmp(&name(b)))
    }
}

/// What a map has to have to be found; `None` takes any.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
struct Filters {
    players: Option<usize>,
    group: Option<Group>,
    tileset: Option<&'static str>,
}

impl Filters {
    fn take(&self, entry: &Entry) -> bool {
        self.players.is_none_or(|n| entry.map.bases.len() == n)
            && self.group.is_none_or(|g| entry.group == g)
            && self.tileset.is_none_or(|t| entry.tileset == t)
    }
}

/// The halves of the column beside an open map.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub(crate) enum Tab {
    #[default]
    Distances,
    Info,
}

/// The map that is open.
pub(crate) struct Sheet {
    entry: usize,
    pub scene: Scene,
    pub state: MapState,
    scroll: f32,
}

/// What the Maps space shows.
#[derive(Default)]
#[expect(clippy::struct_excessive_bools, reason = "each flag is an independent part of what is shown")]
pub(crate) struct MapsSpace {
    /// The known maps; read the first time the space is shown.
    entries: Vec<Entry>,
    pub search: String,
    filters: Filters,
    order: Order,
    is_reversed: bool,
    view: View,
    /// The maps found, in order, by their place in `entries`.
    found: Vec<usize>,
    /// The one the keyboard is on.
    marked: Option<usize>,
    pub main: Main,
    scroll: f32,
    pub side_scroll: f32,
    /// The maps opened last, the latest first.
    seen: Vec<usize>,
    /// The map open, or the last one that was.
    sheet: Option<Sheet>,
    /// What is told beside the map open, and whether it has its grid: the same for every map.
    pub tab: Tab,
    pub has_grid: bool,
    /// The last click changed the whole page: a second one is not for what is under the pointer now.
    pub has_turned: bool,
    /// A map is being downloaded.
    pub downloading: bool,
}

impl MapsSpace {
    /// Gets the space ready to be shown, where it was. `seen` are the maps opened last, by their [`MapId`].
    pub(crate) fn open(&mut self, seen: &[String]) {
        if self.entries.is_empty() {
            self.entries = entries();
            self.find();
            self.seen = seen.iter().filter_map(|id| self.entry_of(id.parse().ok()?)).take(SEEN_KEPT).collect();
        }
        if self.main == Main::Documents {
            self.main = if self.sheet.is_some() { Main::Sheet } else { Main::List };
        }
    }

    fn entry_of(&self, map: MapId) -> Option<usize> {
        self.entries.iter().position(|e| e.map.id == map)
    }

    /// The maps that go with the search and some filters, in no order.
    fn matching(&self, filters: Filters) -> impl Iterator<Item = usize> {
        let wanted = self.search.trim().to_lowercase();
        let is_wanted = move |e: &Entry| [&e.name, &e.map.title, &e.card.author].iter().any(|t| t.to_lowercase().contains(&wanted));
        self.entries.iter().enumerate().filter(move |(_, e)| filters.take(e) && is_wanted(e)).map(|(i, _)| i)
    }

    /// Works out the maps found.
    fn find(&mut self) {
        let mut found: Vec<usize> = self.matching(self.filters).collect();
        found.sort_by(|&a, &b| self.order.compare(&self.entries[a], &self.entries[b], self.is_reversed));
        self.found = found;
        self.scroll = 0.0;
        self.marked = None;
    }

    /// Shows the maps found, after a change of what is searched.
    pub(crate) fn search_changed(&mut self) {
        self.find();
        self.main = Main::List;
    }

    /// Changes one of the filters, by its button.
    pub(crate) fn choose_filter(&mut self, hit: Hit) {
        match hit {
            Hit::Players(players) => self.filters.players = players,
            Hit::Ladder(group) => self.filters.group = group,
            Hit::Tileset(tileset) => self.filters.tileset = tileset,
            _ => return,
        }
        self.search_changed();
    }

    /// Sorts the maps; in the table, a second time turns the order round.
    pub(crate) fn sort(&mut self, order: Order) {
        self.is_reversed = self.view == View::Table && self.order == order && !self.is_reversed;
        self.order = order;
        self.find();
    }

    pub(crate) fn show_as(&mut self, view: View) {
        if self.view == view {
            return;
        }
        self.view = view;
        if view == View::Gallery && !Order::OF_GALLERY.contains(&self.order) {
            self.order = Order::Ladder;
        }
        self.is_reversed = false;
        self.find();
    }

    /// Goes back to the maps found, where they were.
    pub(crate) fn show_list(&mut self) {
        self.has_turned = true;
        self.main = Main::List;
        // The map just seen is the one the keyboard is on.
        self.marked = self.sheet.take().map(|sheet| sheet.entry).filter(|entry| self.found.contains(entry));
    }

    pub(crate) fn entry(&self, index: usize) -> Option<&Entry> {
        self.entries.get(index)
    }

    /// Opens a map, already in a scene.
    pub(crate) fn show_sheet(&mut self, entry: usize, scene: Scene) {
        self.sheet = Some(Sheet { entry, scene, state: MapState::default(), scroll: 0.0 });
        self.main = Main::Sheet;
        self.has_turned = true;
        self.seen.retain(|&seen| seen != entry);
        self.seen.insert(0, entry);
        self.seen.truncate(SEEN_KEPT);
    }

    /// The maps opened last, as the settings remember them.
    pub(crate) fn seen_ids(&self) -> Vec<String> {
        self.seen.iter().map(|&entry| self.entries[entry].map.id.to_string()).collect()
    }

    pub(crate) fn seen_at(&self, row: usize) -> Option<usize> {
        self.seen.get(row).copied()
    }

    /// The map shown, if one is.
    pub(crate) fn sheet(&self) -> Option<&Sheet> {
        self.sheet.as_ref().filter(|_| self.main == Main::Sheet)
    }

    pub(crate) fn sheet_mut(&mut self) -> Option<&mut Sheet> {
        self.sheet.as_mut().filter(|_| self.main == Main::Sheet)
    }

    fn layers(&self) -> Layers {
        let shown = [(Layer::Distances, self.tab == Tab::Distances), (Layer::Grid, self.has_grid)];
        Layers::only(shown.into_iter().filter(|(_, is_on)| *is_on).map(|(layer, _)| layer))
    }

    /// The map shown, as the big map takes it.
    pub(crate) fn input(&self, distances: DistanceChoice) -> Option<Input<'_>> {
        let sheet = self.sheet()?;
        Some(Input { scene: &sheet.scene, state: &sheet.state, visible: [true; 8], layers: self.layers(), distances, chosen: None })
    }

    /// The map shown, as the space knows it.
    pub(crate) fn opened(&self) -> Option<&Entry> {
        self.entries.get(self.sheet()?.entry)
    }

    /// Where the map shown is among those found.
    fn position(&self) -> Option<usize> {
        let entry = self.sheet()?.entry;
        self.found.iter().position(|&found| found == entry)
    }

    /// The map `by` places after the one shown.
    pub(crate) fn beside(&self, by: isize) -> Option<usize> {
        self.found.get(self.position()?.checked_add_signed(by)?).copied()
    }

    /// The map the keyboard is on.
    pub(crate) fn marked(&self) -> Option<usize> {
        self.marked
    }

    pub(crate) fn mark(&mut self, entry: usize) {
        self.marked = Some(entry);
    }

    /// The scroll of what is shown.
    pub(crate) fn scroll(&self) -> f32 {
        self.sheet().map_or(self.scroll, |sheet| sheet.scroll)
    }

    pub(crate) fn set_scroll(&mut self, to: f32) {
        match self.sheet_mut() {
            Some(sheet) => sheet.scroll = to,
            None => self.scroll = to,
        }
    }
}

/// Whether a file is the map it should be.
pub(crate) fn is_map(bytes: &[u8], map: MapId) -> bool {
    maps::MapFile::read(bytes).is_ok_and(|file| file.terrain.id() == map)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn space() -> MapsSpace {
        let mut space = MapsSpace::default();
        space.open(&[]);
        space
    }

    fn names(space: &MapsSpace) -> Vec<&str> {
        space.found.iter().map(|&i| space.entries[i].name.as_str()).collect()
    }

    #[test]
    fn every_known_map_is_found_once_those_of_the_season_first() {
        let mut space = space();
        assert_eq!((space.main, space.entries[space.found[0]].group), (Main::List, Group::Season));
        assert!(space.found.is_sorted_by_key(|&i| space.entries[i].group));
        space.found.sort_unstable();
        assert!(space.found.iter().copied().eq(0..Table::builtin().maps().len()));
    }

    #[test]
    fn the_search_looks_at_names_and_authors() {
        let mut space = space();
        let found = |space: &mut MapsSpace, text: &str| {
            text.clone_into(&mut space.search);
            space.search_changed();
            names(space).into_iter().map(str::to_owned).collect::<Vec<_>>()
        };
        assert_eq!(found(&mut space, "knockout 1.4"), ["KnockOut 1.4"]);
        assert!(found(&mut space, "latias").contains(&"Eclipse 1.3".to_owned()));
        assert!(found(&mut space, "투혼").iter().all(|name| name.starts_with("Fighting Spirit")));
        assert_eq!(found(&mut space, "nothing like this"), [""; 0]);
    }

    #[test]
    fn the_filters_add_up() {
        let mut space = space();
        space.choose_filter(Hit::Players(Some(3)));
        assert!(!space.found.is_empty() && space.found.iter().all(|&i| space.entries[i].map.bases.len() == 3));
        space.choose_filter(Hit::Tileset(Some("Desert")));
        assert!(space.found.iter().all(|&i| space.entries[i].tileset == "Desert" && space.entries[i].map.bases.len() == 3));
        space.choose_filter(Hit::Players(None));
        space.choose_filter(Hit::Tileset(None));
        space.choose_filter(Hit::Ladder(Some(Group::Season)));
        assert_eq!(space.found.len(), 9);
    }

    #[test]
    fn a_second_click_on_a_title_turns_the_order_and_what_lacks_goes_last() {
        let mut space = space();
        space.show_as(View::Table);
        space.sort(Order::Near);
        let near = |space: &MapsSpace| space.found.iter().map(|&i| space.entries[i].near).collect::<Vec<_>>();
        let (up, measured) = (near(&space), near(&space).iter().flatten().count());
        assert!(measured > 100 && up[..measured].is_sorted() && up[measured..].iter().all(Option::is_none));
        space.sort(Order::Near);
        let down = near(&space);
        assert!(down[..measured].iter().rev().is_sorted() && down[measured..].iter().all(Option::is_none));
        // The gallery does not sort by the author.
        space.sort(Order::Author);
        space.show_as(View::Gallery);
        assert_eq!((space.order, space.is_reversed), (Order::Ladder, false));
    }

    #[test]
    fn the_nearest_mains_are_those_measured() {
        let space = space();
        let near = |name: &str| space.entries.iter().find(|e| e.name == name).and_then(|e| e.near_tiles(0));
        assert_eq!(near("KnockOut 1.4").as_deref(), Some("134"));
    }

    #[test]
    fn maps_with_the_same_name_are_told_apart() {
        let space = space();
        let mut labels: Vec<String> = space.entries.iter().map(|e| format!("{} {:?}", e.name, e.variant.map(|v| v.number))).collect();
        let all = labels.len();
        labels.sort();
        labels.dedup();
        assert_eq!(labels.len(), all);
    }

    #[test]
    fn the_number_of_players_is_not_part_of_a_name() {
        assert_eq!((tidy("(4)Nostalgic 0.99"), tidy("(4) Python"), tidy("(X)Y")), ("Nostalgic 0.99", "Python", "(X)Y"));
    }
}
