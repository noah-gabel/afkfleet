//! What a run leaves behind: who had what and when, and what happened, in words a person who
//! doesn't write code can read.

use crate::Ms;

/// What someone has of the bot.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Needs {
    /// Keys, mouse, look, hotbar and screen.
    pub body: bool,
    /// Sending a command and waiting for its reply.
    pub chat: bool,
}

impl Needs {
    pub const NONE: Self = Self {
        body: false,
        chat: false,
    };
    pub const ALL: Self = Self {
        body: true,
        chat: true,
    };
    pub const BODY: Self = Self {
        body: true,
        chat: false,
    };
    pub const CHAT: Self = Self {
        body: false,
        chat: true,
    };

    /// Whether the two want something in common.
    #[must_use]
    pub const fn meets(self, other: Self) -> bool {
        (self.body && other.body) || (self.chat && other.chat)
    }

    #[must_use]
    pub const fn with(self, other: Self) -> Self {
        Self {
            body: self.body || other.body,
            chat: self.chat || other.chat,
        }
    }

    #[must_use]
    pub const fn name(self) -> &'static str {
        match (self.body, self.chat) {
            (true, true) => "both",
            (true, false) => "body",
            (false, true) => "chat",
            (false, false) => "none",
        }
    }
}

/// A stretch of time in which `lane` had `needs` of the bot.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Span {
    pub lane: usize,
    pub needs: Needs,
    pub from: Ms,
    pub to: Ms,
}

/// What kind of thing happened.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Kind {
    Asked,
    Refused,
    Started,
    Finished,
    Failed,
    Stopped,
    Cut,
    Paused,
    Resumed,
    Command,
    Reply,
    ScreenOpened,
    ScreenClosed,
    Kick,
    Death,
    Back,
    Person,
    Note,
    Problem,
}

impl Kind {
    pub const ALL: [Self; 19] = [
        Self::Asked,
        Self::Refused,
        Self::Started,
        Self::Finished,
        Self::Failed,
        Self::Stopped,
        Self::Cut,
        Self::Paused,
        Self::Resumed,
        Self::Command,
        Self::Reply,
        Self::ScreenOpened,
        Self::ScreenClosed,
        Self::Kick,
        Self::Death,
        Self::Back,
        Self::Person,
        Self::Note,
        Self::Problem,
    ];

    /// Its name in the page's data.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Asked => "asked",
            Self::Refused => "refused",
            Self::Started => "started",
            Self::Finished => "finished",
            Self::Failed => "failed",
            Self::Stopped => "stopped",
            Self::Cut => "cut",
            Self::Paused => "paused",
            Self::Resumed => "resumed",
            Self::Command => "command",
            Self::Reply => "reply",
            Self::ScreenOpened => "opened",
            Self::ScreenClosed => "closed",
            Self::Kick => "kick",
            Self::Death => "death",
            Self::Back => "back",
            Self::Person => "person",
            Self::Note => "note",
            Self::Problem => "problem",
        }
    }
}

/// Something that happened.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mark {
    pub lane: usize,
    pub at: Ms,
    pub kind: Kind,
    pub text: String,
}

/// A whole run's trace.
#[derive(Debug, Clone, Default)]
pub struct Trace {
    /// The lanes' names, in order; the person's is the last.
    pub lanes: Vec<String>,
    pub spans: Vec<Span>,
    pub marks: Vec<Mark>,
    /// When the farm's button was really down.
    pub button: Vec<(Ms, Ms)>,
    open: Vec<Span>,
}

impl Trace {
    #[must_use]
    pub fn new(lanes: Vec<String>) -> Self {
        Self {
            lanes,
            ..Self::default()
        }
    }

    /// `lane` has `needs` from `now`.
    pub fn takes(&mut self, lane: usize, needs: Needs, now: Ms) {
        self.open.push(Span {
            lane,
            needs,
            from: now,
            to: now,
        });
    }

    /// `lane` gave back what it had.
    pub fn gives_back(&mut self, lane: usize, now: Ms) {
        let mut ended = self
            .open
            .extract_if(.., |span| span.lane == lane)
            .collect::<Vec<_>>();
        for span in &mut ended {
            span.to = now;
        }
        self.spans.append(&mut ended);
    }

    pub fn mark(&mut self, lane: usize, at: Ms, kind: Kind, text: impl Into<String>) {
        self.marks.push(Mark {
            lane,
            at,
            kind,
            text: text.into(),
        });
    }

    /// The farm's button is down, or isn't, at `now`.
    pub fn button(&mut self, down: bool, now: Ms) {
        match self.button.last_mut() {
            Some((from, to)) if *to == Ms::MAX => {
                if !down {
                    *to = now;
                    if *from == now {
                        self.button.pop();
                    }
                }
            }
            _ if down => self.button.push((now, Ms::MAX)),
            _ => {}
        }
    }

    /// The run is over.
    pub fn close(&mut self, now: Ms) {
        for lane in 0..self.lanes.len() {
            self.gives_back(lane, now);
        }
        self.button(false, now);
        self.spans.sort_by_key(|span| (span.from, span.lane));
    }

    /// Two spans that had the same thing at the same time: there must be none. This reads only
    /// the trace, so it doesn't trust the arbiter.
    #[must_use]
    pub fn overlaps(&self) -> Vec<(Span, Span)> {
        let mut found = Vec::new();
        for (index, one) in self.spans.iter().enumerate() {
            for other in &self.spans[index + 1..] {
                if one.needs.meets(other.needs) && one.from < other.to && other.from < one.to {
                    found.push((*one, *other));
                }
            }
        }
        found
    }

    /// The texts of `lane`'s marks of `kind`.
    #[must_use]
    pub fn said(&self, lane: usize, kind: Kind) -> Vec<&str> {
        self.marks
            .iter()
            .filter(|mark| mark.lane == lane && mark.kind == kind)
            .map(|mark| mark.text.as_str())
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The nine cases lean on this check, so it's checked itself.
    #[test]
    fn two_spans_overlap_only_with_something_in_common_at_the_same_time() {
        let overlaps = |one: (Needs, Ms, Ms), other: (Needs, Ms, Ms)| {
            let mut trace = Trace::new(vec!["One".to_owned(), "Other".to_owned()]);
            for (lane, (needs, from, to)) in [one, other].into_iter().enumerate() {
                trace.takes(lane, needs, from);
                trace.gives_back(lane, to);
            }
            !trace.overlaps().is_empty()
        };
        assert!(overlaps((Needs::ALL, 0, 10), (Needs::CHAT, 9, 20)));
        assert!(overlaps((Needs::BODY, 5, 6), (Needs::BODY, 0, 10)));
        assert!(!overlaps((Needs::BODY, 0, 10), (Needs::CHAT, 0, 10)));
        assert!(!overlaps((Needs::ALL, 0, 10), (Needs::ALL, 10, 20)));
    }
}
