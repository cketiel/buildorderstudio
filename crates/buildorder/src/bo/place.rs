//! Where a building goes, in words that mean something on any map.

/// A place every map has. A build order names places and not coordinates, so it can be put on whichever map
/// the reader chooses.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Place {
    /// The player's main base.
    Main,
    /// The player's natural expansion.
    Natural,
    /// The enemy's main base.
    EnemyMain,
    /// The enemy's natural expansion.
    EnemyNatural,
    /// The middle of the map.
    Middle,
}

impl Place {
    /// Every place, from the player's base outwards.
    pub const ALL: [Place; 5] = [Place::Main, Place::Natural, Place::Middle, Place::EnemyNatural, Place::EnemyMain];

    /// Its name in a file.
    pub const fn name(self) -> &'static str {
        match self {
            Place::Main => "main",
            Place::Natural => "natural",
            Place::EnemyMain => "enemy main",
            Place::EnemyNatural => "enemy natural",
            Place::Middle => "middle",
        }
    }

    /// The place with this name.
    pub fn from_name(name: &str) -> Option<Place> {
        let name = name.trim();
        Place::ALL.into_iter().find(|p| p.name().eq_ignore_ascii_case(name))
    }
}
