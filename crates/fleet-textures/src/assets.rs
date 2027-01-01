//! The few files of a jar the live view needs.

use crate::jar::JarIdentity;
use crate::limits::Limits;
use crate::looks;
use crate::pack::{Pack, TooManyStates};
use crate::zip::Files;

/// The folder in the jar that everything kept is in. Kept names leave it out.
const FOLDER: &str = "assets/minecraft/";
/// What's kept from it: which model a block's state has, the models, and
/// their textures. Everything else in a jar is code, sounds and texts.
const KINDS: [(&str, &str); 3] = [
    ("blockstates/", ".json"),
    ("models/block/", ".json"),
    ("textures/block/", ".png"),
];

/// The name a jar's file is kept under, `None` for one that isn't kept.
pub(crate) fn kept_name(name: &str) -> Option<&str> {
    name.strip_prefix(FOLDER).filter(|name| is_kept(name))
}

/// Whether a file of this name, as it's kept, is one that is.
pub(crate) fn is_kept(name: &str) -> bool {
    KINDS
        .iter()
        .any(|(folder, ending)| name.starts_with(folder) && name.ends_with(ending))
}

/// What the live view needs of one client jar, compressed as it was there:
/// under 1 MB.
pub struct Assets {
    identity: JarIdentity,
    files: Files,
}

impl Assets {
    pub(crate) const fn new(identity: JarIdentity, files: Files) -> Self {
        Self { identity, files }
    }

    /// The jar they're from.
    #[must_use]
    pub const fn identity(&self) -> &JarIdentity {
        &self.identity
    }

    pub(crate) const fn files(&self) -> &Files {
        &self.files
    }

    /// How `states` look, each a block state's name as the live view's data
    /// has it: `minecraft:oak_stairs[facing=east,half=bottom]`, with or
    /// without `minecraft:`.
    ///
    /// Every state gets its record, in the order given. One that can't be
    /// drawn from the jar has its outline's colour and the reason
    /// ([`Pack`]), and never costs another state its look. A longer list
    /// that begins with the same states gives them the same pictures at
    /// the same places, so the page may ask again with the states that came
    /// in since and add only what's new.
    ///
    /// It takes about ten milliseconds for a place and a tenth of a second
    /// for every state there is, on one core: call it off the async runtime.
    ///
    /// # Errors
    /// [`TooManyStates`] for more states than Minecraft has.
    pub fn pack<S: AsRef<str>>(&self, states: &[S]) -> Result<Pack, TooManyStates> {
        self.pack_within(states, &Limits::SHIPPED)
    }

    pub(crate) fn pack_within<S: AsRef<str>>(
        &self,
        states: &[S],
        limits: &Limits,
    ) -> Result<Pack, TooManyStates> {
        looks::pack(Some(&self.files), states, limits)
    }
}

impl std::fmt::Debug for Assets {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Assets")
            .field("identity", &self.identity)
            .field("files", &self.files.len())
            .finish_non_exhaustive()
    }
}
