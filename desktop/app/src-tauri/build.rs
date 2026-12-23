//! Tauri build script: generates one `allow-<command>` permission per name in
//! `lexph_contracts::ipc::COMMANDS`. Nothing secret is baked in: answers come from each user's
//! own Claude Code (Phase 10).

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let manifest = tauri_build::AppManifest::new().commands(lexph_contracts::ipc::COMMANDS);
    tauri_build::try_build(tauri_build::Attributes::new().app_manifest(manifest))?;
    Ok(())
}
