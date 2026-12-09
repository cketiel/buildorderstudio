//! A replay's build order computed by the simulator, in the types the application shows.

use replay::build_order::{BuildOrder, Event, PlayerBuild};

use crate::Game;

/// Reads a replay and computes its build order by playing it.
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
            let owner = game.owner_of(p.id);
            let mut events: Vec<Event> = game
                .entries
                .iter()
                .filter(|e| Some(e.owner) == owner)
                .map(|e| Event {
                    frame: e.start.unwrap_or(e.order_frame),
                    order_frame: e.order_frame,
                    slot: e.slot,
                    done_frame: e.done.unwrap_or(e.order_frame),
                    item: e.item,
                    source: e.source,
                    level: e.level,
                    supply_x2: e.supply_x2,
                    supply_cap_x2: e.cap_x2,
                    status: e.status,
                    end_frame: e.end_frame,
                    note: String::new(),
                })
                .collect();
            events.sort_by_key(|e| e.frame);
            PlayerBuild { player: p.clone(), events, left_frame: owner.and_then(|o| game.left_frame(o)), shared: 0, reference: false }
        })
        .collect();
    let (skipped, truncated) = (iter.skipped, iter.truncated);
    Ok(replay::build_order::assemble(sections.format, header, &sections.commands, players, skipped, truncated))
}
