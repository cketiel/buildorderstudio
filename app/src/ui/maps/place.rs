//! Where everything of the Maps space goes, and what is under the pointer.

use replay::position::Position;
use windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F;
use windows::Win32::Graphics::DirectWrite::IDWriteTextFormat;

use super::{Entry, Filters, Group, Main, MapsSpace, Order, Tab, View, tidy};
use crate::i18n::fill;
use crate::platform::gfx::{Gfx, rect};
use crate::strings as s;
use crate::ui::flow::{Down, Flow, contains};
use crate::ui::map_view::{self, DistanceChoice};
use crate::ui::shell::wrap;
use crate::ui::table::{Column, Side, TITLES_H, Table};

/// The side bar: room at its sides, the names of the filters, their buttons and the maps seen last.
const SIDE_MARGIN: f32 = 12.0;
const LABEL_H: f32 = 20.0;
const CHIP_H: f32 = 24.0;
const SEEN_H: f32 = 38.0;
/// Room around the main part, and the heights of its first line and of its buttons.
const MARGIN: f32 = 24.0;
const BAR_H: f32 = 32.0;
const BUTTON_H: f32 = 32.0;
const GAP: f32 = 14.0;
/// The narrowest picture of the gallery, and the height of the words under it.
const PICTURE_MIN: f32 = 188.0;
const WORDS_H: f32 = 71.0;
const HEADING_H: f32 = 24.0;
/// Height of a map in the table.
pub(crate) const ROW_H: f32 = 41.0;
/// The open map: its name and what is said under it, the column beside it and the least the map keeps beside that.
const HEAD_H: f32 = 48.0;
const COLUMN_W: f32 = 372.0;
const COLUMN_GAP: f32 = 16.0;
const MAP_MIN: f32 = 420.0;
/// With the column under it, the part of the height the map takes, and the most.
const MAP_SHARE: f32 = 0.7;
const MAP_MAX: f32 = 640.0;
const TABS_H: f32 = 38.0;
const COLUMN_PAD: f32 = 14.0;
pub(super) const LINE_H: f32 = 18.0;
const SCROLL_W: f32 = 8.0;
/// The part of the side bar's edge left to its splitter.
const EDGE: f32 = 3.0;

/// The map before or after the one open.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Step {
    Previous,
    Next,
}

impl Step {
    pub(crate) fn by(self) -> isize {
        if self == Step::Previous { -1 } else { 1 }
    }
}

/// What can be clicked in the space.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Hit {
    /// Only the maps for so many players, or all.
    Players(Option<usize>),
    Ladder(Option<Group>),
    Tileset(Option<&'static str>),
    /// A map opened lately.
    Seen(usize),
    Sort(Order),
    ShowAs(View),
    /// A map of the list, by its place among those known.
    Map(usize),
    Scrollbar,
    /// Goes back to the list.
    Back,
    Go(Step),
    /// Leaves the map in a tab.
    OpenTab,
    Download,
    CopyLink,
    Tab(Tab),
    /// The map open and its form of distances.
    OnMap(map_view::Hit),
    /// The rest of the space.
    Rest,
}

impl Hit {
    /// Whether the pointer is a hand over it.
    pub(crate) fn is_button(self) -> bool {
        match self {
            Hit::Scrollbar | Hit::Rest => false,
            Hit::OnMap(hit) => hit.is_button(),
            _ => true,
        }
    }
}

/// A button.
pub(super) struct Chip {
    pub hit: Hit,
    pub text: String,
    /// The maps a filter would leave.
    pub count: Option<String>,
    pub at: D2D_RECT_F,
    pub is_on: bool,
    /// It does nothing now, as the map before the first.
    pub is_off: bool,
}

/// Words with a place.
pub(super) struct Label {
    pub text: String,
    pub at: D2D_RECT_F,
}

/// What the side bar shows.
pub(super) struct SideRects {
    pub at: D2D_RECT_F,
    pub labels: Vec<Label>,
    pub chips: Vec<Chip>,
    pub seen: Vec<D2D_RECT_F>,
}

