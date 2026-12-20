use {
    crate::signup::GithubEmail,
    chrono::{DateTime, Utc},
    serde::{Deserialize, Serialize},
    serde_repr::{Deserialize_repr, Serialize_repr},
    std::fmt::{Display, Formatter},
    tsync::tsync,
};

// smbcloud Users.
#[derive(Debug, Serialize, Deserialize)]
#[tsync]
pub struct User {
    pub id: i32,
    pub email: String,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    /// The social logins linked to the account, oldest first. `None` when the
    /// API predates the field, which is not the same as nothing being linked.
    #[serde(default)]
    pub sign_in_methods: Option<Vec<SignInMethod>>,
}

impl User {
    /// The linked sign-in methods as one line for `smb me`, or `None` when the
    /// API did not say.
    pub fn sign_in_summary(&self) -> Option<String> {
        let methods = self.sign_in_methods.as_ref()?;
        if methods.is_empty() {
            return Some("None linked".to_owned());
        }
        Some(
            methods
                .iter()
                .map(SignInMethod::provider_name)
                .collect::<Vec<_>>()
                .join(", "),
        )
    }
}

/// A social login linked to a smbCloud account.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[tsync]
pub struct SignInMethod {
    /// The API's `Authorization` provider integer. It is a plain number, not an
    /// enum, on purpose: a strict enum would make `smb me` fail for everyone the
    /// day the API adds a provider this release does not know.
    pub provider: u8,
    pub connected_at: DateTime<Utc>,
}

impl SignInMethod {
    pub fn provider_name(&self) -> &'static str {
        match self.provider {
            0 => "GitHub",
            1 => "Google",
            2 => "siGit Si",
            3 => "ChatGPT",
            4 => "Claude",
            5 => "Onde",
            _ => "Another provider",
        }
    }
}

impl Display for User {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        write!(f, "User: id: {}, email: {}", self.id, self.email)
    }
}

#[derive(Debug, Serialize, Deserialize)]
pub struct Status {
    pub code: Option<i32>,
    pub message: String,
}

#[derive(Debug, Serialize, Deserialize)]
#[tsync]
pub struct Data {
    pub id: i32,
    pub email: String,
    pub created_at: String,
}

/// This is smbCloud authorization model
/// that is currently tightly coupled with GitHub OAuth model.
#[derive(Debug, Serialize, Deserialize)]
pub struct SmbAuthorization {
    pub message: String,
    pub user: Option<User>,
    pub user_email: Option<GithubEmail>,
    pub user_info: Option<GithubInfo>,
    pub error_code: Option<ErrorCode>,
}

/// TODO: Move to ErrorResponse
#[derive(Debug, Serialize_repr, Deserialize_repr, PartialEq)]
#[repr(u32)]
#[tsync]
pub enum ErrorCode {
    EmailNotFound = 1000,
    EmailUnverified = 1001,
    EmailConfirmationFailed = 1002,
    PasswordNotSet = 1003,
    GithubNotLinked = 1004,
    EmailAlreadyExist = 1005,
    InvalidPassword = 1006,
    HostedMailAccountUnverified = 1007,
}

impl Display for ErrorCode {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            ErrorCode::EmailNotFound => write!(f, "Email not found."),
            ErrorCode::EmailUnverified => write!(f, "Email not verified."),
            ErrorCode::EmailConfirmationFailed => write!(f, "Email confirmation failed."),
            ErrorCode::PasswordNotSet => write!(f, "Password not set."),
            ErrorCode::GithubNotLinked => write!(f, "Github not connected."),
            ErrorCode::EmailAlreadyExist => write!(f, "Email already exists."),
            ErrorCode::InvalidPassword => write!(f, "Invalid password."),
            ErrorCode::HostedMailAccountUnverified => {
                write!(f, "Hosted mail account not fully activated yet.")
            }
        }
    }
}

impl Copy for ErrorCode {}

impl Clone for ErrorCode {
    fn clone(&self) -> Self {
        *self
    }
}

#[derive(Debug, Serialize, Deserialize)]
pub struct GithubInfo {
    pub id: i64,
    pub login: String,
    pub name: String,
    pub avatar_url: String,
    pub html_url: String,
    pub email: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn test_smb_authorization() {
        let smb_authorization = SmbAuthorization {
            message: "test".to_owned(),
            user: None,
            user_email: None,
            user_info: None,
            error_code: Some(ErrorCode::EmailUnverified),
        };
        let json = json!({
            "message": "test",
            "user": null,
            "user_email": null,
            "user_info": null,
            "error_code": 1001,
        });
        assert_eq!(serde_json::to_value(smb_authorization).unwrap(), json);
    }

    fn user_json(extra: serde_json::Value) -> serde_json::Value {
        let mut user = json!({
            "id": 7,
            "email": "person@example.com",
            "created_at": "2026-12-01T10:00:00Z",
            "updated_at": "2026-12-02T10:00:00Z",
            // /v1/me sends much more than this model reads.
            "admin": false,
            "recovery_email_verified": false,
        });
        user.as_object_mut()
            .unwrap()
            .extend(extra.as_object().unwrap().clone());
        user
    }

    #[test]
    fn user_reads_sign_in_methods_in_order() {
        let user: User = serde_json::from_value(user_json(json!({
            "sign_in_methods": [
                { "provider": 0, "connected_at": "2026-12-16T19:06:59Z" },
                { "provider": 4, "connected_at": "2026-12-18T19:06:59Z" },
            ],
        })))
        .unwrap();

        assert_eq!(user.sign_in_summary().as_deref(), Some("GitHub, Claude"));
        assert_eq!(user.sign_in_methods.unwrap()[1].provider, 4);
    }

    #[test]
    fn every_provider_the_api_has_is_named() {
        let user: User = serde_json::from_value(user_json(json!({
            "sign_in_methods": (0..=5)
                .map(|provider| json!({ "provider": provider, "connected_at": "2026-12-18T19:06:59Z" }))
                .collect::<Vec<_>>(),
        })))
        .unwrap();

        assert_eq!(
            user.sign_in_summary().as_deref(),
            Some("GitHub, Google, siGit Si, ChatGPT, Claude, Onde")
        );
    }

    #[test]
    fn user_from_an_api_without_the_field_has_no_summary() {
        let user: User = serde_json::from_value(user_json(json!({}))).unwrap();

        assert!(user.sign_in_methods.is_none());
        assert_eq!(user.sign_in_summary(), None);
    }

    #[test]
    fn user_with_nothing_linked_says_so() {
        let user: User =
            serde_json::from_value(user_json(json!({ "sign_in_methods": [] }))).unwrap();

        assert_eq!(user.sign_in_summary().as_deref(), Some("None linked"));
    }

    #[test]
    fn an_unknown_provider_still_deserializes() {
        let user: User = serde_json::from_value(user_json(json!({
            "sign_in_methods": [
                { "provider": 9, "connected_at": "2026-12-18T19:06:59Z" },
            ],
        })))
        .unwrap();

        assert_eq!(user.sign_in_summary().as_deref(), Some("Another provider"));
    }
}
