//! Known StarCraft players: who is who on each server, the rankings they are in and their recent games.
//!
//! Nothing here reaches the network: each module gives the address of a question and reads its answer, and
//! the application does the asking.
//!
//! | Module | Purpose |
//! | --- | --- |
//! | [`person`] | The table of players and their accounts |
//! | [`country`] | Countries and the regions of the rankings |
//! | [`bsl`] | The ranking of the Bombastic Starleague |
//! | [`shieldbattery`] | The 1v1 ladder of `ShieldBattery`, its games and their replays |
//! | [`battlenet`] | Battle.net, through the server the running game opens on this PC |
//! | [`game`] | A game, whichever server it was played on |

pub mod battlenet;
pub mod bsl;
pub mod country;
pub mod game;
pub mod person;
pub mod shieldbattery;

mod time;

use std::fmt;

/// Why the answer of a server could not be read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum AnswerError {
    /// It is not JSON.
    Json(support::json::ParseError),
    /// It is JSON, without what was asked for.
    Unexpected,
}

impl fmt::Display for AnswerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            AnswerError::Json(e) => e.fmt(f),
            AnswerError::Unexpected => f.write_str("unexpected answer"),
        }
    }
}

impl std::error::Error for AnswerError {}

impl From<support::json::ParseError> for AnswerError {
    fn from(e: support::json::ParseError) -> Self {
        AnswerError::Json(e)
    }
}

/// Reads an answer. The game cuts some texts in the middle of a letter: those letters are lost, not the answer.
fn read(answer: &[u8]) -> Result<support::json::Value, AnswerError> {
    Ok(support::json::parse(&String::from_utf8_lossy(answer))?)
}

/// A number of JSON, when it is zero or more and not too large to be exact; rounded.
#[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "the range is checked: the cast only drops decimals")]
fn to_whole(number: f64) -> Option<u64> {
    (0.0..1e15).contains(&number).then(|| number.round() as u64)
}

/// A member that is a whole number, zero or more.
fn whole(row: &support::json::Value, key: &str) -> Option<u64> {
    row.number(key).and_then(to_whole)
}

/// A member that is a whole number of everyday size.
fn count(row: &support::json::Value, key: &str) -> Option<u32> {
    whole(row, key).and_then(|n| u32::try_from(n).ok())
}

/// Writes a name as part of an address.
fn percent_encode(text: &str) -> String {
    use std::fmt::Write as _;

    let mut out = String::with_capacity(text.len());
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || b"-_.~".contains(&byte) {
            out.push(char::from(byte));
        } else {
            let _ = write!(out, "%{byte:02X}");
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_safe_in_an_address() {
        assert_eq!(percent_encode("By.SnOw1"), "By.SnOw1");
        assert_eq!(percent_encode("[a]/b?c d"), "%5Ba%5D%2Fb%3Fc%20d");
    }

    #[test]
    fn a_cut_letter_does_not_spoil_the_answer() {
        let value = read(b"{\"map\": \"ab\xec\", \"n\": 1}").unwrap();
        assert_eq!(value.str("map"), Some("ab\u{fffd}"));
        assert!(read(b"<html>").is_err());
    }
}