/// A map of the gallery: its picture and the words under it.
pub(super) struct Card {
    pub entry: usize,
    pub at: D2D_RECT_F,
    pub picture: D2D_RECT_F,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum MapColumn {
    Picture,
    By(Order),
}

/// The maps found, with the scroll applied.
pub(super) struct ListRects {
    pub title: D2D_RECT_F,
    pub count: Label,
    pub sort: Option<Label>,
    pub chips: Vec<Chip>,
    /// The choice between the gallery and the table.
    pub segment: Vec<Chip>,
    pub headings: Vec<Label>,
    pub cards: Vec<Card>,
    pub table: Option<Table<MapColumn>>,
    pub nothing: Option<D2D_RECT_F>,
}

/// A part of what is told of a map.
pub(super) enum Block {
    /// The name of the parts under it.
    Heading(&'static str),
    /// Words in a frame.
    Framed(Vec<String>),
    /// An address, in a frame.
    Address(Vec<String>),
    Words(Vec<String>),
    Fact {
        label: &'static str,
        lines: Vec<String>,
    },
    /// A start location or its natural; the hour goes with the first.
    Place {
        clock: u8,
        name: &'static str,
        at: Position,
    },
}

/// What is told of a map in its place.
pub(super) struct Info {
    pub blocks: Vec<(Block, D2D_RECT_F)>,
    pub copy: Option<Chip>,
    /// Width of the names of the facts.
    pub label_w: f32,
}

/// The map open, with the scroll applied.
pub(super) struct SheetRects {
    pub name: D2D_RECT_F,
    pub subtitle: D2D_RECT_F,
    pub chips: Vec<Chip>,
    /// Which of the maps found it is.
    pub position: Option<Label>,
    /// Everything under them.
    pub under: D2D_RECT_F,
    pub map: map_view::Rects,
    pub column: D2D_RECT_F,
    pub tabs: Vec<Chip>,
    pub info: Option<Info>,
}

pub(super) enum MainRects {
    List(Box<ListRects>),
    Sheet(Box<SheetRects>),
}

/// Where everything of the space goes.
#[derive(Default)]
pub(crate) struct Rects {
    pub(super) side: Option<SideRects>,
    /// The place of the documents.
    pub(super) area: D2D_RECT_F,
    pub(super) main: Option<MainRects>,
    /// The part that scrolls, and how tall its contents are, seen or not.
    pub(super) window: D2D_RECT_F,
    height: f32,
}

impl Rects {
    /// The part of the window the main part scrolls in.
    pub(crate) fn window(&self) -> D2D_RECT_F {
        self.window
    }

    fn sheet(&self) -> Option<&SheetRects> {
        match &self.main {
            Some(MainRects::Sheet(sheet)) => Some(sheet),
            _ => None,
        }
    }

    /// The place of the open map.
    pub(crate) fn canvas(&self) -> Option<D2D_RECT_F> {
        self.sheet().map(|sheet| sheet.map.canvas)
    }

    /// Whether a point is on the open map.
    pub(crate) fn is_on_canvas(&self, x: f32, y: f32) -> bool {
        self.sheet().is_some_and(|sheet| contains(&sheet.map.canvas, x, y) && contains(&sheet.under, x, y))
    }

    pub(crate) fn is_on_main(&self, x: f32, y: f32) -> bool {
        self.main.is_some() && contains(&self.area, x, y)
    }

    pub(crate) fn is_on_side(&self, x: f32, y: f32) -> bool {
        self.side.as_ref().is_some_and(|side| contains(&side.at, x, y))
    }

    /// The maps of the list in their places, seen or not.
    fn places(&self) -> Vec<(usize, D2D_RECT_F)> {
        let Some(MainRects::List(list)) = &self.main else { return Vec::new() };
        let rows = list.table.iter().flat_map(|table| &table.rows).copied().enumerate();
        // The rows of the table go by their place in the list.
        list.cards.iter().map(|card| (card.entry, card.at)).chain(rows).collect()
    }

