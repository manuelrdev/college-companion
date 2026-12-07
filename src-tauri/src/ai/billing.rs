use super::types::AuthMethod;
use crate::error::{AppError, Result};

/// This personal build only permits existing subscription allowances.
/// A Google Cloud OAuth token is still an API-billed connection.
pub fn require_plan(method: AuthMethod) -> Result<()> {
    match method {
        AuthMethod::Chatgpt | AuthMethod::Copilot => Ok(()),
        AuthMethod::ApiKey | AuthMethod::Google => Err(AppError::new(
            "plan_only",
            "Plan-only mode blocks separately billed API access. Connect ChatGPT or GitHub Copilot using your existing plan.",
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn separately_billed_connections_cannot_be_used_as_subscriptions() {
        assert!(require_plan(AuthMethod::ApiKey).is_err());
        assert!(require_plan(AuthMethod::Google).is_err());
        assert!(require_plan(AuthMethod::Chatgpt).is_ok());
        assert!(require_plan(AuthMethod::Copilot).is_ok());
    }
}
