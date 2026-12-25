//! Which animals are near enough to a place to be heard, if they had a voice.

use super::species::ALL;
use super::{all, Animals, Sky};
use crate::creature::Creature;

impl Animals {
    /// The animals within `reach` metres of a point at `time`, where they are drawn: not those that lie up out of
    /// sight, by the hour, the tide or the weather.
    pub fn within_earshot(
        &self,
        east: f64,
        north: f64,
        reach: f64,
        time: f64,
        ground: impl Fn(f64, f64) -> f64,
        sky: Sky,
    ) -> Vec<Creature> {
        let made = self.made();
        let reactions = &self.noticed().reactions;
        let mut near = Vec::new();
        for herd in all(&made, &self.placed) {
            let off = (herd.origin.0 - east).hypot(herd.origin.1 - north);
            if off > f64::from(reactions.reach(herd)) + reach {
                continue;
            }
            for (index, member) in herd.members.iter().enumerate() {
                let (state, present) = reactions.state(herd, index, time, sky);
                // in the air it is the same one, higher up
                let aloft = reactions.aloft(herd, index, time);
                let present = aloft.map_or(present, |up| present.max(up.moment.flying.seen as f32));
                if present > 0.5 && (state.east - east).hypot(state.north - north) <= reach {
                    near.push(Creature {
                        species: ALL[member.species].name,
                        name: herd.seed.wrapping_add(index as u64),
                        east: state.east,
                        north: state.north,
                        height: aloft.map_or(0.0, |up| up.over(ground(state.east, state.north))),
                    });
                }
            }
        }
        near
    }
}