    /// The rows of maps over or under a map, and which of each is right over or under it.
    fn next_row(&self, from: D2D_RECT_F, down: bool) -> Option<usize> {
        let ahead = |at: &D2D_RECT_F| if down { at.top - from.top } else { from.top - at.top };
        let places = self.places();
        let nearest = places.iter().map(|(_, at)| ahead(at)).filter(|&d| d > 1.0).min_by(f32::total_cmp)?;
        let row = places.iter().filter(|(_, at)| (ahead(at) - nearest).abs() < 1.0);
        row.min_by(|a, b| (a.1.left - from.left).abs().total_cmp(&(b.1.left - from.left).abs())).map(|&(i, _)| i)
    }
}

fn width_of(g: &Gfx, text: &str, font: &IDWriteTextFormat) -> f32 {
    g.measure(text, font).ceil()
}

/// Places the filters in the side bar and, in `area`, what is shown in the place of the documents.
pub(crate) fn layout(
    g: &Gfx,
    space: &mut MapsSpace,
    side: Option<D2D_RECT_F>,
    area: Option<D2D_RECT_F>,
    distances: DistanceChoice,
) -> Rects {
    let mut rects = Rects { side: side.map(|at| side_rects(g, space, at)), ..Rects::default() };
    let Some(area) = area else { return rects };
    rects.area = area;
    let put = |space: &MapsSpace| match space.main {
        Main::Documents => None,
        Main::List => Some(list_rects(g, space, area)),
        Main::Sheet => sheet_rects(g, space, area, distances),
    };
    let Some(mut placed) = put(space) else { return rects };
    let scroll = space.scroll().clamp(0.0, (placed.height - (placed.window.bottom - placed.window.top)).max(0.0));
    if scroll.to_bits() != space.scroll().to_bits() {
        space.set_scroll(scroll);
        placed = put(space).unwrap_or(placed);
    }
    rects.main = Some(placed.main);
    rects.window = placed.window;
    rects.height = placed.height;
    rects
}

/// The main part in its place.
struct Placed {
    main: MainRects,
    window: D2D_RECT_F,
    height: f32,
}

// --- The side bar ---------------------------------------------------------------------

/// A filter to place.
struct Offer {
    hit: Hit,
    text: String,
    count: usize,
    is_on: bool,
}

fn side_rects(g: &Gfx, space: &mut MapsSpace, at: D2D_RECT_F) -> SideRects {
    let mut side = place_side(g, space, at);
    let bottom = side.seen.last().or(side.chips.last().map(|c| &c.at)).map_or(at.top, |b| b.bottom);
    let over = (bottom + space.side_scroll + 8.0 - at.bottom).max(0.0);
    if space.side_scroll < 0.0 || space.side_scroll > over {
        space.side_scroll = space.side_scroll.clamp(0.0, over);
        side = place_side(g, space, at);
    }
    side
}

fn place_side(g: &Gfx, space: &MapsSpace, at: D2D_RECT_F) -> SideRects {
    let t = s::tr();
    let mut side = SideRects { at, labels: Vec::new(), chips: Vec::new(), seen: Vec::new() };
    let mut down = Down { left: at.left + SIDE_MARGIN, right: at.right - SIDE_MARGIN, y: at.top - space.side_scroll };
    // Each filter counts the maps that go with the others.
    let count = |filters: Filters| space.matching(filters).count();
    let chosen = space.filters;
    let mut group = |side: &mut SideRects, text: &str, offers: Vec<Offer>| {
        down.take(8.0);
        side.labels.push(Label { text: text.to_uppercase(), at: down.take(LABEL_H) });
        down.take(4.0);
        let mut flow = Flow::new((down.left, down.right), down.y, CHIP_H, 5.0);
        for Offer { hit, text, count, is_on } in offers {
            let count = count.to_string();
            let width = width_of(g, &text, &g.fonts.small) + width_of(g, &count, &g.fonts.small) + 25.0;
            side.chips.push(Chip { hit, text, count: Some(count), at: flow.next(width), is_on, is_off: false });
        }
        down.y = flow.bottom() + 8.0;
    };

    let players = [None, Some(2), Some(3), Some(4)].map(|players| Offer {
        hit: Hit::Players(players),
        text: players.map_or_else(|| t.maps_all.to_owned(), |n| n.to_string()),
        count: count(Filters { players, ..chosen }),
        is_on: chosen.players == players,
    });
    group(&mut side, t.maps_players, players.into());
    let ladder = std::iter::once(None).chain(Group::ALL.map(Some)).map(|group| Offer {
        hit: Hit::Ladder(group),
        text: group.map_or_else(|| t.maps_all.to_owned(), Group::label),
        count: count(Filters { group, ..chosen }),
        is_on: chosen.group == group,
    });
    group(&mut side, t.maps_ladder, ladder.collect());
    let mut tilesets: Vec<&'static str> = space.entries.iter().map(|e| e.tileset).collect();
    tilesets.sort_unstable();
    tilesets.dedup();
    let tilesets = std::iter::once(None).chain(tilesets.into_iter().map(Some)).map(|tileset| Offer {
        hit: Hit::Tileset(tileset),
        text: tileset.unwrap_or(t.maps_all).to_owned(),
        count: count(Filters { tileset, ..chosen }),
        is_on: chosen.tileset == tileset,
    });
    group(&mut side, t.maps_tileset, tilesets.collect());

    if !space.seen.is_empty() {
        down.take(8.0);
        side.labels.push(Label { text: t.maps_seen.to_uppercase(), at: down.take(LABEL_H) });
        down.take(2.0);
        side.seen = space.seen.iter().map(|_| down.take(SEEN_H)).collect();
    }
    side
}

// --- The maps found -------------------------------------------------------------------

fn order_label(order: Order) -> &'static str {
    let t = s::tr();
    match order {
        Order::Name => t.maps_by_name,
        Order::Near => t.maps_by_near,
        _ => t.maps_by_ladder,
    }
}

fn plain(hit: Hit, text: String, at: D2D_RECT_F, is_on: bool) -> Chip {
    Chip { hit, text, count: None, at, is_on, is_off: false }
}

fn list_rects(g: &Gfx, space: &MapsSpace, area: D2D_RECT_F) -> Placed {
    let (t, f) = (s::tr(), &g.fonts);
    let (left, right) = (area.left + MARGIN, area.right - MARGIN);
    let bar = rect(left, area.top + GAP, right, area.top + GAP + BAR_H);
    let title = rect(left, bar.top, left + width_of(g, t.panel_maps, &f.title) + 12.0, bar.bottom);
    let count = fill(t.maps_count, &[&space.found.len(), &space.entries.len()]);
    let count_w = width_of(g, &count, &f.body) + 2.0;
    let count = Label { text: count, at: rect(title.right, bar.top + 3.0, title.right + count_w, bar.bottom) };

    // What sorts the maps and how they are shown, at the right of the title; under it when there is no room.
    let sort_w = width_of(g, t.maps_sort, &f.body) + 10.0;
    let is_gallery = space.view == View::Gallery;
    let orders = Order::OF_GALLERY.map(|order| (order, width_of(g, order_label(order), &f.small) + 22.0));
    let views = [(View::Gallery, t.maps_gallery), (View::Table, t.maps_table)];
    let half = views.iter().map(|(_, text)| width_of(g, text, &f.body)).fold(0.0, f32::max) + 28.0;
    let orders_w = if is_gallery { sort_w + orders.iter().map(|(_, w)| w + 5.0).sum::<f32>() + 8.0 } else { 0.0 };
    let fits = count.at.right + GAP + orders_w + 2.0 * half <= right;
    let (mut x, mut y) = (if fits { right - orders_w - 2.0 * half } else { left }, if fits { bar.top } else { bar.bottom + 6.0 });
    let mut chips = Vec::new();
    let sort = is_gallery.then(|| Label { text: t.maps_sort.to_owned(), at: rect(x, y, x + sort_w, y + BAR_H) });
    if is_gallery {
        x += sort_w;
        for (order, width) in orders {
            let at = rect(x, y + 4.0, x + width, y + 4.0 + CHIP_H);
            chips.push(plain(Hit::Sort(order), order_label(order).to_owned(), at, space.order == order));
            x += width + 5.0;
        }
        x += 8.0;
        if x + 2.0 * half > right {
            (x, y) = (left, y + BAR_H + 4.0);
        }
    }
    let segment = views.into_iter().enumerate().map(|(i, (view, text))| {
        let at = rect(x + i as f32 * half, y, x + (i + 1) as f32 * half, y + BAR_H);
        plain(Hit::ShowAs(view), text.to_owned(), at, space.view == view)
    });
    let segment = segment.collect();

    let window = rect(area.left, y + BAR_H + 10.0, area.right, area.bottom);
    let mut down = Down { left, right, y: window.top - space.scroll() };
    let mut list = ListRects { title, count, sort, chips, segment, headings: Vec::new(), cards: Vec::new(), table: None, nothing: None };
    if space.found.is_empty() {
        list.nothing = Some(down.take(LINE_H + 8.0));
    } else if !is_gallery {
        let table = Table::new(columns(), (left, right), down.y, space.found.len(), ROW_H);
        down.y = table.at.bottom;
        list.table = Some(table);
    } else if space.order == Order::Ladder {
        for group in Group::ALL {
            let maps: Vec<usize> = space.found.iter().copied().filter(|&i| space.entries[i].group == group).collect();
            if !maps.is_empty() {
                list.headings.push(Label { text: group.title(maps.len()).to_uppercase(), at: down.take(HEADING_H) });
                down.take(6.0);
                place_cards(&mut list.cards, &maps, &mut down);
                down.take(16.0);
            }
        }
    } else {
        place_cards(&mut list.cards, &space.found, &mut down);
    }
    let height = down.y + MARGIN - window.top + space.scroll();
    Placed { main: MainRects::List(Box::new(list)), window, height }
}

/// Places as many pictures side by side as fit, filling the width.
fn place_cards(cards: &mut Vec<Card>, maps: &[usize], down: &mut Down) {
    let room = down.right - down.left + GAP;
    let columns = (room / (PICTURE_MIN + GAP)).floor().max(1.0);
    let width = room / columns - GAP;
    for row in maps.chunks(columns as usize) {
        let line = down.take(width + WORDS_H);
        for (i, &entry) in row.iter().enumerate() {
            let x = line.left + i as f32 * (width + GAP);
            let at = rect(x, line.top, x + width, line.bottom);
            cards.push(Card { entry, at, picture: rect(x, line.top, x + width, line.top + width) });
        }
        down.take(GAP);
    }
}

fn columns() -> Vec<Column<MapColumn>> {
    use Side::{Left, Right};

    let t = s::tr();
    let by = |order, title, side, width, share, drop| Column { kind: MapColumn::By(order), title, side, width, share, drop };
    vec![
        Column { kind: MapColumn::Picture, title: "", side: Left, width: 54.0, share: 0.0, drop: None },
        by(Order::Name, t.maps_col_map, Left, 170.0, 1.6, None),
        by(Order::Author, t.maps_author, Left, 130.0, 1.2, Some(3)),
        by(Order::Players, t.maps_players, Right, 106.0, 0.3, Some(4)),
        by(Order::Size, t.maps_size, Right, 106.0, 0.3, Some(5)),
        by(Order::Tileset, t.maps_tileset, Left, 126.0, 0.5, Some(2)),
        by(Order::Seasons, t.maps_col_seasons, Right, 122.0, 0.3, Some(1)),
        by(Order::Near, t.maps_col_near, Right, 186.0, 0.3, None),
    ]
}

// --- An open map ----------------------------------------------------------------------

fn sheet_rects(g: &Gfx, space: &MapsSpace, area: D2D_RECT_F, distances: DistanceChoice) -> Option<Placed> {
    let (t, f) = (s::tr(), &g.fonts);
    let (entry, inp) = (space.opened()?, space.input(distances)?);
    let (left, right) = (area.left + MARGIN, area.right - MARGIN);
    let head = rect(left, area.top + GAP, right, area.top + GAP + HEAD_H);
    let mut chips = Vec::new();
    let middle = f32::midpoint(head.top, head.bottom);
    let button = |x: f32, middle: f32, width: f32| rect(x, middle - BUTTON_H / 2.0, x + width, middle + BUTTON_H / 2.0);
    let back = button(left, middle, width_of(g, t.maps_back, &f.body) + 26.0);
    chips.push(plain(Hit::Back, t.maps_back.to_owned(), back, false));
    let name_left = back.right + GAP;
    let words = width_of(g, &entry.name, &f.title).max(width_of(g, &entry.subtitle(), &f.small));

    // Going to other maps and what is done with this one, at the end of the line; under it when there is no room.
    let position = space.position().map(|at| fill(t.maps_count, &[&(at + 1), &space.found.len()]));
    let position_w = position.as_ref().map_or(0.0, |text| width_of(g, text, &f.body) + 16.0);
    let download = entry
        .file()
        .map(|file| if space.downloading { t.maps_downloading.to_owned() } else { fill(t.maps_download, &[&file.bytes.div_ceil(1024)]) });
    let open_w = width_of(g, t.maps_open, &f.body) + 26.0;
    let download_w = download.as_ref().map_or(0.0, |text| width_of(g, text, &f.body) + 26.0 + 8.0);
    let steps_w = if position.is_some() { 2.0 * BUTTON_H + position_w + 10.0 } else { 0.0 };
    let needed = steps_w + open_w + download_w;
    let fits = name_left + words + GAP + needed <= right;
    let (mut x, line) = if fits { (right - needed, middle) } else { (left, head.bottom + 4.0 + BUTTON_H / 2.0) };
    let position = position.map(|text| {
        for (step, at) in [(Step::Previous, x), (Step::Next, x + BUTTON_H + position_w)] {
            let text = if step == Step::Previous { "‹" } else { "›" };
            let is_off = space.beside(step.by()).is_none();
            chips.push(Chip { is_off, ..plain(Hit::Go(step), text.to_owned(), button(at, line, BUTTON_H), false) });
        }
        let at = button(x + BUTTON_H, line, position_w);
        x += steps_w;
        Label { text, at }
    });
    chips.push(plain(Hit::OpenTab, t.maps_open.to_owned(), button(x, line, open_w), false));
    if let Some(text) = download {
        let at = button(x + open_w + 8.0, line, download_w - 8.0);
        chips.push(Chip { is_off: space.downloading, ..plain(Hit::Download, text, at, false) });
    }
    let name_right = if fits { right - needed - GAP } else { right };
    let name = rect(name_left, head.top, name_right, head.top + 29.0);
    let subtitle = rect(name_left, head.top + 28.0, name_right, head.bottom);
    let top = if fits { head.bottom } else { line + BUTTON_H / 2.0 } + 12.0;

    // The column goes beside the map, or under it in a narrow window: then both scroll.
    let is_wide = right - left >= COLUMN_W + COLUMN_GAP + MAP_MIN;
    let bottom = area.bottom - COLUMN_GAP;
    let scroll = space.scroll();
    let (canvas, tabs) = if is_wide {
        let column = right - COLUMN_W;
        (rect(left, top, column - COLUMN_GAP, bottom.max(top)), rect(column, top, right, top + TABS_H))
    } else {
        let height = ((area.bottom - top) * MAP_SHARE).min(MAP_MAX);
        let canvas = rect(left, top - scroll, right, top - scroll + height);
        (canvas, rect(left, canvas.bottom + COLUMN_GAP, right, canvas.bottom + COLUMN_GAP + TABS_H))
    };
    let content = rect(tabs.left, if is_wide { tabs.bottom - scroll } else { tabs.bottom }, tabs.right, bottom);
    let map = map_view::layout_beside(g, area, canvas, content, &inp);
    let info = (space.tab == Tab::Info).then(|| info_rects(g, entry, content));
    let ends = info.as_ref().map(Info::bottom).or(map.form_bottom()).unwrap_or(content.top);
    let (window, height, column) = if is_wide {
        let window = rect(tabs.left, tabs.bottom, tabs.right, bottom.max(tabs.bottom));
        (window, ends + COLUMN_PAD - tabs.bottom + scroll, rect(tabs.left, top, right, window.bottom))
    } else {
        let column = rect(tabs.left, tabs.top, tabs.right, ends + COLUMN_PAD);
        (rect(area.left, top, area.right, area.bottom), column.bottom + COLUMN_GAP - top + scroll, column)
    };
    let half = (tabs.right - tabs.left) / 2.0;
    let tabs = [(Tab::Distances, t.big_map_distances), (Tab::Info, t.maps_info)].into_iter().enumerate().map(|(i, (tab, text))| {
        let at = rect(tabs.left + i as f32 * half, tabs.top, tabs.left + (i + 1) as f32 * half, tabs.bottom);
        plain(Hit::Tab(tab), text.to_owned(), at, space.tab == tab)
    });
    let under = rect(area.left, top, area.right, area.bottom);
    let sheet = SheetRects { name, subtitle, chips, position, under, map, column, tabs: tabs.collect(), info };
    Some(Placed { main: MainRects::Sheet(Box::new(sheet)), window, height })
}

impl Info {
    fn bottom(&self) -> f32 {
        let last = self.blocks.last().map_or(0.0, |(_, at)| at.bottom);
        self.copy.as_ref().map_or(last, |copy| copy.at.bottom)
    }
}

/// What is told of a map, in order.
fn blocks(g: &Gfx, entry: &Entry, width: f32, label_w: f32) -> Vec<Block> {
    let (t, f) = (s::tr(), &g.fonts);
    let mut out = vec![Block::Heading(t.maps_description)];
    let description = if entry.card.description.is_empty() { t.maps_no_description } else { &entry.card.description };
    out.push(Block::Framed(wrap(g, description, width - 24.0, &f.small)));

    out.push(Block::Heading(t.maps_facts));
    let title = tidy(&entry.map.title);
    let variant = entry.variant.map(|v| fill(t.maps_variant, &[&v.number, &v.of]));
    let author = if entry.card.author.is_empty() { t.maps_no_author } else { &entry.card.author };
    let near = entry.near_tiles(1).map_or_else(|| t.maps_unmeasured.to_owned(), |tiles| fill(t.maps_nearest, &[&tiles]));
    let facts = [
        (t.maps_original, (title != entry.name).then(|| title.to_owned())),
        (t.maps_variants, variant),
        (t.maps_author, Some(author.to_owned())),
        (t.maps_size, Some(fill(t.maps_size_tiles, &[&entry.map.width, &entry.map.height]))),
        (t.maps_tileset, Some(entry.tileset.to_owned())),
        (t.maps_col_seasons, Some(entry.seasons().unwrap_or_else(|| t.maps_never_there.to_owned()))),
        (t.maps_near_label, Some(near)),
    ];
    let told = facts.into_iter().filter_map(|(label, value)| Some((label, value?)));
    out.extend(told.map(|(label, value)| Block::Fact { label, lines: wrap(g, &value, width - label_w, &f.body) }));

    out.push(Block::Heading(t.maps_places));
    let mut bases: Vec<&maps::Base> = entry.map.bases.iter().collect();
    bases.sort_by_key(|b| b.clock);
    out.extend(bases.into_iter().flat_map(|b| {
        let place = |name, at| Block::Place { clock: b.clock, name, at };
        [place(t.ways_main, b.main), place(t.ways_natural, b.natural)]
    }));

    out.push(Block::Heading(t.maps_file));
    match entry.file() {
        Some(file) => {
            out.push(Block::Words(wrap(g, &file.name, width, &f.body)));
            out.push(Block::Address(wrap_address(g, &file.url(), width - 24.0)));
        }
        None => out.push(Block::Words(wrap(g, t.maps_no_file, width, &f.body))),
    }
    out
}

fn info_rects(g: &Gfx, entry: &Entry, column: D2D_RECT_F) -> Info {
    let t = s::tr();
    let mut down = Down { left: column.left + COLUMN_PAD, right: column.right - COLUMN_PAD, y: column.top + 2.0 };
    let labels = [t.maps_original, t.maps_variants, t.maps_author, t.maps_size, t.maps_tileset, t.maps_col_seasons, t.maps_near_label];
    let label_w = labels.iter().map(|text| width_of(g, text, &g.fonts.body)).fold(0.0, f32::max) + 16.0;
    let mut placed = Vec::new();
    for block in blocks(g, entry, down.right - down.left, label_w) {
        let tall = |lines: &[String]| lines.len() as f32 * LINE_H;
        let height = match &block {
            Block::Heading(_) => {
                down.take(10.0);
                LABEL_H + 2.0
            }
            Block::Framed(lines) | Block::Address(lines) => tall(lines) + 18.0,
            Block::Words(lines) | Block::Fact { lines, .. } => tall(lines) + 6.0,
            Block::Place { .. } => 26.0,
        };
        let at = down.take(height);
        placed.push((block, at));
    }
    let copy = entry.file().map(|_| {
        down.take(8.0);
        let width = width_of(g, t.maps_copy_link, &g.fonts.body) + 26.0;
        plain(Hit::CopyLink, t.maps_copy_link.to_owned(), rect(down.left, down.y, down.left + width, down.y + BUTTON_H), false)
    });
    Info { blocks: placed, copy, label_w }
}

/// Splits an address, which has no spaces, into lines that fit a width.
fn wrap_address(g: &Gfx, address: &str, width: f32) -> Vec<String> {
    let mut lines = vec![String::new()];
    for c in address.chars() {
        let line = lines.last_mut().expect("there is always a line");
        line.push(c);
        if g.measure(line, &g.fonts.small) > width {
            line.pop();
            lines.push(c.to_string());
        }
    }
    lines
}

// --- The scroll and the pointer ---------------------------------------------------------

/// Thumb of the scroll bar, if it is needed.
pub(crate) fn thumb(space: &MapsSpace, r: &Rects) -> Option<D2D_RECT_F> {
    let window = r.window;
    let height = window.bottom - window.top;
    if r.main.is_none() || r.height <= height + 0.5 {
        return None;
    }
    let size = (height * height / r.height).max(24.0).min(height);
    let at = window.top + (height - size) * space.scroll() / (r.height - height);
    Some(rect(window.right - SCROLL_W, at, window.right - 2.0, at + size))
}

/// The scroll for a thumb moved `dy` from where it was with scroll `from`.
pub(crate) fn dragged(space: &MapsSpace, r: &Rects, from: f32, dy: f32) -> f32 {
    let height = r.window.bottom - r.window.top;
    let track = thumb(space, r).map_or(1.0, |t| height - (t.bottom - t.top));
    from + dy * (r.height - height) / track.max(1.0)
}

/// How the keyboard goes over the maps found.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Move {
    By(isize),
    Row { down: bool },
    First,
    Last,
}

