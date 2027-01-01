//! Measures the crate over a real client jar, by hand (ADR-0077). A
//! developer runs it, no test and no CI job does, since no jar may be in
//! the repository:
//!
//! ```text
//! cargo run --release -p fleet-textures --example measure -- <client.jar> [states.txt]
//! ```
//!
//! It prints the file's size and SHA-256, which is what `MINECRAFT` in
//! `src/jar.rs` needs at a Minecraft bump: compare the size, and the SHA-1
//! of another tool, with the version's metadata at Mojang first. For the jar
//! this version of the app reads, and a file with one block state a line,
//! it goes on: how long each step takes, and which blocks are drawn how.
//! It writes no file.
//!
//! Exit codes: 0 done, 1 failed, 2 usage.

use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fs::File;
use std::io::{BufReader, Write, stdout};
use std::process::ExitCode;
use std::time::Instant;

use fleet_textures::{MINECRAFT, Pack};
use sha2::{Digest, Sha256};

/// How a state is drawn, by its number in the pack.
const LOOKS: [&str; 8] = [
    "nothing",
    "faces",
    "no jar",
    "no shape",
    "unknown",
    "unreadable",
    "over a bound",
    "no name",
];

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let done = match args.as_slice() {
        [jar] => describe(jar),
        [jar, states] => describe(jar).and_then(|()| measure(jar, states)),
        _ => return ExitCode::from(2),
    };
    match done {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            let _ = writeln!(std::io::stderr(), "{error}");
            ExitCode::FAILURE
        }
    }
}

/// The file's size and hash.
fn describe(jar: &str) -> Result<(), Box<dyn Error>> {
    let bytes = std::fs::read(jar)?;
    let mut out = stdout();
    write!(out, "{} bytes, SHA-256 ", bytes.len())?;
    for byte in Sha256::digest(&bytes) {
        write!(out, "{byte:02x}")?;
    }
    writeln!(out)?;
    Ok(())
}

fn measure(jar: &str, states: &str) -> Result<(), Box<dyn Error>> {
    let mut out = stdout();
    let list = std::fs::read_to_string(states)?;
    let names: Vec<&str> = list.lines().collect();

    let start = Instant::now();
    let checked = MINECRAFT.check(File::open(jar)?)?;
    writeln!(out, "check: {:?}", start.elapsed())?;

    let start = Instant::now();
    let assets = checked.unpack()?;
    writeln!(out, "unpack: {:?}", start.elapsed())?;

    let start = Instant::now();
    let stored = assets.to_cache();
    writeln!(
        out,
        "to_cache: {:?}, {} bytes",
        start.elapsed(),
        stored.len()
    )?;

    let start = Instant::now();
    let assets = MINECRAFT.open_cache(BufReader::new(&stored[..]))?;
    writeln!(out, "open_cache: {:?}", start.elapsed())?;

    let start = Instant::now();
    let pack = assets.pack(&names)?;
    let took = start.elapsed();
    writeln!(out, "pack of {} states: {took:?}, {pack:?}", names.len())?;
    report(&mut out, &names, &pack)?;

    // A place as a bot sees it: a few hundred states, from all over the list.
    let place: Vec<&str> = names
        .iter()
        .step_by(names.len() / 300 + 1)
        .copied()
        .collect();
    let start = Instant::now();
    let pack = assets.pack(&place)?;
    let took = start.elapsed();
    writeln!(out, "pack of {} states: {took:?}, {pack:?}", place.len())?;

    let start = Instant::now();
    let pack = Pack::without_a_jar(&names)?;
    writeln!(out, "without a jar: {:?}, {pack:?}", start.elapsed())?;
    Ok(())
}

/// Which blocks are drawn how, and the pack's numbers from its head.
fn report(out: &mut impl Write, names: &[&str], pack: &Pack) -> Result<(), Box<dyn Error>> {
    let number = |at: usize| {
        let bytes = pack.bytes().get(at..at + 4)?;
        Some(u32::from_le_bytes(bytes.try_into().ok()?))
    };
    writeln!(out, "faces: {:?}, pictures: {:?}", number(16), number(20))?;
    let records = pack.bytes().get(64..).unwrap_or_default().chunks(16);
    let mut blocks: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
    let mut opaque = 0;
    for (name, record) in names.iter().zip(records) {
        let block = name.split_once('[').map_or(*name, |(block, _)| block);
        let look = record.get(6).and_then(|look| LOOKS.get(usize::from(*look)));
        blocks
            .entry(look.unwrap_or(&"?"))
            .or_default()
            .insert(block);
        opaque += usize::from(record.get(7) == Some(&0b11_1111));
    }
    writeln!(out, "states that hide all their neighbours: {opaque}")?;
    for (look, blocks) in blocks {
        writeln!(out, "{look}: {} blocks", blocks.len())?;
        if look != "faces" {
            writeln!(out, "  {}", Vec::from_iter(blocks).join(" "))?;
        }
    }
    Ok(())
}
