//! The contract's fixed limits: the one source since the TS backend that first held them was
//! removed (2026-12-05). Desktop-only limits are marked.

/// Largest PDF upload in bytes (200 MiB).
pub const MAX_UPLOAD_BYTES: u64 = 209_715_200;
/// Longest uploaded file name in UTF-16 units.
pub const MAX_FILE_NAME: usize = 255;
/// Longest document title in UTF-16 units.
pub const MAX_DOC_TITLE: usize = 200;
/// Longest chat title in UTF-16 units.
pub const MAX_CHAT_TITLE: usize = 120;
/// Longest question text in UTF-16 units.
pub const MAX_QUESTION: usize = 8000;
/// Longest opaque list cursor in characters.
pub const MAX_CURSOR: usize = 512;
/// Hard ceiling on `docIds` in a request; the configured attach cap is checked below it.
pub const MAX_DOC_IDS_CEILING: usize = 20;
/// Library page size.
pub const DOCS_PAGE_SIZE: usize = 100;
/// Chat list page size.
pub const CHATS_PAGE_SIZE: usize = 50;
/// Most messages returned with a chat (the newest ones, oldest first).
pub const CHAT_MESSAGES_MAX: usize = 200;
/// Lifetime of a document link, in seconds.
pub const DOC_LINK_TTL_SECONDS: i64 = 300;
/// Title a new chat gets until its first question renames it.
pub const NEW_CHAT_TITLE: &str = "New chat";
/// The only content type an upload is declared with.
pub const PDF_CONTENT_TYPE: &str = "application/pdf";
/// The magic bytes every PDF starts with.
pub const PDF_MAGIC: &str = "%PDF-";
/// Longest project name in UTF-16 units.
pub const MAX_PROJECT_NAME: usize = 80;
/// Most projects the owner may have.
pub const MAX_PROJECTS: usize = 50;
/// Highest part number a document may have (documents split before Phase 10 keep their parts).
pub const MAX_PARTS: usize = 200;
/// Desktop only: largest raw upload chunk accepted, in bytes (the web sends 8 MiB chunks).
pub const MAX_UPLOAD_CHUNK_BYTES: usize = 16 * 1024 * 1024;
/// Longest stored message text in UTF-16 units.
pub const MAX_MESSAGE_TEXT: usize = 200_000;
/// Most citations kept per answer.
pub const MAX_CITATIONS: usize = 500;
/// Longest stored citation quote in UTF-16 units.
pub const MAX_QUOTE: usize = 4000;
/// Characters of the first question that become the chat title.
pub const AUTO_TITLE_CHARS: usize = 60;
/// Most follow-up questions kept.
pub const MAX_FOLLOW_UPS: usize = 5;
/// Longest follow-up question in UTF-16 units.
pub const MAX_FOLLOW_UP: usize = 120;
/// Characters of the answer the follow-up call sees.
pub const FOLLOW_UP_ANSWER_CHARS: usize = 2000;
/// Desktop only: law and case tool calls per question; later calls are refused.
pub const MAX_TOOL_CALLS: usize = 3;
/// Desktop only: document tool calls per question; later calls are refused.
pub const MAX_DOC_CALLS: usize = 8;
/// Desktop only: most pages one `read_document_pages` call returns.
pub const DOC_PAGES_MAX: u32 = 20;
/// Desktop only: most characters of page text one document tool call returns (one page always fits).
pub const DOC_RESULT_CHARS: usize = 60_000;
/// Desktop only: longest `document` tool argument in characters.
pub const TOOL_DOCUMENT_MAX: usize = 10;
/// Desktop only: longest search tool query in characters.
pub const TOOL_QUERY_MAX: usize = 300;
/// Desktop only: longest `law_number` tool argument in characters.
pub const TOOL_LAW_NUMBER_MAX: usize = 40;
/// Desktop only: longest `article` tool argument in characters.
pub const TOOL_ARTICLE_MAX: usize = 40;
/// Desktop only: longest `case` argument of `get_case` (a case id or a G.R. number).
pub const TOOL_CASE_MAX: usize = 60;
/// Desktop only: longest `focus` argument of `get_case`.
pub const TOOL_FOCUS_MAX: usize = 200;
/// Desktop only: earliest `year_from` / `year_to` a law search accepts.
pub const TOOL_YEAR_MIN: u32 = 1900;
/// Desktop only: latest `year_from` / `year_to` a law search accepts.
pub const TOOL_YEAR_MAX: u32 = 2100;
/// Desktop only: most results one law search returns (also its default `limit`).
pub const TOOL_RESULTS_MAX: usize = 8;
/// Desktop only: processing runs a doc gets (the first, plus one retry at app start).
pub const MAX_PROCESSING_ATTEMPTS: u32 = 2;
/// Desktop only: most past messages sent to the model (the web had this as env `MAX_HISTORY_TURNS`).
pub const MAX_HISTORY_TURNS: usize = 20;

/// Desktop-only (Phase 8): the lowest daily question limit a user may set.
pub const MIN_DAILY_QUESTION_CAP: u32 = 1;
/// Desktop-only (Phase 8): the highest daily question limit a user may set.
pub const MAX_DAILY_QUESTION_CAP: u32 = 10_000;
