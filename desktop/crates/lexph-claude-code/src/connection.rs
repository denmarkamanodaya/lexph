//! `ClaudeConnection` on `claude auth status`: only a sign-in with a Claude subscription is ready.

use crate::ClaudeCode;
use lexph_core::ports::{ClaudeConnection, ClaudeStatus};
use serde_json::Value;

impl ClaudeConnection for ClaudeCode {
    fn status(&self) -> ClaudeStatus {
        if self.program().is_none() {
            return ClaudeStatus::NotInstalled;
        }
        let args = ["auth", "status"];
        let printed = self.output_of(&args, String::new(), self.config.check_timeout);
        let status = printed.map_or(ClaudeStatus::Unavailable, |text| status_of(&text));
        if status == ClaudeStatus::Unavailable {
            self.log.warn("claude.check_failed", status.as_str());
        }
        status
    }
}

/// Reads the printed status. Anything but a signed-in `claude.ai` account on Anthropic's own
/// service is refused: an API key, a console account or a cloud provider would be billed.
fn status_of(printed: &str) -> ClaudeStatus {
    let Ok(status) = serde_json::from_str::<Value>(printed) else {
        return ClaudeStatus::Unavailable;
    };
    let method = status["authMethod"].as_str();
    let own_service = status["apiProvider"]
        .as_str()
        .is_none_or(|p| p == "firstParty");
    match (status["loggedIn"].as_bool(), method) {
        (Some(true), Some("claude.ai")) if own_service => ClaudeStatus::Ready,
        (Some(true), Some(_)) => ClaudeStatus::KeyLogin,
        (Some(false), _) => ClaudeStatus::NotSignedIn,
        _ => ClaudeStatus::Unavailable,
    }
}

#[cfg(test)]
mod tests {
    use super::status_of;
    use lexph_core::ports::ClaudeStatus;

    #[test]
    fn only_a_subscription_sign_in_is_ready() {
        let cases = [
            (
                r#"{"loggedIn":true,"authMethod":"claude.ai","apiProvider":"firstParty","subscriptionType":"max"}"#,
                ClaudeStatus::Ready,
            ),
            (
                r#"{"loggedIn":true,"authMethod":"claude.ai","apiProvider":"bedrock"}"#,
                ClaudeStatus::KeyLogin,
            ),
            (
                r#"{"loggedIn":true,"authMethod":"api_key"}"#,
                ClaudeStatus::KeyLogin,
            ),
            (
                r#"{"loggedIn":true,"authMethod":"something_new"}"#,
                ClaudeStatus::KeyLogin,
            ),
            (
                r#"{"loggedIn":false,"authMethod":"none"}"#,
                ClaudeStatus::NotSignedIn,
            ),
            (r#"{"loggedIn":true}"#, ClaudeStatus::Unavailable),
            ("error: unknown command", ClaudeStatus::Unavailable),
        ];
        for (printed, want) in cases {
            assert_eq!(status_of(printed), want, "{printed}");
        }
    }
}
