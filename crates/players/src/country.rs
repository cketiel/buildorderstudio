//! Countries, by their three-letter code (ISO 3166-1), and the regions the rankings are filtered by.

use std::fmt;

/// A country.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Country([u8; 3]);

/// The regions of the league's ranking.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Region {
    /// Europe.
    Europe,
    /// North and Central America, and the Caribbean.
    NorthAmerica,
    /// South America.
    SouthAmerica,
}

impl Region {
    /// Every region.
    pub const ALL: [Region; 3] = [Region::Europe, Region::NorthAmerica, Region::SouthAmerica];

    fn countries(self) -> &'static [&'static str] {
        match self {
            Region::Europe => &EUROPE,
            Region::NorthAmerica => &NORTH_AMERICA,
            Region::SouthAmerica => &SOUTH_AMERICA,
        }
    }
}

impl Country {
    /// The country of the Korean professionals.
    pub const KOREA: Country = Country(*b"KOR");

    /// Reads a code such as `POL`; `None` when it does not look like one.
    pub fn from_code(code: &str) -> Option<Self> {
        let code: [u8; 3] = code.as_bytes().try_into().ok()?;
        code.iter().all(u8::is_ascii_uppercase).then_some(Self(code))
    }

    /// The region it is in, among those of the ranking.
    pub fn region(self) -> Option<Region> {
        let code = self.to_string();
        Region::ALL.into_iter().find(|r| r.countries().contains(&code.as_str()))
    }
}

impl fmt::Display for Country {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.iter().try_for_each(|b| write!(f, "{}", char::from(*b)))
    }
}

/// The countries of [`Region::Europe`].
const EUROPE: [&str; 57] = [
    "ALA", "ALB", "AND", "ARM", "AUT", "AZE", "BEL", "BGR", "BIH", "BLR", "CHE", "CYP", "CZE", "DEU", "DNK", "ESP", "EST", "FIN", "FRA",
    "FRO", "GBR", "GEO", "GGY", "GIB", "GRC", "HRV", "HUN", "IMN", "IRL", "ISL", "ITA", "JEY", "LIE", "LTU", "LUX", "LVA", "MCO", "MDA",
    "MKD", "MLT", "MNE", "NLD", "NOR", "POL", "PRT", "ROU", "RUS", "SJM", "SMR", "SRB", "SVK", "SVN", "SWE", "TUR", "UKR", "VAT", "XKK",
];
/// The countries of [`Region::NorthAmerica`].
const NORTH_AMERICA: [&str; 41] = [
    "ABW", "AIA", "ATG", "BES", "BHS", "BLM", "BLZ", "BMU", "BRB", "CAN", "CRI", "CUB", "CUW", "CYM", "DMA", "DOM", "GLP", "GRD", "GRL",
    "GTM", "HND", "HTI", "JAM", "KNA", "LCA", "MAF", "MEX", "MSR", "MTQ", "NIC", "PAN", "PRI", "SLV", "SPM", "SXM", "TCA", "TTO", "USA",
    "VCT", "VGB", "VIR",
];
/// The countries of [`Region::SouthAmerica`].
const SOUTH_AMERICA: [&str; 14] = ["ARG", "BOL", "BRA", "CHL", "COL", "ECU", "FLK", "GUF", "GUY", "PER", "PRY", "SUR", "URY", "VEN"];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn countries_have_their_region() {
        let region = |code| Country::from_code(code).and_then(Country::region);
        assert_eq!(region("POL"), Some(Region::Europe));
        assert_eq!(region("CUB"), Some(Region::NorthAmerica));
        assert_eq!(region("PER"), Some(Region::SouthAmerica));
        assert_eq!(region("KOR"), None);
        assert_eq!(Country::from_code("pl"), None);
    }

    #[test]
    fn no_country_is_in_two_regions() {
        let mut all: Vec<&str> = Region::ALL.into_iter().flat_map(|r| r.countries().iter().copied()).collect();
        let count = all.len();
        all.sort_unstable();
        all.dedup();
        assert_eq!(all.len(), count);
    }
}
