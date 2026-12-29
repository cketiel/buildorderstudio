//! A replay's build order computed by the simulator, in the types the application shows.

use replay::build_order::{BuildOrder, Event, PlayerBuild};

use crate::{Entry, Game};

/// Reads a replay and computes its build order by playing it.
///
/// # Errors
///
/// A [`replay::Error`] if it is not a replay, or it is damaged.
pub fn parse(data: &[u8]) -> replay::Result<BuildOrder> {
    let sections = replay::container::read_sections(data)?;
    let header = replay::header::parse_header(&sections)?;
    let mut game = Game::new(&header, &sections.map, sections.unit_limit);
    let mut iter = replay::commands::commands(&sections.commands);
    let mut last = 0;
    for cmd in iter.by_ref() {
        last = cmd.frame;
        game.feed(&cmd);
    }
    game.run_to(last.max(header.frames));
    let players = header
        .players
        .iter()
        .map(|p| {
            let owner = game.player_of(p.id);
            let mut events: Vec<Event> = game.entries().iter().filter(|e| Some(e.owner) == owner).map(to_event).collect();
            events.sort_by_key(|e| e.frame);
            PlayerBuild {
                player: p.clone(),
                events,
                flights: Vec::new(),
                left_frame: owner.and_then(|o| game.world()[o].left_frame),
                shared: 0,
                reference: false,
            }
        })
        .collect();
    let (skipped, truncated) = (iter.skipped, iter.truncated);
    Ok(replay::build_order::assemble(sections.format, header, &sections.commands, players, skipped, truncated))
}

fn to_event(entry: &Entry) -> Event {
    Event {
        order_frame: entry.order_frame,
        slot: entry.slot,
        done_frame: entry.done.unwrap_or(entry.order_frame),
        level: entry.level,
        supply_x2: entry.supply_x2,
        supply_cap_x2: entry.supply_cap_x2,
        status: entry.status,
        end_frame: entry.end_frame,
        ..Event::new(entry.start.unwrap_or(entry.order_frame), entry.item, entry.source)
    }
}
