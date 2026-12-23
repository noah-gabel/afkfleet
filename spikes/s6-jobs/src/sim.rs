//! The world and the arbiter together, moved on by hand.

use crate::arbiter::{Arbiter, Rules};
use crate::scripts::Spec;
use crate::world::World;
use crate::{Ms, clock};

pub struct Sim {
    pub world: World,
    pub arbiter: Arbiter,
}

impl Sim {
    /// A bot that has just joined with `specs`, the main job first.
    #[must_use]
    pub fn new(specs: Vec<Spec>, rules: Rules) -> Self {
        let mut sim = Self {
            world: World::new(),
            arbiter: Arbiter::new(specs, rules),
        };
        sim.settle();
        sim
    }

    /// Lets everything happen that happens at this moment.
    pub fn settle(&mut self) {
        self.arbiter.settle(&mut self.world);
    }

    /// Moves on to the next moment at which something happens, `end` at the latest.
    fn step(&mut self, end: Ms) {
        let now = self.world.now;
        let arbiter = self.arbiter.next(now);
        let next = arbiter.unwrap_or(Ms::MAX).min(self.world.next()).min(end);
        self.world.move_to(next);
        self.settle();
    }

    /// Runs until `end`.
    pub fn run_to(&mut self, end: Ms) {
        while self.world.now < end {
            self.step(end);
        }
    }

    /// Runs for `length`.
    pub fn run_for(&mut self, length: Ms) {
        self.run_to(self.world.now + length);
    }

    /// Runs until `happened`, and panics if that takes longer than `patience`.
    pub fn run_until(&mut self, what: &str, patience: Ms, happened: impl Fn(&Self) -> bool) {
        let end = self.world.now + patience;
        while !happened(self) {
            assert!(
                self.world.now < end,
                "waited until {} for this, and it never came: {what}",
                clock(end),
            );
            self.step(end);
        }
    }
}
