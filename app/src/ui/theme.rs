//! Colour palette (dark theme), as `0xRRGGBB` values.

#![expect(clippy::unreadable_literal, reason = "colours are written as 0xRRGGBB, the way designers give them")]

use replay::build_order::Item;

use crate::ui::layout::Category;

/// Window background.
pub(crate) const BG: u32 = 0x0d1117;
/// Header, footer and empty-state panels.
pub(crate) const PANEL: u32 = 0x161b22;
/// Activity bar (the panel buttons on the far left).
pub(crate) const ACTIVITY: u32 = 0x0a0d12;
/// Folder icons.
pub(crate) const FOLDER: u32 = 0xd7ba7d;
/// Card and button background.
pub(crate) const CARD: u32 = 0x1a212c;
/// Card and button background under the pointer.
pub(crate) const CARD_HOVER: u32 = 0x222b39;
/// Tooltip background.
pub(crate) const TOOLTIP: u32 = 0x1f2633;
/// Lines and outlines.
pub(crate) const BORDER: u32 = 0x30363d;
/// Primary text.
pub(crate) const TEXT: u32 = 0xe6edf3;
/// Secondary text.
pub(crate) const MUTED: u32 = 0x8b949e;
/// Tertiary text (hints, keyboard shortcuts).
pub(crate) const FAINT: u32 = 0x6e7681;
/// Active controls.
pub(crate) const ACCENT: u32 = 0x58a6ff;
/// Errors and rejected orders.
pub(crate) const DANGER: u32 = 0xf85149;
/// Warnings that do not stop anything (a supply that looks wrong).
pub(crate) const WARNING: u32 = 0xd29922;
/// Something that is right (a build order that follows the rules).
pub(crate) const SUCCESS: u32 = 0x3fb950;
/// A filter that is chosen.
pub(crate) const CHOSEN: u32 = 0x1f3a5f;
/// The main button of a row of a table.
pub(crate) const BUTTON: u32 = 0x1f5fb0;
/// Between the rows of a table.
pub(crate) const ROW_LINE: u32 = 0x1c232d;
/// Studies and research.
pub(crate) const PURPLE: u32 = 0xbc8cff;
/// Text on a coloured badge.
pub(crate) const WHITE: u32 = 0xffffff;
/// The four colours of the variation branches.
pub(crate) const BRANCH_COLORS: [u32; 4] = [0x7f77dd, 0x1d9e75, 0xd85a30, 0xd4537e];
/// Research in the timeline, as in the game.
pub(crate) const RESEARCH_YELLOW: u32 = 0xfcfc38;
/// Shadows.
pub(crate) const SHADOW: u32 = 0x000000;
/// Around the big map.
pub(crate) const MAP_VOID: u32 = 0x06080b;
/// Resources of the map, without the game's graphics.
pub(crate) const MAP_MINERALS: u32 = 0x5ac8ff;
pub(crate) const MAP_GAS: u32 = 0x3ce678;

/// Protoss, Terran and Zerg, in the Players space.
pub(crate) const RACE_COLORS: [u32; 3] = [0xe8c268, 0x6cb6ff, 0xc39bff];

/// What flies, and what walks, on the big map.
pub(crate) const AIR: u32 = 0x4fd8e8;
pub(crate) const GROUND: u32 = 0xe3a04a;

/// Accent colour of a card, by category.
pub(crate) fn card_color(item: Item, cat: Category) -> u32 {
    match (item, cat) {
        (_, Category::Worker) => 0x8b949e,
        (_, Category::Unit) => SUCCESS,
        (_, Category::Building) => 0x58a6ff,
        (Item::Tech(_), _) => PURPLE,
        _ => 0xd29922, // upgrades
    }
}

/// The game's 16 player colours, exactly as `game/tminimap.pcx` holds them
/// (the same as the first shade of each player in `game/tunit.pcx`).
pub(crate) const GAME_COLORS: [u32; 16] = [
    0xf40404, // red
    0x0c48cc, // blue
    0x2cb494, // teal
    0x88409c, // purple
    0xf88c14, // orange
    0x703014, // brown
    0xcce0d0, // white
    0xfcfc38, // yellow
    0x088008, // green
    0xfcfc7c, // pale yellow
    0xecc4b0, // tan
    0x4068d4, // azure
    0x74a47c, // pale green
    0x9090b8, // bluish grey
    0xfcfc7c, // light yellow (the same as pale yellow in the game's files)
    0x00e4fc, // cyan
];

/// A player's colour (palette index): the game's own.
pub(crate) fn player_color(index: Option<u32>) -> u32 {
    index.and_then(|i| GAME_COLORS.get(i as usize).copied()).unwrap_or(ACCENT)
}

/// Converts `0xRRGGBB` to a Win32 `COLORREF` value (`0x00BBGGRR`).
pub(crate) const fn colorref(rgb: u32) -> u32 {
    ((rgb & 0xff) << 16) | (rgb & 0xff00) | ((rgb >> 16) & 0xff)
}