impl MapsSpace {
    /// The map a key goes to from the one it is on.
    pub(crate) fn moved(&self, to: Move, r: &Rects) -> Option<usize> {
        let last = self.found.len().checked_sub(1)?;
        let at = self.marked.and_then(|marked| self.found.iter().position(|&i| i == marked));
        let row = |at: usize, down: bool| -> Option<usize> {
            if self.view == View::Table {
                return Some(at.saturating_add_signed(if down { 1 } else { -1 }).min(last));
            }
            let from = r.places().into_iter().find(|&(entry, _)| entry == self.found[at])?.1;
            let entry = r.next_row(from, down)?;
            self.found.iter().position(|&i| i == entry)
        };
        let next = match (to, at) {
            (Move::Last, _) => last,
            (Move::First, _) | (_, None) => 0,
            (Move::By(by), Some(at)) => at.saturating_add_signed(by).min(last),
            (Move::Row { down }, Some(at)) => row(at, down).unwrap_or(at),
        };
        self.found.get(next).copied()
    }

    /// The scroll closest to the one there is with which a map of the list is seen whole.
    pub(crate) fn scroll_to(&self, entry: usize, r: &Rects) -> f32 {
        let key = if self.view == View::Table { self.found.iter().position(|&i| i == entry) } else { Some(entry) };
        let Some((_, at)) = r.places().into_iter().find(|&(i, _)| Some(i) == key) else { return self.scroll };
        let titles = if self.view == View::Table { TITLES_H } else { 0.0 };
        let (above, below) = (r.window.top + titles - at.top, at.bottom - r.window.bottom);
        if above > 0.0 { self.scroll - above } else { self.scroll + below.max(0.0) }
    }
}

