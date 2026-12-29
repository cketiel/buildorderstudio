//! Tables whose columns share the width: the same on every page, whatever is written in them.

use windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F;

use crate::platform::gfx::rect;

/// Height of the titles of the columns.
pub(crate) const TITLES_H: f32 = 28.0;
/// Room at both sides of what a cell says.
const PADDING: f32 = 10.0;

/// The side a column is written from.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Side {
    Left,
    /// For numbers: their units go one under the other.
    Right,
}

/// A column to place.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Column<C> {
    /// Which one it is.
    pub kind: C,
    pub title: &'static str,
    pub side: Side,
    /// The least it needs.
    pub width: f32,
    /// Its part of the width left over.
    pub share: f32,
    /// When there is no room, those with the highest number go first; those with none always stay.
    pub drop: Option<u8>,
}

/// A column in its place.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Placed<C> {
    pub kind: C,
    pub title: &'static str,
    pub side: Side,
    left: f32,
    right: f32,
}

impl<C> Placed<C> {
    /// Where the column writes in a row.
    pub(crate) fn cell(&self, row: D2D_RECT_F) -> D2D_RECT_F {
        rect(self.left + PADDING, row.top, self.right - PADDING, row.bottom)
    }

    /// The whole width of the column in a row.
    pub(crate) fn whole(&self, row: D2D_RECT_F) -> D2D_RECT_F {
        rect(self.left, row.top, self.right, row.bottom)
    }
}

/// A table in its place.
#[derive(Debug)]
pub(crate) struct Table<C> {
    pub columns: Vec<Placed<C>>,
    /// The titles and the rows.
    pub at: D2D_RECT_F,
    pub rows: Vec<D2D_RECT_F>,
}

impl<C: Copy> Table<C> {
    /// Places a table from `top` on.
    pub(crate) fn new(mut columns: Vec<Column<C>>, (left, right): (f32, f32), top: f32, rows: usize, row_h: f32) -> Self {
        let room = right - left;
        let needed = |columns: &[Column<C>]| columns.iter().map(|c| c.width).sum::<f32>();
        while needed(&columns) > room {
            let last = columns.iter().enumerate().filter_map(|(i, c)| Some((c.drop?, i))).max();
            let Some((_, last)) = last else { break };
            columns.remove(last);
        }
        // Without room even so, those that can grow shrink.
        let lacking = needed(&columns) - room;
        let elastic = columns.iter().filter(|c| c.share > 0.0).map(|c| c.width).sum::<f32>();
        if lacking > 0.0 && elastic > 0.0 {
            let left = (1.0 - lacking / elastic).max(0.0);
            for column in columns.iter_mut().filter(|c| c.share > 0.0) {
                column.width *= left;
            }
        }
        let spare = (room - needed(&columns)).max(0.0);
        let shares = columns.iter().map(|c| c.share).sum::<f32>().max(1.0);
        let mut x = left;
        let columns = columns
            .into_iter()
            .map(|c| {
                let start = x;
                x += c.width + spare * c.share / shares;
                Placed { kind: c.kind, title: c.title, side: c.side, left: start.round(), right: x.round() }
            })
            .collect();
        let row = |i: usize| {
            let top = top + TITLES_H + i as f32 * row_h;
            rect(left, top, right, top + row_h)
        };
        Self { columns, at: rect(left, top, right, top + TITLES_H + rows as f32 * row_h), rows: (0..rows).map(row).collect() }
    }

    /// Where the titles are: they stay in sight while some row is.
    pub(crate) fn titles(&self, area: D2D_RECT_F) -> D2D_RECT_F {
        let last = self.rows.last().map_or(self.at.top, |r| r.top - TITLES_H);
        let top = area.top.clamp(self.at.top, last.max(self.at.top));
        rect(self.at.left, top, self.at.right, top + TITLES_H)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn columns() -> Vec<Column<char>> {
        let column = |kind, width, share, drop| Column { kind, title: "", side: Side::Left, width, share, drop };
        vec![column('a', 100.0, 1.0, None), column('b', 100.0, 0.0, Some(1)), column('c', 100.0, 3.0, Some(2))]
    }

    fn kinds(table: &Table<char>) -> String {
        table.columns.iter().map(|c| c.kind).collect()
    }

    #[test]
    fn columns_share_the_width() {
        let table = Table::new(columns(), (0.0, 700.0), 10.0, 2, 30.0);
        assert_eq!(table.columns.iter().map(|c| c.right).collect::<Vec<_>>(), [200.0, 300.0, 700.0]);
        assert_eq!((table.rows[1].top, table.at.bottom), (68.0, 98.0));
    }

    #[test]
    fn the_least_important_columns_go_when_there_is_no_room() {
        assert_eq!(kinds(&Table::new(columns(), (0.0, 250.0), 0.0, 0, 30.0)), "ab");
        let narrow = Table::new(columns(), (0.0, 50.0), 0.0, 0, 30.0);
        assert_eq!((kinds(&narrow).as_str(), narrow.columns[0].right), ("a", 50.0));
    }

    #[test]
    fn the_titles_stay_while_there_are_rows() {
        let table = Table::new(columns(), (0.0, 400.0), 0.0, 5, 30.0);
        let titles = |top| table.titles(rect(0.0, top, 400.0, 900.0)).top;
        assert_eq!([titles(-20.0), titles(50.0), titles(900.0)], [0.0, 50.0, 120.0]);
    }
}
