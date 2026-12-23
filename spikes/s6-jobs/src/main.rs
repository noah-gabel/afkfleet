//! `cargo run`: plays every case in every variant and writes `target/s6-timeline.html` and
//! `target/s6-numbers.md`.

use std::path::Path;

fn main() -> std::io::Result<()> {
    let target = Path::new(env!("CARGO_MANIFEST_DIR")).join("target");
    std::fs::create_dir_all(&target)?;
    let page = s6_jobs::page::page();
    std::fs::write(target.join("s6-timeline.html"), &page)?;
    println!("target/s6-timeline.html: {} KiB", page.len() / 1024);
    let numbers = s6_jobs::numbers::numbers();
    std::fs::write(target.join("s6-numbers.md"), &numbers)?;
    println!("target/s6-numbers.md: {} lines", numbers.lines().count());
    Ok(())
}
