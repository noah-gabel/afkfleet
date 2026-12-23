//! The bot's one limiter, shared by scripts whose clocks may differ.
//!
//! fleet-core's [`ActionLimiter`] belongs to the bot: no hand-over gets around a minimum. A
//! script whose timers were moved by its pauses is modelled here with a clock that stood still
//! meanwhile (the engine has no call that moves timers), so the limiter is handed to it in its
//! own time. **The real change wouldn't need this module:** it moves the timers, not the clock.

use core::time::Duration;

use fleet_core::script::{ActionLimiter, Input, Key, Limited, MouseButton};

use crate::{Ms, at};

/// When each kind of action last happened, in the run's own time.
#[derive(Debug, Clone, Default)]
pub struct BotLimiter {
    last: Vec<(Limited, Ms, Duration)>,
}

/// Every kind the limiter knows.
fn kinds() -> impl Iterator<Item = Limited> {
    Key::ALL.into_iter().map(Limited::Key).chain([
        Limited::LeftButton,
        Limited::RightTap,
        Limited::RightHold,
        Limited::LookAt,
        Limited::LookTurn,
        Limited::Hotbar,
        Limited::Mount,
        Limited::Dismount,
        Limited::PlainChat,
        Limited::Click,
    ])
}

impl BotLimiter {
    /// The limiter as a script sees it whose clock is `behind` the run's.
    #[must_use]
    pub fn seen(&self, behind: Ms) -> ActionLimiter {
        let mut limiter = ActionLimiter::new();
        for (kind, when, wait) in &self.last {
            let _ = limiter.try_act_waiting(*kind, at(when - behind), *wait);
        }
        limiter
    }

    /// Takes over what a script did with [`seen`](Self::seen) at `now`.
    pub fn learn(&mut self, after: &ActionLimiter, behind: Ms, now: Ms) {
        for kind in kinds() {
            let before = self.wait(kind, now);
            let Err(too_soon) = after.check(kind, at(now - behind)) else {
                continue;
            };
            if too_soon.wait > before {
                self.last.retain(|(known, _, _)| *known != kind);
                self.last.push((kind, now, too_soon.wait));
            }
        }
    }

    /// The arbiter itself does something of `kind` at `now`.
    pub fn act(&mut self, kind: Limited, now: Ms) {
        self.last.retain(|(known, _, _)| *known != kind);
        self.last.push((kind, now, kind.minimum()));
    }

    /// How long an action of `kind` still has to wait at `now`.
    fn wait(&self, kind: Limited, now: Ms) -> Duration {
        match self.seen(0).check(kind, at(now)) {
            Ok(()) => Duration::ZERO,
            Err(too_soon) => too_soon.wait,
        }
    }

    /// When the hands are free of every limit: a press, a look or a hotbar slot is taken from
    /// then on. Chat's own minimum isn't the hands'.
    #[must_use]
    pub fn hands_free_at(&self, now: Ms) -> Ms {
        let wait = kinds()
            .filter(|kind| *kind != Limited::PlainChat)
            .map(|kind| self.wait(kind, now))
            .max()
            .unwrap_or_default();
        now + Ms::try_from(wait.as_millis()).unwrap()
    }
}

/// Every input a script can hold down.
pub fn holdable() -> impl Iterator<Item = Input> {
    Key::ALL
        .into_iter()
        .map(Input::Key)
        .chain([
            Input::Mouse(MouseButton::Left),
            Input::Mouse(MouseButton::Right),
        ])
        .filter(|input| input.can_be_held())
}
