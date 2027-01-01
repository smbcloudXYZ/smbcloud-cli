//! Account onboarding: what a person says about themselves, and what they can
//! do next.

use serde::{Deserialize, Serialize};
use serde_repr::{Deserialize_repr, Serialize_repr};

/// What the account is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize_repr, Deserialize_repr)]
#[repr(u8)]
pub enum Purpose {
    Personal = 0,
    Business = 1,
    Project = 2,
    Signups = 3,
    Looking = 4,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize_repr, Deserialize_repr)]
#[repr(u8)]
pub enum TeamSize {
    Solo = 0,
    UpTo10 = 1,
    UpTo50 = 2,
    Over50 = 3,
}

/// The email service in use today.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize_repr, Deserialize_repr)]
#[repr(u8)]
pub enum CurrentProvider {
    GoogleWorkspace = 0,
    Microsoft365 = 1,
    FreeMail = 2,
    Other = 3,
    None = 4,
}

/// What the person wants to do first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize_repr, Deserialize_repr)]
#[repr(u8)]
pub enum FirstProduct {
    Deploy = 0,
    Auth = 1,
    Email = 2,
    Domain = 3,
    Database = 4,
    Unsure = 5,
}

/// One thing to do next.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OnboardingStep {
    pub key: String,
    pub title: String,
    pub done: bool,
    /// Only the person can do it, in the console.
    pub person_only: bool,
    /// The `smb --mcp` tool that does it, when one does.
    pub tool: Option<String>,
    /// The `smb` command that does it, when one does.
    pub command: Option<String>,
    /// The console page for it.
    pub url: String,
}

/// The answers so far, what is still open and the next steps.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Onboarding {
    pub full_name: Option<String>,
    pub purpose: Option<Purpose>,
    pub company_name: Option<String>,
    pub website: Option<String>,
    pub current_provider: Option<CurrentProvider>,
    pub team_size: Option<TeamSize>,
    pub building: Option<String>,
    pub first_product: Option<FirstProduct>,
    /// The person's number, which is for calls only. Read it to say whether one
    /// was given; do not pass it on.
    #[serde(default, skip_serializing)]
    pub call_phone: Option<String>,
    pub skipped: bool,
    /// Whether nothing was answered or skipped yet.
    pub prompt: bool,
    #[serde(default)]
    pub open_questions: Vec<String>,
    pub getting_started_hidden: bool,
    #[serde(default)]
    pub steps: Vec<OnboardingStep>,
}

/// The answers to save. Fields left out are not sent, so they keep their value.
/// The phone number and permission to email are the person's to set in the
/// console, so they are not here.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct OnboardingInput {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub full_name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub purpose: Option<Purpose>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub company_name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub website: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub current_provider: Option<CurrentProvider>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub team_size: Option<TeamSize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub building: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub first_product: Option<FirstProduct>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub skipped: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub getting_started_hidden: Option<bool>,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn answer() -> &'static str {
        r#"{"full_name":"Ada","purpose":1,"company_name":null,"website":null,
            "current_provider":null,"team_size":0,"building":null,"first_product":0,
            "call_phone":"+46 70 000 00 00","contact_permission":false,
            "skipped":false,"prompt":false,"open_questions":["website"],
            "getting_started_hidden":false,
            "steps":[{"key":"deploy","title":"Deploy an app","done":false,
                      "person_only":false,"tool":"deploy","command":"smb deploy",
                      "url":"https://console.smbcloud.xyz/projects/1/apps"}]}"#
    }

    #[test]
    fn integers_become_answers_and_the_phone_is_never_passed_on() {
        let onboarding: Onboarding = serde_json::from_str(answer()).unwrap();
        assert_eq!(onboarding.purpose, Some(Purpose::Business));
        assert_eq!(onboarding.team_size, Some(TeamSize::Solo));
        assert_eq!(onboarding.first_product, Some(FirstProduct::Deploy));

        let shown = serde_json::to_string(&onboarding).unwrap();
        assert!(!shown.contains("+46"), "{shown}");
        assert!(!shown.contains("call_phone"), "{shown}");
    }

    #[test]
    fn only_given_answers_are_sent() {
        let input = OnboardingInput {
            first_product: Some(FirstProduct::Email),
            ..Default::default()
        };
        assert_eq!(
            serde_json::to_string(&input).unwrap(),
            r#"{"first_product":2}"#
        );
    }
}
