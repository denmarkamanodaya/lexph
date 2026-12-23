//! Removes the Claude API key that versions 0.2 to 0.3 saved in the macOS Keychain. Since 0.4
//! `LexPH` uses the user's own Claude Code sign-in and keeps no secret
//! (docs/desktop/phases/phase-10-claude-subscription.md §6).

use lexph_core::error::{AppError, AppResult, ErrorCode};
use security_framework::passwords::delete_generic_password;

/// `errSecItemNotFound` (Security framework `SecBase.h`).
const ERR_SEC_ITEM_NOT_FOUND: i32 = -25_300;

/// The Keychain service of the old key item.
pub const LEGACY_KEY_SERVICE: &str = "ph.lexph.desktop.claude-key";

/// The account of the old key item.
pub const LEGACY_KEY_ACCOUNT: &str = "claude-api-key";

/// Deletes the generic-password item (`service`, `account`); succeeds when there is none.
///
/// # Errors
/// `INTERNAL` with the `OSStatus` when the Keychain refuses.
pub fn delete_saved_key(service: &str, account: &str) -> AppResult<()> {
    match delete_generic_password(service, account) {
        Ok(()) => Ok(()),
        Err(e) if e.code() == ERR_SEC_ITEM_NOT_FOUND => Ok(()),
        Err(e) => Err(AppError::new(
            ErrorCode::Internal,
            format!("keychain delete: OSStatus {}", e.code()),
        )),
    }
}
