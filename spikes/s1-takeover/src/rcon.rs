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

/// One value of an entity's data as the server writes it, such as `"minecraft:overworld"`.
pub fn data(name: &str, path: &str) -> String {
    run(&format!("data get entity {name} {path}")).rsplit("data: ").next().unwrap_or_default().to_owned()
}

/// Whether the server has the bot alive: a dead one's health is `0.0f`.
pub fn alive(name: &str) -> bool {
    data(name, "Health").trim_end_matches('f').parse::<f32>().is_ok_and(|health| health > 0.)
}

/// The numbers in `AfkBot1 has the following entity data: [0.5d, -60.0d, 0.5d]`.
pub fn position(name: &str) -> Option<[f64; 3]> {
    numbers(name, "Pos").try_into().ok()
}

/// A list of numbers in an entity's data.
pub fn numbers(name: &str, path: &str) -> Vec<f64> {
    data(name, path)
        .trim_matches(['[', ']'])
        .split(',')
        .filter_map(|n| n.trim().trim_end_matches(['d', 'f']).parse().ok())
        .collect()
}