/// What is under the pointer.
pub(crate) fn hit(g: &Gfx, space: &MapsSpace, r: &Rects, distances: DistanceChoice, x: f32, y: f32) -> Option<Hit> {
    let on = |chip: &&Chip| !chip.is_off && contains(&chip.at, x, y);
    if let Some(side) = r.side.as_ref().filter(|side| contains(&side.at, x, y) && x < side.at.right - EDGE) {
        let seen = || side.seen.iter().position(|b| contains(b, x, y)).map(Hit::Seen);
        return Some(side.chips.iter().find(on).map(|c| c.hit).or_else(seen).unwrap_or(Hit::Rest));
    }
    // The splitter of the side bar goes a little over the main part.
    let main = r.main.as_ref().filter(|_| contains(&r.area, x, y) && x >= r.area.left + EDGE)?;
    let in_window = contains(&r.window, x, y);
    if in_window && x >= r.window.right - SCROLL_W - 2.0 && thumb(space, r).is_some() {
        return Some(Hit::Scrollbar);
    }
    let found = match main {
        MainRects::List(list) => {
            let chips = list.chips.iter().chain(&list.segment);
            let map = || {
                if !in_window {
                    return None;
                }
                let card = list.cards.iter().find(|card| contains(&card.at, x, y)).map(|card| Hit::Map(card.entry));
                card.or_else(|| table_hit(space, list.table.as_ref()?, r.window, x, y))
            };
            chips.into_iter().find(on).map(|c| c.hit).or_else(map)
        }
        MainRects::Sheet(sheet) => sheet_hit(g, space, r, sheet, distances, x, y),
    };
    Some(found.unwrap_or(Hit::Rest))
}

