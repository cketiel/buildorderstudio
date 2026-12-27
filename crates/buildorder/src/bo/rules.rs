//! Moves steps in time: by hand, pushing what depends on them, or to where
//! the game's rules allow them.

use replay::build_order::Item;
use replay::tech;

use super::{BoFile, Step};

/// A step that changed its moment.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StepMove {
    /// The step's item.
    pub item: Item,
    /// Its upgrade level (0 for everything else).
    pub level: u8,
    /// Frame it was at.
    pub from: u32,
    /// Frame it is at now.
    pub to: u32,
}

impl StepMove {
    /// Frames the step was put back.
    pub fn delay(&self) -> u32 {
        self.to.saturating_sub(self.from)
    }
}

/// The steps moved in a variation and in its opponent's line.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VariationMoves {
    /// Moves of the variation's own steps.
    pub own: Vec<StepMove>,
    /// Moves of the opponent's steps.
    pub opponent: Vec<StepMove>,
}

impl BoFile {
    /// Puts a step where its frame belongs (after the steps of the same frame)
    /// and returns its index.
    pub fn insert_step(&mut self, step: Step) -> usize {
        let i = self.steps.partition_point(|s| s.frame <= step.frame);
        self.steps.insert(i, step);
        i
    }

    /// Changes the frame of a step, keeping the steps in time order. Returns
    /// the step's new index.
    pub fn move_step(&mut self, i: usize, frame: u32) -> usize {
        let mut step = self.steps.remove(i);
        step.frame = frame;
        self.insert_step(step)
    }

    /// Moves a step later and pushes back, by the same amount, what depends
    /// on it: a unit of the building, the next unit of the same building,
    /// whatever needs it finished, and what depends on those in turn. Each
    /// pushed step keeps its distance to what holds it back. Moving a step
    /// earlier pushes nothing (it is moved alone). Returns the step's new
    /// index and the steps pushed, in time order.
    pub fn move_step_pushing(&mut self, i: usize, frame: u32) -> (usize, Vec<StepMove>) {
        let Some(old_frame) = self.steps.get(i).map(|s| s.frame) else { return (i, Vec::new()) };
        if frame <= old_frame {
            return (self.move_step(i, frame), Vec::new());
        }
        let race = self.race();
        let original: Vec<u32> = self.steps.iter().map(|s| s.frame).collect();
        let before = tech::bounds(race, &self.player_build(0, "").events);
        self.steps[i].frame = frame;
        for _ in 0..self.steps.len().max(1) {
            let now = tech::bounds(race, &self.player_build(0, "").events);
            let mut changed = false;
            for j in 0..self.steps.len() {
                if j == i {
                    continue;
                }
                let (Some(o), Some(n)) = (before[j], now[j]) else { continue };
                if n.at <= o.at {
                    continue;
                }
                // Same distance to what holds it back as before.
                let target = (n.at + original[j]).saturating_sub(o.at);
                if target > self.steps[j].frame {
                    self.steps[j].frame = target;
                    changed = true;
                }
            }
            if !changed {
                break;
            }
        }
        let pushed: Vec<usize> = (0..self.steps.len()).filter(|&j| j != i && self.steps[j].frame != original[j]).collect();
        // Back in time order; a moved step goes after those of its frame.
        let mut idx: Vec<usize> = (0..self.steps.len()).collect();
        idx.sort_by_key(|&k| (self.steps[k].frame, k == i || pushed.contains(&k), k));
        let new_i = idx.iter().position(|&k| k == i).unwrap_or(i);
        let mut list: Vec<StepMove> = pushed
            .iter()
            .map(|&j| {
                let step = &self.steps[j];
                StepMove { item: step.item, level: step.level, from: original[j], to: step.frame }
            })
            .collect();
        list.sort_by_key(|m| m.to);
        let mut steps: Vec<Option<Step>> = std::mem::take(&mut self.steps).into_iter().map(Some).collect();
        self.steps = idx.iter().filter_map(|&k| steps[k].take()).collect();
        (new_i, list)
    }

    /// Moves every step that breaks a game rule (too early for what it needs,
    /// a busy building, no larva) to the first frame the rules allow. Works
    /// in time order from step `from` (earlier steps are left alone); a later
    /// step moves only if it then breaks a rule itself, and only by what it
    /// lacks. Returns each step moved.
    pub fn fix_rules(&mut self, from: usize) -> Vec<StepMove> {
        let race = self.race();
        let mut moved: Vec<StepMove> = Vec::new();
        for _ in 0..=(self.steps.len() * 4) {
            let ev = self.player_build(0, "").events;
            let bounds = tech::bounds(race, &ev);
            let Some((i, lack)) = (from..self.steps.len())
                .find_map(|k| bounds.get(k).copied().flatten().map(|b| (k, b.early(ev[k].frame))).filter(|x| x.1 > 0))
            else {
                break;
            };
            let old = self.steps[i].frame;
            let (item, level) = (self.steps[i].item, self.steps[i].level);
            let mut step = self.steps.remove(i);
            step.frame = old + lack;
            let at = from + self.steps[from..].partition_point(|s| s.frame <= step.frame);
            self.steps.insert(at, step);
            match moved.iter_mut().find(|m| m.item == item && m.level == level && m.to == old) {
                Some(m) => m.to = old + lack,
                None => moved.push(StepMove { item, level, from: old, to: old + lack }),
            }
        }
        self.recompute_supply();
        moved
    }

    /// `fix_rules` on a variation's own steps, and on its opponent's steps.
    /// `None` if there is no such variation.
    pub fn fix_variation_rules(&mut self, id: &str) -> Option<VariationMoves> {
        let shared = self.shared_steps(id);
        let mut view = self.variation_view(id)?;
        let own = view.fix_rules(shared);
        let line = view.steps;
        if !self.set_variation_line(id, &line) {
            return None;
        }
        let other = self.opponent_race();
        let v = self.variations.iter_mut().find(|v| v.id == id)?;
        let mut opp = BoFile { race: Some(other), steps: v.opponent_steps.clone(), ..Default::default() };
        let opponent = opp.fix_rules(0);
        v.opponent_steps = opp.steps;
        Some(VariationMoves { own, opponent })
    }
}
