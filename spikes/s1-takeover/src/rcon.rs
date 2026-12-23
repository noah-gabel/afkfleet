//! The Paper harness's console, through the RCON client in its container.

use std::process::Command;

pub fn run(command: &str) -> String {
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");
    let output = Command::new("docker")
        .args(["compose", "--file", "deploy/compose.paper.yaml", "exec", "-T", "paper", "rcon", command])
        .current_dir(root)
        .output()
        .unwrap();
    let mut text = String::from_utf8_lossy(&output.stdout).trim().to_owned();
    if !output.status.success() {
        text += &format!(" [{}: {}]", output.status, String::from_utf8_lossy(&output.stderr).trim());
    }
    text
}

/// The numbers in `AfkBot1 has the following entity data: [0.5d, -60.0d, 0.5d]`.
pub fn position(name: &str) -> Option<[f64; 3]> {
    let text = run(&format!("data get entity {name} Pos"));
    let list = text.split("data: [").nth(1)?.split(']').next()?;
    let numbers: Vec<f64> = list
        .split(',')
        .filter_map(|n| n.trim().trim_end_matches('d').parse().ok())
        .collect();
    numbers.try_into().ok()
}
