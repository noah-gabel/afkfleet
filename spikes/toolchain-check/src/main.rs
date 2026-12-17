//! Building this binary shows that the toolchain pinned in `rust-toolchain.toml` compiles
//! the azalea version pinned in `Cargo.toml`. `tests/gate.rs` shows that this azalea reads
//! and writes what a vanilla server of its Minecraft version does (ADR-0055, Z3).

use azalea as _;

fn main() {}
