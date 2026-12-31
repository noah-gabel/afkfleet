//! Every bound of this crate in one place.
//!
//! Each one is well above what Minecraft 26.4.1's own jar needs, which is
//! in its comment (measured on 2026-12-31 over all 37,840 block states).
//!
//! # What they add up to
//!
//! With every bound reached at once, one pack takes about 170 MB of memory,
//! worked out from them: 17 for what's parsed and kept, 19 for the
//! compressed files, 27 and 51 for the faces as they're made and as they're
//! written (their list doubles as it grows), 17 for which states look the
//! same, 32 for names and the maps by them, and 7 for the pictures, the
//! states and the one file being parsed. A stored file forged to reach
//! nearly all of them took 126 MB, and the slowest ones a second or so each
//! (release build, memory counted in the allocator, 2026-12-31). The game's
//! own jar takes 41 MB for all its states. The names asked for are the
//! caller's: 34 MB at most.
//!
//! **Whoever raises a bound, or keeps something new, works this out again.**
//! What grows with a file belongs under a bound over the whole pack
//! (`inflated`, `kept`, `turned`, `faces`): one for each file is reached by
//! thousands of files at once.

/// How much is read, kept and made.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Limits {
    /// Files a jar may list (35,199).
    pub(crate) entries: usize,
    /// Files kept from it (5,588).
    pub(crate) files: usize,
    /// The bytes of a kept file's name (80), and of any name or value in a
    /// kept file (61).
    pub(crate) name: usize,
    /// All kept files as the jar holds them, compressed (895,316 bytes).
    pub(crate) packed: usize,
    /// One kept file, inflated (15,010 bytes).
    pub(crate) file: usize,
    /// Everything inflated for one pack: its files, and the pictures in them
    /// (4.4 MB). A picture counts before it's decoded.
    pub(crate) inflated: usize,
    /// The memory that everything parsed for one pack takes up until it's
    /// done, as `kept.rs` counts it (6.2 MB).
    pub(crate) kept: usize,
    /// A picture's width in pixels (64).
    pub(crate) width: u32,
    /// A picture's height in pixels (1,024: an animation, its frames below
    /// one another).
    pub(crate) height: u32,
    /// Models in a chain of parents, the first one counted (5).
    pub(crate) chain: usize,
    /// Names a texture goes through before it's a picture's (3).
    pub(crate) references: usize,
    /// Boxes in one model (22).
    pub(crate) elements: usize,
    /// Variants, or cases, of one block (64).
    pub(crate) choices: usize,
    /// Conditions of one block, over all its variants or cases: each value a
    /// property may have, and each list of conditions (256). They're gone
    /// through for every state.
    pub(crate) conditions: usize,
    /// Models that one state is put together from (9).
    pub(crate) parts: usize,
    /// Models turned for one pack, each way it's turned counted (7,854).
    pub(crate) turned: usize,
    /// Block states in one pack (37,840).
    pub(crate) states: usize,
    /// The bytes of a state's name (174).
    pub(crate) state_name: usize,
    /// The properties in it (7).
    pub(crate) properties: usize,
    /// Faces made for one pack, counted before a model is turned into faces
    /// and again where a state's are written (200,134, all states at once).
    pub(crate) faces: usize,
    /// Pictures in one pack (1,267). Not more than a texture array may
    /// have layers on a PC: Direct3D 11, through which `WebView2` draws,
    /// stops at 2,048.
    pub(crate) pictures: usize,
}

impl Limits {
    /// The bounds the app runs with.
    pub(crate) const SHIPPED: Self = Self {
        entries: 50_000,
        files: 8_192,
        name: 128,
        packed: 8 * 1024 * 1024,
        file: 64 * 1024,
        inflated: 32 * 1024 * 1024,
        kept: 16 * 1024 * 1024,
        width: 128,
        height: 2_048,
        chain: 8,
        references: 8,
        elements: 64,
        choices: 256,
        conditions: 1_024,
        parts: 64,
        turned: 32_768,
        states: 65_536,
        state_name: 512,
        properties: 16,
        faces: 524_288,
        pictures: 2_048,
    };
}
