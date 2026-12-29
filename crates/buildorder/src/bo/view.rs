//! A build order file as the viewer shows it: the same type a replay gives.

use replay::build_order::{BuildOrder, Event, Item, PlayerBuild};
use replay::container::Format;
use replay::data;
use replay::header::{Header, Player, Race, game_type, player_type};

use super::names::source_of;
use super::{BoFile, Step, build_time, color_from_name, variation_title};

/// Replay engine number of Brood War.
const ENGINE_BROOD_WAR: u8 = 1;
/// Game speed "Fastest".
const SPEED_FASTEST: u8 = 6;

impl BoFile {
    /// The build order as the viewer shows it with a variation open: the main
    /// line next to the variation's whole line (and nothing else).
    pub fn to_build_order_with(&self, variation: Option<&str>, lookup: &dyn Fn(&str) -> Option<BoFile>, word: &str) -> BuildOrder {
        let mine = self.color.unwrap_or(1);
        // A reference line's colour: chosen in the file, or apart from ours.
        let theirs = self.values("reference-color").find_map(|v| color_from_name(&v)).unwrap_or(u32::from(mine == 0));
        // The opponent's line shown on the left: read from the database by
        // its id, or written in the file; never edited here.
        let reference = |file: Option<BoFile>, steps: &[Step], name: &str, slot: u8| -> Option<PlayerBuild> {
            let mut r = match file {
                Some(f) => f,
                None if !steps.is_empty() => BoFile { race: Some(self.opponent_race()), steps: steps.to_vec(), ..Default::default() },
                None => return None,
            };
            r.opponent = None;
            r.color = Some(theirs);
            if r.race.is_none() {
                r.race = Some(self.opponent_race());
            }
            r.recompute_supply();
            let name = if name.is_empty() { r.title.clone() } else { name.to_owned() };
            let mut p = r.player_build(slot, &name);
            p.reference = true;
            Some(p)
        };
        let Some(v) = variation.and_then(|id| self.variation(id)) else {
            let mut bo = self.to_build_order();
            if self.opponent.is_none()
                && let Some(id) = self.values("main-vs").next()
                && let Some(p) = reference(lookup(&id), &[], "", 1)
            {
                bo.header.players.push(p.player.clone());
                bo.players.push(p);
            }
            return bo;
        };
        let mut side = BoFile::new_player(&variation_title(word, v), self.race(), mine);
        side.steps = self.line(Some(&v.id));
        side.recompute_supply();
        let them = if v.opponent_id.is_empty() { None } else { lookup(&v.opponent_id) };
        let name = if them.is_some() { String::new() } else { v.name.trim_start_matches("vs ").to_owned() };
        let mut left = reference(them, &v.opponent_steps, &name, 0);
        if left.is_none() {
            // No opponent line written: the main line, for comparison.
            let mut main = self.clone();
            main.variations.clear();
            main.opponent = None;
            left = reference(Some(main), &[], &self.title, 0);
        }
        let mut line = side.player_build(u8::from(left.is_some()), &variation_title(word, v));
        line.shared = self.shared_steps(&v.id);
        let mut bo = side.to_build_order();
        bo.players = match left {
            Some(r) => vec![r, line],
            None => vec![line],
        };
        bo.header.players = bo.players.iter().map(|p| p.player.clone()).collect();
        bo
    }

    /// The build order as a one-player game, for the viewer.
    pub fn to_build_order(&self) -> BuildOrder {
        let mut players = vec![self.player_build(0, if self.player.is_empty() { &self.title } else { &self.player })];
        if let Some(o) = &self.opponent {
            players.push(o.player_build(1, &o.player));
        }
        let last = players.iter().flat_map(|p| p.events.iter().map(|e| e.done_frame)).max().unwrap_or(0);
        let header = Header {
            engine: ENGINE_BROOD_WAR,
            frames: if self.length > 0 { self.length } else { last },
            start_time: 0,
            title: self.title.clone(),
            map_width: 0,
            map_height: 0,
            speed: SPEED_FASTEST,
            game_type: game_type::ONE_ON_ONE,
            sub_type: 0,
            host: String::new(),
            map_name: self.map.clone(),
            players: players.iter().map(|p| p.player.clone()).collect(),
        };
        BuildOrder { format: Format::Scr121, header, players, skipped_blocks: 0, truncated: false }
    }

    /// This side's steps as the viewer's events of one player.
    pub(super) fn player_build(&self, slot: u8, name: &str) -> PlayerBuild {
        let race = self.race();
        let worker = data::worker(race);
        let mut last_worker_done: Option<u32> = None;
        let events: Vec<Event> = self
            .steps
            .iter()
            .map(|s| {
                // A worker that starts right after the previous one was queued
                // when half of that one's time remained.
                let mut order_frame = s.frame;
                if s.item == Item::Unit(worker) && race != Race::Zerg {
                    let half = build_time(s.item, 0) / 2;
                    if let Some(done) = last_worker_done
                        && s.frame <= done + data::NEXT_IN_QUEUE_FRAMES + 2
                    {
                        order_frame = s.frame.saturating_sub(half);
                    }
                    last_worker_done = Some(s.frame + build_time(s.item, 0));
                }
                (s, order_frame)
            })
            .map(|(s, order_frame)| Event {
                order_frame,
                done_frame: s.frame + build_time(s.item, s.level),
                level: s.level,
                supply_x2: s.supply_x2,
                supply_cap_x2: s.cap_x2,
                status: s.status,
                end_frame: s.end_frame,
                note: s.note.clone(),
                tile: s.tile,
                rally: s.rally,
                ..Event::new(s.frame, s.item, source_of(s.item, race))
            })
            .collect();
        let player = Player {
            slot_index: slot,
            slot_id: u16::from(slot),
            id: slot,
            kind: player_type::HUMAN,
            race,
            team: 1 + slot,
            name: name.to_owned(),
            color: self.color,
        };
        PlayerBuild { player, events, flights: self.flights.clone(), left_frame: None, shared: 0, reference: false }
    }
}
