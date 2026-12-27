//! The game's random number generator (docs/engine/model/random.md).

/// Linear congruential generator: `state = state × 22695477 + 1`, each draw `(state >> 16) & 0x7FFF`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rng {
    state: u32,
}

impl Rng {
    /// The generator as the game seeds it: the replay header's start time (MDL-RND-005).
    pub fn new(seed: u32) -> Self {
        Rng { state: seed }
    }

    /// Draws a number from 0 to 32767 (MDL-RND-003).
    pub fn draw(&mut self) -> u16 {
        self.state = self.state.wrapping_mul(22_695_477).wrapping_add(1);
        let [_, _, low, high] = self.state.to_le_bytes();
        u16::from_le_bytes([low, high]) & 0x7FFF
    }

    /// A number from `from` to `to`, both included, scaled from one draw.
    pub fn range(&mut self, from: i32, to: i32) -> i32 {
        from + ((i32::from(self.draw()) * (to - from + 1)) >> 15)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Reference traces: seed and generator state after the map was loaded, with the draws in between.
    #[test]
    fn reaches_the_state_after_loading() {
        for (seed, state, draws) in [(1_754_017_668u32, 3_973_870_579u32, 307), (1_795_483_658, 2_468_915_830, 308)] {
            let mut r = Rng::new(seed);
            for _ in 0..draws {
                r.draw();
            }
            assert_eq!(r.state, state);
        }
    }
}
