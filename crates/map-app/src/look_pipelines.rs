//! The versions of a shader's pipelines that have only some of its looks (`looks.rs`), built as they are asked for on a
//! thread of their own: one takes the GPU's compiler about a third of a second, which a frame does not have. Until one
//! is built what asked for it is drawn with another that has its looks and more; the whole shader is always there.

use std::sync::mpsc::{channel, Receiver, Sender};

use crate::looks::{self, Looks};

pub struct LookPipelines<P> {
    /// The looks of each version and its pipelines, the whole shader's first.
    held: Vec<(Looks, P)>,
    /// The looks of the versions there can be.
    mixes: Vec<Looks>,
    /// Those that were asked for, built or on their way.
    asked: Vec<Looks>,
    to_build: Sender<Looks>,
    built: Receiver<(Looks, P)>,
}

impl<P: Send + 'static> LookPipelines<P> {
    /// `build` makes the pipelines of the looks it is given: all of them, and each of `mixes` once something needs it.
    pub fn new(mixes: &[Looks], build: impl Fn(Looks) -> P + Send + 'static) -> LookPipelines<P> {
        let whole = build(looks::ALL);
        let (to_build, orders) = channel();
        let (finished, built) = channel();
        // it ends when `to_build` is dropped
        std::thread::spawn(move || {
            for looks in orders {
                if finished.send((looks, build(looks))).is_err() {
                    return;
                }
            }
        });
        LookPipelines {
            held: vec![(looks::ALL, whole)],
            mixes: mixes.to_vec(),
            asked: Vec::new(),
            to_build,
            built,
        }
    }

    /// Has the version for what has `wanted` built, if there is to be one and it was not asked for before.
    pub fn ask(&mut self, wanted: Looks) {
        let Some(mix) = looks::best(self.mixes.iter().copied(), wanted) else {
            return;
        };
        let looks = self.mixes[mix];
        if !self.asked.contains(&looks) {
            self.asked.push(looks);
            // (a thread that is gone leaves the whole shader, which draws the same)
            let _ = self.to_build.send(looks);
        }
    }

    /// Another text of the shader in place of this one, with the same versions of it.
    pub fn replace(&mut self, other: LookPipelines<P>) {
        let asked = std::mem::take(&mut self.asked);
        *self = other;
        for looks in asked {
            self.ask(looks);
        }
    }

    /// Takes in what was built since the last time.
    pub fn take_built(&mut self) {
        self.held.extend(self.built.try_iter());
    }

    /// Waits until everything asked for is built: for a picture or a measurement, not a frame.
    pub fn finish(&mut self) {
        while self.held.len() <= self.asked.len() {
            match self.built.recv() {
                Ok(version) => self.held.push(version),
                Err(_) => return,
            }
        }
    }

    /// The version to draw what has `wanted` with.
    pub fn best(&self, wanted: Looks) -> &P {
        let place = looks::best(self.held.iter().map(|(looks, _)| *looks), wanted).unwrap_or(0);
        &self.held[place].1
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_asked_is_built_once_and_until_then_the_whole_shader_is_used() {
        let mut versions = LookPipelines::new(&[0b1, 0b11, 0b111], |looks| looks);
        assert_eq!(*versions.best(0b1), looks::ALL);
        versions.ask(0b1);
        versions.ask(0b1);
        versions.ask(0b10);
        // (none of the mixes has it)
        versions.ask(0b1000);
        versions.finish();
        assert_eq!(versions.held.len(), 3);
        assert_eq!(*versions.best(0b1), 0b1);
        assert_eq!(*versions.best(0b10), 0b11);
        assert_eq!(*versions.best(0b100), looks::ALL);
    }

    #[test]
    fn a_replaced_shader_has_the_same_versions() {
        let mut versions = LookPipelines::new(&[0b1, 0b11], |looks| (1, looks));
        versions.ask(0b1);
        versions.replace(LookPipelines::new(&[0b1, 0b11], |looks| (2, looks)));
        versions.finish();
        assert_eq!(*versions.best(0b1), (2, 0b1));
        assert_eq!(*versions.best(0b10), (2, looks::ALL));
    }
}
