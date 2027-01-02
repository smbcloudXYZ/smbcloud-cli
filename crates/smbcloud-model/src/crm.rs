use serde::{Deserialize, Serialize};
use serde_json::Value;

/// One team's smbCloud CRM.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Crm {
    pub id: String,
    pub name: String,
    /// Its custom domain, if the team set one.
    #[serde(default)]
    pub host: Option<String>,
    pub project_id: i64,
    pub tenant_id: i64,
    /// Whether the signed-in person is an owner or admin of its team.
    pub can_manage: bool,
    /// Whether the team has a plan. Without one the CRM is read only.
    pub active: bool,
}

/// A managed project, and what stops it from having a CRM.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CrmProject {
    pub project_id: i64,
    pub project_name: String,
    pub tenant_id: i64,
    pub tenant_name: String,
    #[serde(default)]
    pub auth_app_name: Option<String>,
    /// `None` when a CRM can be created for it.
    #[serde(default)]
    pub blocker: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CrmSetting {
    pub key: String,
    pub label: String,
    pub description: String,
    #[serde(rename = "type")]
    pub kind: String,
    /// A change has to be confirmed.
    pub danger: bool,
    #[serde(default)]
    pub value: Value,
    #[serde(default)]
    pub min: Option<i64>,
    #[serde(default)]
    pub max: Option<i64>,
}

/// What a lead sync changed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CrmSync {
    pub created: u64,
    pub verified: u64,
    pub closed: u64,
    pub reopened: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct CrmCreate {
    pub project_id: i64,
    pub name: String,
    /// The team says it may contact its own users about its product.
    pub confirm_contact: bool,
}
