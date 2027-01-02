//! `[live_view]`: how many watch the bots' live views at once (Plan.md P18.9;
//! ADR-0081, W4).
//!
//! What the views hold in memory grows with both: 36 MB at the worst with the
//! defaults (`app::live_view` says how that adds up).

use fleet_api_types::live_view::LIVE_VIEW_MAX_VIEWERS;

use super::Bounds;

/// `[live_view]`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LiveViewConfig {
    max_bots: u32,
    max_viewers: u32,
}

impl LiveViewConfig {
    /// `max_bots`: 1 to 64. Default 16.
    pub const MAX_BOTS: Bounds = Bounds { min: 1, max: 64 };
    /// `max_viewers`: 1 to 128. Default 32.
    pub const MAX_VIEWERS: Bounds = Bounds { min: 1, max: 128 };

    /// At most `max_bots` bots watched at once, by `max_viewers` people
    /// together; `None` for a number out of its range.
    #[must_use]
    pub const fn try_new(max_bots: u32, max_viewers: u32) -> Option<Self> {
        if Self::MAX_BOTS.contains(max_bots) && Self::MAX_VIEWERS.contains(max_viewers) {
            Some(Self {
                max_bots,
                max_viewers,
            })
        } else {
            None
        }
    }

    /// How many bots are watched at once at most.
    #[must_use]
    pub fn max_bots(&self) -> usize {
        usize::try_from(self.max_bots).unwrap_or(usize::MAX)
    }

    /// How many people watch at once at most, over all bots. One bot has
    /// [`LIVE_VIEW_MAX_VIEWERS`] at most, whatever this says.
    #[must_use]
    pub fn max_viewers(&self) -> usize {
        usize::try_from(self.max_viewers).unwrap_or(usize::MAX)
    }
}

impl Default for LiveViewConfig {
    /// 16 bots and 32 viewers.
    fn default() -> Self {
        Self {
            max_bots: 16,
            max_viewers: 32,
        }
    }
}

// One bot's viewers alone are never more than the server takes by default.
const _: () = assert!(LIVE_VIEW_MAX_VIEWERS <= 32);

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;

    #[rstest]
    #[case::the_fewest(1, 1, true)]
    #[case::the_most(64, 128, true)]
    #[case::no_bot(0, 32, false)]
    #[case::too_many_bots(65, 32, false)]
    #[case::no_viewer(16, 0, false)]
    #[case::too_many_viewers(16, 129, false)]
    fn each_number_has_its_range(#[case] bots: u32, #[case] viewers: u32, #[case] taken: bool) {
        let config = LiveViewConfig::try_new(bots, viewers);

        assert_eq!(config.is_some(), taken);
        if let Some(config) = config {
            assert_eq!(config.max_bots(), usize::try_from(bots).unwrap());
            assert_eq!(config.max_viewers(), usize::try_from(viewers).unwrap());
        }
    }

    #[test]
    fn the_defaults_are_16_bots_and_32_viewers() {
        assert_eq!(
            LiveViewConfig::try_new(16, 32),
            Some(LiveViewConfig::default())
        );
    }
}
