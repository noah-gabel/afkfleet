//! Every bound of this crate in one place.
//!
//! Each one is well above what Minecraft 26.4.1's own jar needs, which is
//! in its comment (measured on 2026-12-31 over all 37,840 block states),
//! and small enough that reaching all of them at once is harmless.

/// How much is read, kept and made.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Limits {
    /// Files a jar may list (35,199).
    pub(crate) entries: usize,
    /// Files kept from it (5,588).
    pub(crate) files: usize,
    /// The bytes of a kept file's name (80).
    pub(crate) name: usize,
    /// All kept files as the jar holds them, compressed (895,316 bytes).
    pub(crate) packed: usize,
    /// One kept file, inflated (15,010 bytes).
    pub(crate) file: usize,
    /// Everything inflated for one pack (2.8 MB, were it all of them).
    pub(crate) inflated: usize,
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
    /// Models that one state is put together from (9).
    pub(crate) parts: usize,
    /// Block states in one pack (37,840), and the bytes of a state's name.
    pub(crate) states: usize,
    pub(crate) state_name: usize,
    /// Faces made for one pack, counted where a model is turned into faces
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
        width: 128,
        height: 2_048,
        chain: 8,
        references: 8,
        elements: 64,
        choices: 256,
        parts: 64,
        states: 65_536,
        state_name: 512,
        faces: 524_288,
        pictures: 2_048,
    };
}