fn table_hit(space: &MapsSpace, table: &Table<MapColumn>, window: D2D_RECT_F, x: f32, y: f32) -> Option<Hit> {
    let titles = table.titles(window);
    if contains(&titles, x, y) {
        return match table.columns.iter().find(|column| contains(&column.whole(titles), x, y))?.kind {
            MapColumn::By(order) => Some(Hit::Sort(order)),
            MapColumn::Picture => None,
        };
    }
    let row = table.rows.iter().position(|row| contains(row, x, y))?;
    space.found.get(row).map(|&entry| Hit::Map(entry))
}

fn sheet_hit(g: &Gfx, space: &MapsSpace, r: &Rects, sheet: &SheetRects, distances: DistanceChoice, x: f32, y: f32) -> Option<Hit> {
    let on = |chip: &&Chip| !chip.is_off && contains(&chip.at, x, y);
    if let Some(chip) = sheet.chips.iter().find(on) {
        return Some(chip.hit);
    }
    // What scrolls under the first line is not seen.
    if !contains(&sheet.under, x, y) {
        return None;
    }
    if let Some(tab) = sheet.tabs.iter().find(on) {
        return Some(tab.hit);
    }
    let is_on_column = contains(&r.window, x, y);
    let copy = sheet.info.as_ref().and_then(|info| info.copy.as_ref()).filter(on).filter(|_| is_on_column);
    if let Some(copy) = copy {
        return Some(copy.hit);
    }
    if !is_on_column && !contains(&sheet.map.canvas, x, y) {
        return None;
    }
    map_view::hit(g, &sheet.map, &space.input(distances)?, x, y).map(Hit::OnMap)
}

#[cfg(test)]
mod tests {
    use maps::card::latest_season;

    use super::*;

    #[test]
    fn the_current_season_is_named_by_its_number() {
        assert!(Group::Season.label().contains(&latest_season().to_string()));
        assert_ne!(Group::Earlier.label(), Group::Never.label());
    }
}
