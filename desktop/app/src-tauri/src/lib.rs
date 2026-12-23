//! The `LexPH` desktop shell: the composition root and the IPC commands (driving
//! adapters). No authentication (decision D-17); answers come from each user's own Claude Code (Phase 10).
//! Plan: docs/desktop/phases/phase-1-core-storage.md §1 and §5; phase-10-claude-subscription.md.

pub mod ai;
pub mod asks;
pub mod commands;
pub mod composition;
pub mod data_dir;
pub mod law;
pub mod scheme;

use composition::Composition;
use lexph_adapters::keychain::{LEGACY_KEY_ACCOUNT, LEGACY_KEY_SERVICE, delete_saved_key};
use lexph_contracts::ipc::LAW_READY_EVENT;
use lexph_core::ports::Logger;
use std::sync::Arc;
use std::time::Duration;
use tauri::{Emitter, Manager, RunEvent, WindowEvent};

/// The label of the main window (tauri.conf.json); closing it cancels every running ask.
const MAIN_WINDOW: &str = "main";

/// How long quitting waits for the cancelled asks to stop their Claude Code.
const QUIT_PATIENCE: Duration = Duration::from_secs(2);

/// Opens the app data, manages the composition and resumes docs left mid-processing.
fn setup(app: &mut tauri::App) -> Result<(), Box<dyn std::error::Error>> {
    let data_dir = app.path().app_data_dir()?;
    if let Err(e) = data_dir::carry_over(&data_dir) {
        // Recovery: the app still opens on a fresh folder; the old data stays where it was.
        let reason = format!("{:?}", e.kind());
        lexph_adapters::log::StderrLogger.warn("data.carry_over_failed", &reason);
    }
    // Fatal on failure: opening without the rename would start an empty lexph.db beside the
    // user's kristoff.db, and the rename would then never run.
    data_dir::rename_legacy_db(&data_dir)?;
    let composition = Arc::new(Composition::open(&data_dir)?);
    let resume = composition.docs_to_resume()?;
    app.manage(Arc::clone(&composition));
    let law_paths = law::LawPaths::resolve(&app.path().resource_dir()?, |k| std::env::var_os(k));
    open_law(&composition, &law_paths, app.handle().clone());
    forget_saved_key(&composition);
    commands::docs::spawn_processing(composition, resume);
    Ok(())
}

/// Deletes the Claude API key that versions before 0.4 saved, off the UI thread. A failure is
/// logged and tried again at the next start; the key is never read or used.
fn forget_saved_key(composition: &Arc<Composition>) {
    let app = Arc::clone(composition);
    tauri::async_runtime::spawn_blocking(move || {
        if let Err(e) = delete_saved_key(LEGACY_KEY_SERVICE, LEGACY_KEY_ACCOUNT) {
            app.warn("key.delete_failed", e.code.as_str());
        }
    });
}

/// Opens the law index on the launch path (an immutable SQLite open, so `get_config` reports
/// statutes from the first call) and warms its vectors and model off the UI thread. A missing
/// index or a failed warm-up is logged; the app then runs without law search, or its searches fail.
/// When the warm-up ends (or there is nothing to warm) it emits `law-ready`.
fn open_law(composition: &Arc<Composition>, paths: &law::LawPaths, handle: tauri::AppHandle) {
    if let Err(e) = law::open_and_install_all(composition, paths) {
        composition.warn("law.unavailable", e.code.as_str());
    }
    let warming = Arc::clone(composition);
    tauri::async_runtime::spawn_blocking(move || {
        if let Err(e) = warming.warm_law() {
            warming.warn("law.warm_failed", e.code.as_str());
        }
        if handle.emit(LAW_READY_EVENT, ()).is_err() {
            warming.warn("law.ready_event", "EMIT_FAILED");
        }
    });
}

/// Closing the main window cancels every running ask (their partial answers are stored).
fn on_window_event(window: &tauri::Window, event: &WindowEvent) {
    let closing = matches!(
        event,
        WindowEvent::CloseRequested { .. } | WindowEvent::Destroyed
    );
    if closing && window.label() == MAIN_WINDOW {
        window.state::<commands::Shared>().asks.cancel_all();
    }
}

/// Quitting (also with Cmd+Q, which closes no window first) stops every running ask.
fn on_run_event(app: &tauri::AppHandle, event: &RunEvent) {
    if matches!(event, RunEvent::Exit) {
        let composition = app.state::<commands::Shared>();
        if !composition.asks.finish_all(QUIT_PATIENCE) {
            composition.warn("ask.quit_timeout", "STILL_RUNNING");
        }
    }
}

/// Starts the app: opens the app data, manages the composition and registers every command in
/// `lexph_contracts::ipc::COMMANDS`.
///
/// # Errors
/// Tauri's, when the window or the app data cannot be set up.
pub fn run() -> Result<(), tauri::Error> {
    tauri::Builder::default()
        .setup(setup)
        .on_window_event(on_window_event)
        .register_asynchronous_uri_scheme_protocol("lexph", scheme::handle)
        .invoke_handler(tauri::generate_handler![
            commands::session::get_config,
            commands::settings::get_claude_status,
            commands::settings::get_settings,
            commands::settings::update_settings,
            commands::session::get_usage,
            commands::docs::list_docs,
            commands::docs::create_doc,
            commands::upload::upload_chunk,
            commands::docs::confirm_doc,
            commands::docs::rename_doc,
            commands::docs::get_doc_link,
            commands::docs::delete_doc,
            commands::projects::list_projects,
            commands::projects::create_project,
            commands::projects::rename_project,
            commands::projects::delete_project,
            commands::chats::list_chats,
            commands::chats::create_chat,
            commands::chats::get_chat,
            commands::chats::update_chat,
            commands::chats::delete_chat,
            commands::ask::ask,
            commands::ask::cancel_ask,
            commands::search::search_offline,
            commands::viewer::open_doc,
            commands::viewer::open_external,
        ])
        .build(tauri::generate_context!())?
        .run(|app, event| on_run_event(app, &event));
    Ok(())
}
