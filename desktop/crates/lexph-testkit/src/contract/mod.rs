//! One contract suite per driven port. Each takes a factory for a fresh, empty adapter and panics
//! (fails the calling test) on the first broken promise.

mod answer;
mod cases;
mod chats;
mod docs;
mod files;
mod law;
mod processing;
mod projects;
mod settings;
mod usage;

pub use answer::{
    FollowUpReply, RecordingHandler, answer_model_contract, follow_up_suggester_contract,
    sample_call, sample_request, sample_script,
};
pub use cases::{KnownCase, SAMPLE_CASE, case_search_contract};
pub use chats::chat_store_contract;
pub use docs::doc_store_contract;
pub use files::file_store_contract;
pub use law::law_search_contract;
pub use processing::{page_store_contract, pdf_text_reader_contract};
pub use projects::project_store_contract;
pub use settings::settings_store_contract;
pub use usage::usage_meter_contract;

use lexph_core::error::{AppResult, ErrorCode};

/// Asserts that `result` failed with `code`.
///
/// # Panics
/// When `result` is `Ok` or failed with another code.
#[track_caller]
pub fn assert_code<T: std::fmt::Debug>(result: AppResult<T>, code: ErrorCode) {
    match result {
        Err(e) => assert_eq!(e.code, code, "{e}"),
        Ok(v) => panic!("expected {}, got Ok({v:?})", code.as_str()),
    }
}
