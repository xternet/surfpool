use std::fmt;
use surfpool_core::error::{HistoricalSourceDiagnostic, SurfpoolError};

const SCHEMA: &str = "surfpool-historical-startup-error/v1";
const OWN_KEY: &str = "--historical-provider alchemy --key env:API_ALCHEMY";

/// The final and only user-facing report for a fatal runloop error.
#[derive(Debug)]
pub(super) enum CommandError {
    Plain(String),
    Historical(HistoricalSourceDiagnostic),
}

impl From<String> for CommandError {
    fn from(error: String) -> Self {
        Self::Plain(error)
    }
}

impl CommandError {
    pub(super) fn from_runloop(error: &(dyn std::error::Error + 'static)) -> Self {
        if let Some(diagnostic) = error
            .downcast_ref::<SurfpoolError>()
            .and_then(SurfpoolError::historical_source_diagnostic)
        {
            Self::Historical(diagnostic)
        } else {
            Self::Plain(error.to_string())
        }
    }

    pub(super) fn print(&self) {
        match self {
            Self::Historical(error)
                if std::env::var("SURFPOOL_HISTORICAL_ERROR_JSON").as_deref() == Ok("1") =>
            {
                eprintln!("{}", Self::wire(error));
            }
            Self::Historical(error) => eprintln!("{}", Self::human(error)),
            Self::Plain(error) => eprintln!("Error: {error}"),
        }
    }

    pub(super) fn exit_status(&self) -> i32 {
        match self {
            Self::Historical(error) if Self::retry_seconds(error).is_some() => 75,
            _ => 1,
        }
    }

    fn wire(error: &HistoricalSourceDiagnostic) -> serde_json::Value {
        serde_json::json!({"schema":SCHEMA,"error":error})
    }

    fn retry_seconds(error: &HistoricalSourceDiagnostic) -> Option<u64> {
        error.details.get("retryAfterSeconds")?.as_u64()
    }

    fn human(error: &HistoricalSourceDiagnostic) -> String {
        let mut message = error
            .message
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .replace("--provider alchemy --key env:API_ALCHEMY", OWN_KEY);
        let delay = Self::retry_seconds(error);
        if let Some(seconds) = delay {
            if !message.contains(&format!("{seconds} second")) {
                if !message.ends_with('.') {
                    message.push('.');
                }
                message.push_str(&format!(" Retry in {seconds} seconds."));
            }
        }
        let txlab = error
            .details
            .pointer("/providerFailure/providers")
            .and_then(serde_json::Value::as_array)
            .is_some_and(|providers| {
                providers
                    .iter()
                    .any(|provider| provider["kind"] == "txlab-historical")
            });
        if (txlab || message.contains("TxLab")) && !message.contains(OWN_KEY) {
            if !message.ends_with('.') {
                message.push('.');
            }
            message.push_str(&format!(" Use your own Alchemy key with {OWN_KEY}."));
        }
        format!("Error: {}: {message}", error.code)
    }
}

impl fmt::Display for CommandError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Plain(error) => f.write_str(error),
            Self::Historical(error) => write!(f, "{}: {}", error.code, error.message),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn historical_failure_keeps_wire_details_and_renders_the_already_complete_sentence_once() {
        let message = "TxLab is throttled, so retry in 37 seconds or use your own Alchemy key with --provider alchemy --key env:API_ALCHEMY.";
        let details = json!({
            "httpStatus": 429, "reason": "IP_RATE_LIMIT", "retryAfterSeconds": 37,
            "docsUrl": "https://github.com/xternet/svm-replay/blob/main/docs/providers.md"
        });
        let error = SurfpoolError::historical("SOURCE_RATE_LIMIT", message, Some(details.clone()));
        let surfaced = CommandError::from_runloop(&error);
        assert_eq!(surfaced.exit_status(), 75);
        let CommandError::Historical(diagnostic) = surfaced else {
            panic!("expected a typed error");
        };
        let wire = CommandError::wire(&diagnostic);
        assert_eq!(wire["schema"], SCHEMA);
        assert_eq!(wire["error"]["code"], "SOURCE_RATE_LIMIT");
        assert_eq!(wire["error"]["message"], message);
        assert_eq!(wire["error"]["details"], details);
        let human = CommandError::human(&diagnostic);
        assert!(human.contains(OWN_KEY));
        assert_eq!(human.matches("37 seconds").count(), 1);
        assert_eq!(human.matches("Alchemy key").count(), 1);
        assert_eq!(human.lines().count(), 1);
    }

    #[test]
    fn transport_failure_does_not_invent_a_delay() {
        let error = SurfpoolError::historical("SOURCE_TRANSPORT", "TxLab is unreachable", None);
        let surfaced = CommandError::from_runloop(&error);
        assert_eq!(surfaced.exit_status(), 1);
        let CommandError::Historical(diagnostic) = surfaced else {
            panic!("expected a typed error");
        };
        let human = CommandError::human(&diagnostic);
        assert!(!human.contains("Retry in"));
        assert!(human.contains(OWN_KEY));
        assert_eq!(
            CommandError::wire(&diagnostic)["error"]["details"],
            serde_json::Value::Null
        );
    }
}
