//! Positions on the map, in pixels and in tiles.

/// Pixels per side of a map tile.
pub const TILE_SIZE: u32 = 32;

/// A position on the map, in pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Position {
    /// Distance from the left edge.
    pub x: u32,
    /// Distance from the top edge.
    pub y: u32,
}

impl Position {
    /// The tile it is in.
    pub fn tile(self) -> TilePosition {
        let tile = |pixel: u32| u16::try_from(pixel / TILE_SIZE).unwrap_or(u16::MAX);
        TilePosition { x: tile(self.x), y: tile(self.y) }
    }

    /// Square of the straight distance to another position.
    pub fn distance_squared(self, other: Position) -> u64 {
        u64::from(self.x.abs_diff(other.x)).pow(2) + u64::from(self.y.abs_diff(other.y)).pow(2)
    }

    /// Whether another position is nearer than `distance` pixels.
    pub fn is_within(self, other: Position, distance: u32) -> bool {
        self.distance_squared(other) < u64::from(distance).pow(2)
    }
}

/// A position on the map, in tiles.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TilePosition {
    /// Column, from the left.
    pub x: u16,
    /// Row, from the top.
    pub y: u16,
}

impl TilePosition {
    /// The tile in a column and a row.
    pub const fn new(x: u16, y: u16) -> Self {
        TilePosition { x, y }
    }

    /// The top left pixel of the tile.
    pub fn corner(self) -> Position {
        Position { x: u32::from(self.x) * TILE_SIZE, y: u32::from(self.y) * TILE_SIZE }
    }

    /// The pixel in the middle of the tile.
    pub fn center(self) -> Position {
        let middle = |tile: u16| u32::from(tile) * TILE_SIZE + TILE_SIZE / 2;
        Position { x: middle(self.x), y: middle(self.y) }
    }

    /// Whether it is the same tile as another, or one that touches it.
    pub fn touches(self, other: TilePosition) -> bool {
        self.x.abs_diff(other.x) <= 1 && self.y.abs_diff(other.y) <= 1
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tile_is_centred_in_its_pixels() {
        assert_eq!(TilePosition::new(2, 0).center(), Position { x: 80, y: 16 });
    }

    #[test]
    fn distances_at_the_edge_of_the_range_do_not_overflow() {
        let far = TilePosition::new(u16::MAX, u16::MAX).center();
        assert!(!far.is_within(Position { x: 0, y: 0 }, 1000));
        assert!(far.is_within(far, 1));
    }
}
