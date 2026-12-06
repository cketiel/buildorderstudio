//! Colour palette (dark theme), as `0xRRGGBB` values.

use replay::build_order::Item;

use crate::ui::layout::Category;

/// Window background.
pub const BG: u32 = 0x0d1117;
/// Header, footer and empty-state panels.
pub const PANEL: u32 = 0x161b22;
/// Activity bar (the panel buttons on the far left).
pub const ACTIVITY: u32 = 0x0a0d12;
/// Folder icons.
pub const FOLDER: u32 = 0xd7ba7d;
/// Card and button background.
pub const CARD: u32 = 0x1a212c;
/// Card and button background under the pointer.
pub const CARD_HOVER: u32 = 0x222b39;
/// Tooltip background.
pub const TOOLTIP: u32 = 0x1f2633;
/// Lines and outlines.
pub const BORDER: u32 = 0x30363d;
/// Primary text.
pub const TEXT: u32 = 0xe6edf3;
/// Secondary text.
pub const MUTED: u32 = 0x8b949e;
/// Tertiary text (hints, keyboard shortcuts).
pub const FAINT: u32 = 0x6e7681;
/// Active controls.
pub const ACCENT: u32 = 0x58a6ff;
/// Errors and rejected orders.
pub const DANGER: u32 = 0xf85149;
/// Warnings that do not stop anything (a supply that looks wrong).
pub const WARNING: u32 = 0xd29922;
/// Shadows.
pub const SHADOW: u32 = 0x000000;

/// Accent colour of a card, by category.
pub fn card_color(item: Item, cat: Category) -> u32 {
    match (item, cat) {
        (_, Category::Worker) => 0x8b949e,
        (_, Category::Unit) => 0x3fb950,
        (_, Category::Building) => 0x58a6ff,
        (Item::Tech(_), _) => 0xbc8cff,
        _ => 0xd29922, // upgrades
    }
}

/// In-game player colour (palette index), brightened for a dark background.
pub fn player_color(index: Option<u32>) -> u32 {
    match index.unwrap_or(u32::MAX) {
        0 => 0xff5a5a,  // red
        1 => 0x5b8cff,  // blue
        2 => 0x3fd0b0,  // teal
        3 => 0xb77fd6,  // purple
        4 => 0xffa140,  // orange
        5 => 0xc08a5c,  // brown
        6 => 0xe8eef0,  // white
        7 => 0xf5e663,  // yellow
        8 => 0x58c25a,  // green
        9 => 0xf0ee9a,  // pale yellow
        10 => 0xeec9b5, // tan
        11 => 0x6f9cff, // azure
        _ => ACCENT,
    }
}

/// Converts `0xRRGGBB` to a Win32 `COLORREF` value (`0x00BBGGRR`).
pub const fn colorref(rgb: u32) -> u32 {
    ((rgb & 0xff) << 16) | (rgb & 0xff00) | ((rgb >> 16) & 0xff)
}
