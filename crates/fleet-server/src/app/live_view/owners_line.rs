//! "sam is watching": who watches a bot, told to the owner of its account
//! alone ([`OwnersLine`]; ADR-0081, W7).
//!
//! **The names are made where they're told,** from the rights the teller has
//! just judged on, and go no other way: the bus says only that a bot's watchers
//! changed. So a name is told of somebody who exists, is enabled and may watch
//! the bot then. It's told to whoever owns the bot then, on a session that has
//! the bot's page open, and never about themselves, on whichever of their
//! sessions they watch.

use fleet_api_types::live_view::LIVE_VIEW_MAX_VIEWERS;
use fleet_core::authz::Actor;
use fleet_core::id::{BotId, SessionId};
use fleet_core::value::Username;

use super::LiveViewService;
use crate::app::events::Rights;
use crate::app::live_facts::{LiveFactsService, Page};

/// What one of the live events' sockets owes its viewer of this.
#[derive(Debug)]
pub struct OwnersLine {
    views: LiveViewService,
    facts: LiveFactsService,
    viewer: Actor,
    session: SessionId,
    /// The watchers of the bot whose page is open changed, or may have.
    heard: bool,
    /// What this socket told last, and on which page.
    told: Option<(Page, Vec<Username>)>,
    /// The commit count of the rights it was last judged on.
    judged: u64,
}

impl OwnersLine {
    /// Nothing told yet on a socket of `viewer`'s `session`.
    #[must_use]
    pub const fn new(
        views: LiveViewService,
        facts: LiveFactsService,
        viewer: Actor,
        session: SessionId,
    ) -> Self {
        Self {
            views,
            facts,
            viewer,
            session,
            heard: false,
            told: None,
            judged: 0,
        }
    }

    /// `bot`'s watchers changed.
    pub fn heard(&mut self, bot: BotId) {
        let page = self.facts.page_of(self.session);
        self.heard |= page.is_some_and(|page| page.bot == bot);
    }

    /// Something may have been missed.
    pub const fn missed(&mut self) {
        self.heard = true;
    }

    /// Whether [`next`](Self::next) may have something to tell once `commits`
    /// commits are counted: the watchers changed, or a name that was told may
    /// not hold any more.
    #[must_use]
    pub fn is_due(&self, commits: u64) -> bool {
        self.heard || (self.names_somebody() && self.judged < commits)
    }

    fn names_somebody(&self) -> bool {
        self.told
            .as_ref()
            .is_some_and(|(_, names)| !names.is_empty())
    }

    /// Owes nothing more: its viewer isn't who they were.
    pub fn mute(&mut self) {
        self.heard = false;
        self.told = None;
    }

    /// Who watches the bot whose page is open, judged on `rights`, if that
    /// isn't what was told last. An empty list says that nobody does, or nobody
    /// the viewer is told of.
    pub fn next(&mut self, rights: &Rights) -> Option<(BotId, Vec<Username>)> {
        let heard = core::mem::take(&mut self.heard);
        let judged = core::mem::replace(&mut self.judged, rights.at());
        if !heard && (judged == rights.at() || !self.names_somebody()) {
            return None;
        }
        let told = self.told.take();
        let page = self.facts.page_of(self.session);
        let (before, told) = told.unzip();
        if let (Some(before), Some(names)) = (before, &told)
            && page.map(|page| page.bot) != Some(before.bot)
            && !names.is_empty()
        {
            // That page is closed, or its viewer lost the bot. What was told of
            // it ends there, and the page that's open now comes next.
            self.heard = heard;
            return Some((before.bot, Vec::new()));
        }
        let page = page?;
        let bot = page.bot;
        // A page that was opened again was answered anew who watches: what was
        // told on the one before says nothing about it.
        let told = told.filter(|_| before == Some(page));
        let names = self.views.named_to(&self.viewer, bot, rights);
        // Whoever doesn't own the bot is told nothing, not even that there's
        // nothing. One who did, and read a name, reads that it's gone.
        let news = match (&names, &told) {
            (Some(names), Some(told)) => names != told,
            (Some(_), None) => true,
            (None, told) => told.as_ref().is_some_and(|told| !told.is_empty()),
        };
        let owns = names.is_some();
        let names = names.unwrap_or_default();
        self.told = owns.then(|| (page, names.clone()));
        news.then_some((bot, names))
    }
}

impl LiveViewService {
    /// The usernames of who watches `bot`, by their names, as its owner reads
    /// them: nothing for anybody who doesn't own it by `rights`.
    #[must_use]
    pub fn named_to(&self, viewer: &Actor, bot: BotId, rights: &Rights) -> Option<Vec<Username>> {
        if rights.owner(bot) != Some(viewer.id) {
            return None;
        }
        let mut names: Vec<Username> = self
            .watchers(bot)
            .into_iter()
            .filter(|user| *user != viewer.id)
            .filter_map(|user| rights.names_watcher(user, bot).cloned())
            .take(LIVE_VIEW_MAX_VIEWERS)
            .collect();
        names.sort_unstable_by(|a, b| a.as_str().cmp(b.as_str()));
        Some(names)
    }
}
