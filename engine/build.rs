//! Stamps the version Flow-Say says, `FLOW_SAY_VERSION`: `version` under
//! `[workspace.package]` in the root Cargo.toml, with a patch release's
//! number after it where `[workspace.metadata.flow-say]` gives one
//! (0.1.5.1), as Flow's own core/build.rs does. Cargo's version has room
//! for three numbers alone, and a patch for one system goes out between
//! versions. The engine's `VERSION` is it, which the program and its
//! speech-dispatcher module say too, and the release scripts name the
//! download by it.

use std::path::PathBuf;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    let version = std::env::var("CARGO_PKG_VERSION").expect("cargo sets CARGO_PKG_VERSION");
    let dir = PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").expect("cargo sets CARGO_MANIFEST_DIR"));
    // The workspace's manifest, beside engine/. Where the engine is built
    // from Flow-Say's repository by another workspace (a git dependency),
    // it's there too; where it isn't, the version stands alone.
    let manifest = dir.parent().map(|root| root.join("Cargo.toml")).filter(|manifest| manifest.is_file());
    let patch = manifest
        .and_then(|manifest| {
            println!("cargo:rerun-if-changed={}", manifest.display());
            std::fs::read_to_string(manifest).ok()
        })
        .and_then(|text| patch_of(&text))
        .unwrap_or(0);
    let shown = if patch == 0 { version } else { format!("{version}.{patch}") };
    println!("cargo:rustc-env=FLOW_SAY_VERSION={shown}");
}

/// `patch` under `[workspace.metadata.flow-say]` in a manifest's text, as
/// a number; none where it isn't given or isn't one.
fn patch_of(manifest: &str) -> Option<u32> {
    let mut in_table = false;
    for line in manifest.lines() {
        let line = line.split('#').next().unwrap_or("").trim();
        if line.starts_with('[') {
            in_table = line == "[workspace.metadata.flow-say]";
        } else if let Some((key, value)) = line.split_once('=').filter(|_| in_table) {
            if key.trim() == "patch" {
                return value.trim().parse().ok();
            }
        }
    }
    None
}
