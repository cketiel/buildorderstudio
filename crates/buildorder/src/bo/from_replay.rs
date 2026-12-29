//! Build orders saved from a replay.

use replay::build_order::{BuildOrder, Event, Item, PlayerBuild};
use replay::data;
use replay::position::TilePosition;

use super::{BoFile, Origin, Place, Step, default_name};

/// How far from its order in the replay a step can be to take its position: about ten seconds.
const SAME_ORDER_FRAMES: u32 = 240;

impl BoFile {
    /// The build order of one player of a replay, faithful to it: every
    /// order in time order, with what happened to it (accepted, cancelled,
    /// lost, turned down). `replay` is the replay's file name.
    pub fn from_replay(bo: &BuildOrder, player: usize, replay: &str) -> BoFile {
        let pb = &bo.players[player];
        let race = pb.player.race;
        let others: String = bo.players.iter().enumerate().filter(|&(i, _)| i != player).map(|(_, p)| p.player.race.letter()).collect();
        let matchup = if others.is_empty() { race.letter().to_string() } else { format!("{}v{}", race.letter(), others) };
        BoFile {
            origin: Origin::Replay,
            title: default_name(&pb.player.name, &bo.header.map_name),
            race: Some(race),
            matchup,
            // Values are one trimmed line each, as the file stores them.
            player: pb.player.name.trim().to_owned(),
            map: bo.header.map_name.trim().to_owned(),
            replay: replay.to_owned(),
            length: bo.header.frames,
            color: pb.player.color,
            steps: pb
                .events
                .iter()
                .map(|e| Step {
                    frame: e.frame,
                    supply_x2: e.supply_x2,
                    cap_x2: e.supply_cap_x2,
                    manual_supply: false,
                    item: e.item,
                    // A turned-down 3-level upgrade has no level of its own:
                    // the file names it as the first.
                    level: match e.item {
                        Item::Upgrade(id) if e.level == 0 && data::upgrade(id).is_some_and(|d| d.max_level() > 1) => 1,
                        _ => e.level,
                    },
                    note: String::new(),
                    status: e.status,
                    end_frame: e.end_frame,
                    anchor: None,
                    place: None,
                    tile: None,
                    rally: None,
                })
                .collect(),
            ..Default::default()
        }
    }

    /// Says where the buildings of steps just read from `player` went; `place_of` names the place of a tile,
    /// if it has one.
    pub fn set_places(&mut self, player: &PlayerBuild, place_of: impl Fn(TilePosition) -> Option<Place>) {
        for (step, event) in self.steps.iter_mut().zip(&player.events) {
            step.place = event.tile.filter(|_| step.goes_somewhere()).and_then(&place_of);
        }
    }

    /// Keeps where everything of `player` went: the tile of each building, the rally point of each unit and
    /// the buildings that flew. The steps come from that player's replay, and may have been changed since: each
    /// takes its position from the nearest order of the same thing. The file has to say which map they are for
    /// ([`BoFile::set_tile_map`]).
    pub fn set_positions(&mut self, player: &PlayerBuild) {
        self.flights.clone_from(&player.flights);
        let mut used = vec![false; player.events.len()];
        for step in &mut self.steps {
            let near = |e: &Event| e.frame.abs_diff(step.frame);
            let same = |(i, e): &(usize, &Event)| !used[*i] && e.item == step.item && near(e) <= SAME_ORDER_FRAMES;
            // An order with the same outcome first: a placement repeated is not the one that was built.
            let best = player.events.iter().enumerate().filter(same).min_by_key(|(_, e)| (e.status != step.status, near(e)));
            if let Some((i, event)) = best {
                used[i] = true;
                step.tile = event.tile;
                step.rally = event.rally;
            }
        }
    }

    /// The build orders of two players of a replay in one file: `player`'s
    /// own, and `other`'s as its opponent.
    pub fn from_replay_both(bo: &BuildOrder, player: usize, other: usize, replay: &str) -> BoFile {
        let mut f = BoFile::from_replay(bo, player, replay);
        let o = BoFile::from_replay(bo, other, replay);
        let (pa, pb) = (&bo.players[player].player, &bo.players[other].player);
        f.title = default_name(&format!("{} vs {}", pa.name.trim(), pb.name.trim()), &bo.header.map_name);
        f.matchup = format!("{}v{}", pa.race.letter(), pb.race.letter());
        let mut side = BoFile::new_player(&o.player, o.race.unwrap_or(pb.race), o.color.unwrap_or(1));
        side.color = o.color;
        side.steps = o.steps;
        f.opponent = Some(Box::new(side));
        f
    }
}
