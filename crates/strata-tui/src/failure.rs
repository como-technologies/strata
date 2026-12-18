//! A read that failed. The row and the status line show its words, with the error code of Palette
//! first. The header shows the refusal of the key.

use serde_json::Value;
use strata::api::codes::Denial;
use strata::error::{Error, reason_answer, reason_words, unread_reason};
use strata::json::{str_at, text};
use strata::model::validation::PaletteRefusal;

/// The HTTP status of an answer that refuses the key itself: Palette does not take it.
const KEY_REFUSED: u16 = 401;

/// The kind of an error document of strata for an answer of Palette that is an error.
const API_KIND: &str = "api";

/// A read that failed, as the UI shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Failure {
    /// The words of the failure. An answer of Palette gives its HTTP status and its code first,
    /// as `HTTP 403: AccessDenied: <message>`. Another failure gives the message of strata.
    pub words: String,
    /// What the failure says about the key, when Palette refused it.
    pub refusal: Option<Refusal>,
}

/// A refusal of the key by Palette: the key is not valid, or its role does not give a permission.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refusal {
    /// The HTTP status of the answer.
    pub status: u16,
    /// The code of Palette in the body of the answer, such as `AccessDenied`. Empty when the body
    /// has none.
    pub code: String,
    /// The permission that the message of Palette names, such as `audit.list`.
    pub permission: Option<String>,
}

impl Refusal {
    /// The refusal in an answer with `status` and `body`. `None` when the answer does not refuse
    /// the key: a status other than 401, with a code that is no denial of a role.
    fn of_answer(status: u16, body: &str) -> Option<Refusal> {
        let answer = PaletteRefusal::from_error_body(body);
        let denial = answer.as_ref().and_then(|a| Denial::from_text(&a.code));
        if denial.is_none() && status != KEY_REFUSED {
            return None;
        }
        let permission = denial
            .zip(answer.as_ref())
            .and_then(|(d, a)| d.permission(&a.message).map(str::to_string));
        Some(Refusal {
            status,
            code: answer.map(|a| a.code).unwrap_or_default(),
            permission,
        })
    }

    /// The words of the header: the permission that Palette refused, with its error code.
    pub fn words(&self) -> String {
        let code = if self.code.is_empty() {
            format!("HTTP {}", self.status)
        } else {
            format!("HTTP {} {}", self.status, self.code)
        };
        match &self.permission {
            Some(permission) => format!("Palette refused '{permission}' ({code})"),
            None => format!("Palette refused the key ({code})"),
        }
    }
}

impl Failure {
    /// The failure of `reason`, a reason that strata keeps for a read that failed, such as
    /// `verify.whoError`.
    pub fn of_reason(reason: &str) -> Failure {
        Failure {
            words: reason_words(reason),
            refusal: reason_answer(reason)
                .and_then(|(status, body)| Refusal::of_answer(status, body)),
        }
    }

    /// The failure of the error `e` of a read.
    pub fn of_error(e: &Error) -> Failure {
        Failure::of_reason(&e.reason())
    }

    /// The failure of `document`, the error document that a row of `verify` holds. A document of
    /// the kind `api` gives its status and its body, as [`Failure::of_reason`] reads them.
    pub fn of_document(document: &Value) -> Failure {
        match document.get("status").and_then(Value::as_u64) {
            Some(status) if str_at(document, "/kind") == API_KIND => {
                let status = u16::try_from(status).unwrap_or_default();
                Failure::of_reason(&unread_reason(status, &text(document, "/body")))
            }
            _ => Failure {
                words: text(document, "/message"),
                refusal: None,
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::routes::{access_denied_message, error_body};

    /// The answer of Palette to a read of the audit log with a key whose role does not give it.
    fn denied() -> String {
        error_body(
            Denial::Route.as_str(),
            &access_denied_message("audit.list", "project"),
        )
    }

    /// The start of the words of [`denied`]: the status and the code of Palette.
    fn denied_words() -> String {
        format!("HTTP 403: {}: ", Denial::Route.as_str())
    }

    #[test]
    fn a_refusal_of_a_permission_names_the_permission_and_the_code() {
        let failure = Failure::of_reason(&unread_reason(403, &denied()));
        assert!(
            failure.words.starts_with(&denied_words()),
            "{}",
            failure.words
        );
        let refusal = failure.refusal.expect("a refusal");
        assert_eq!(refusal.permission.as_deref(), Some("audit.list"));
        assert_eq!(
            refusal.words(),
            format!(
                "Palette refused 'audit.list' (HTTP 403 {})",
                Denial::Route.as_str()
            )
        );
    }

    #[test]
    fn a_401_refuses_the_key_and_a_500_with_no_denial_refuses_nothing() {
        let key = Failure::of_reason(&unread_reason(KEY_REFUSED, "{}"))
            .refusal
            .expect("a refusal");
        assert_eq!(key.words(), "Palette refused the key (HTTP 401)");
        let fault = Failure::of_reason(&unread_reason(500, &error_body("InternalError", "no")));
        assert_eq!(fault.refusal, None);
        assert_eq!(fault.words, "HTTP 500: InternalError: no");
    }

    #[test]
    fn an_error_document_of_a_row_gives_the_code_and_another_kind_gives_its_message() {
        let api = json!({"kind": API_KIND, "message": "GET /v1/x failed", "status": 403, "body": denied()});
        let failure = Failure::of_document(&api);
        assert!(
            failure.words.starts_with(&denied_words()),
            "{}",
            failure.words
        );
        assert!(failure.refusal.is_some());
        let missing = json!({"kind": "missing-credential", "message": "no key"});
        assert_eq!(Failure::of_document(&missing).words, "no key");
    }
}
