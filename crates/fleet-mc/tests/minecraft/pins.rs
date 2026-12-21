//! The slow tests' server pin matches the dev stack's (ADR-0003, ADR-0011),
//! so a version bump can't update one and forget the other. The Paper
//! harness (ADR-0049) runs the same Minecraft version, and its plugin is
//! written against that version's API.

use crate::harness::{IMAGE, TAG, VERSION};

const COMPOSE: &str = include_str!("../../../../deploy/compose.dev.yaml");
const PAPER_DOCKERFILE: &str = include_str!("../../../../deploy/docker/paper.Dockerfile");
const PAPER_PLUGIN: &str = include_str!("../../../../harness/paper/plugin/plugin.yml");

/// The value of the first `key:` line in the compose file, without quotes.
fn compose_value(key: &str) -> Option<&'static str> {
    value_in(COMPOSE, key)
}

/// The value of `text`'s first `key:` line, without quotes.
fn value_in<'a>(text: &'a str, key: &str) -> Option<&'a str> {
    text.lines().find_map(|line| {
        let value = line.trim().strip_prefix(key)?.strip_prefix(':')?;
        Some(value.trim().trim_matches('"'))
    })
}

/// The Dockerfile's lines that aren't comments.
fn paper_instructions() -> impl Iterator<Item = &'static str> {
    PAPER_DOCKERFILE
        .lines()
        .map(str::trim)
        .filter(|line| !line.starts_with('#'))
}

#[test]
fn the_test_servers_image_is_the_one_compose_dev_pins() {
    assert_eq!(
        compose_value("image"),
        Some(format!("{IMAGE}:{TAG}").as_str())
    );
}

#[test]
fn the_test_servers_minecraft_version_is_the_one_compose_dev_pins() {
    assert_eq!(compose_value("VERSION"), Some(VERSION));
}

#[test]
fn the_paper_harness_downloads_paper_and_mojangs_server_of_the_bots_version() {
    let paper = format!("/paper-{VERSION}-");
    let mojang = format!("cache/mojang_{VERSION}.jar");

    let papers: Vec<_> = paper_instructions()
        .filter(|line| line.contains("fill-data.papermc.io/"))
        .collect();
    let caches: Vec<_> = paper_instructions()
        .filter(|line| line.contains("cache/mojang_"))
        .collect();

    assert_eq!(papers.len(), 1, "{papers:?}");
    assert!(
        papers.iter().all(|line| line.contains(&paper)),
        "{papers:?}"
    );
    assert_eq!(caches.len(), 1, "{caches:?}");
    assert!(
        caches.iter().all(|line| line.ends_with(&mojang)),
        "{caches:?}"
    );
}

#[test]
fn the_paper_harness_plugin_is_written_against_the_bots_versions_api() {
    let mut parts = VERSION.split('.');
    let api = [parts.next(), parts.next()]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(".");

    assert_eq!(value_in(PAPER_PLUGIN, "api-version"), Some(api.as_str()));
}
