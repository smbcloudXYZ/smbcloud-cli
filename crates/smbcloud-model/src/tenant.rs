use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_repr::{Deserialize_repr, Serialize_repr};
use std::fmt::Display;
use tsync::tsync;

/// Personal — bootstrapped on signup, one per user, never created/deleted via
/// the API. Organization — a team workspace created explicitly.
#[derive(Deserialize_repr, Serialize_repr, Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(u8)]
#[tsync]
pub enum TenantKind {
    #[default]
    Personal = 0,
    Organization = 1,
}

impl Display for TenantKind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            TenantKind::Personal => write!(f, "personal"),
            TenantKind::Organization => write!(f, "organization"),
        }
    }
}

/// The current user's role within a tenant, as returned alongside the tenant
/// in list/show responses (kept off the bare `Tenant` record itself).
#[derive(Deserialize_repr, Serialize_repr, Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
#[tsync]
pub enum TenantRole {
    Owner = 0,
    Admin = 1,
    Member = 2,
}

/// The role names clients accept, in the order of their integers.
pub const MEMBER_ROLES: [&str; 3] = ["owner", "admin", "member"];

impl std::str::FromStr for TenantRole {
    type Err = String;

    fn from_str(name: &str) -> Result<Self, Self::Err> {
        match name {
            "owner" => Ok(TenantRole::Owner),
            "admin" => Ok(TenantRole::Admin),
            "member" => Ok(TenantRole::Member),
            other => Err(format!(
                "Unknown role \"{other}\". Use owner, admin or member."
            )),
        }
    }
}

impl Display for TenantRole {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            TenantRole::Owner => write!(f, "owner"),
            TenantRole::Admin => write!(f, "admin"),
            TenantRole::Member => write!(f, "member"),
        }
    }
}

#[derive(Serialize, Deserialize, Debug, Clone)]
#[tsync]
pub struct TenantProject {
    pub id: i32,
    pub name: String,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
#[tsync]
pub struct Tenant {
    pub id: i64,
    pub name: String,
    pub slug: String,
    pub kind: TenantKind,
    /// The requesting user's role in this tenant.
    pub role: TenantRole,
    pub projects_count: i64,
    pub default_project: Option<TenantProject>,
    /// Whether this is the tenant currently selected for the CLI session.
    #[serde(default)]
    pub current: bool,
    /// smbCloud's own team. Incubated services are open to it by default.
    #[serde(default)]
    pub internal: bool,
    /// Incubated services this team may use, such as `run` or `flags`. A team
    /// that is not let in gets a 403 from those endpoints.
    #[serde(default)]
    pub incubated_services: Vec<String>,
    pub created_at: DateTime<Utc>,
}

impl Display for Tenant {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "ID: {}, Name: {}", self.id, self.name)
    }
}

/// One person in a tenant.
#[derive(Serialize, Deserialize, Debug, Clone)]
#[tsync]
pub struct TenantMember {
    pub user_id: i64,
    pub email: String,
    pub role: TenantRole,
    /// Whether this is the signed-in user.
    pub is_you: bool,
}

/// What removing a member changes, and what it leaves for a person to do.
#[derive(Serialize, Deserialize, Debug, Clone)]
#[tsync]
pub struct TenantMemberRemoval {
    /// Projects whose owner moves to another owner of the tenant.
    pub projects: Vec<TenantMemberProject>,
    /// Tokens the person created. They keep working until revoked.
    pub ci_tokens: Vec<TenantMemberToken>,
    pub deploy_tokens: Vec<TenantMemberToken>,
    /// Mailboxes assigned to the person. These stay theirs.
    pub mailboxes: Vec<String>,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
#[tsync]
pub struct TenantMemberProject {
    pub id: i64,
    pub name: String,
    /// CI deploys of this project sign in to a server as its owner, so the new
    /// owner's SSH key has to be there.
    pub ssh_deploys: bool,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
#[tsync]
pub struct TenantMemberToken {
    pub id: i64,
    pub name: String,
}

/// Where a transfer of a tenant stands. Pending and accepted are open.
#[derive(Deserialize_repr, Serialize_repr, Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
#[tsync]
pub enum TenantTransferStatus {
    Pending = 0,
    Accepted = 1,
    Completed = 2,
    Cancelled = 3,
    Expired = 4,
}

impl Display for TenantTransferStatus {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            TenantTransferStatus::Pending => write!(f, "pending"),
            TenantTransferStatus::Accepted => write!(f, "accepted"),
            TenantTransferStatus::Completed => write!(f, "completed"),
            TenantTransferStatus::Cancelled => write!(f, "cancelled"),
            TenantTransferStatus::Expired => write!(f, "expired"),
        }
    }
}

/// What the person handing a tenant over is afterwards.
#[derive(Deserialize_repr, Serialize_repr, Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(u8)]
#[tsync]
pub enum OldOwnerAfter {
    #[default]
    Member = 0,
    Removed = 1,
}

/// The names clients accept, in the order of their integers.
pub const OLD_OWNER_AFTER: [&str; 2] = ["member", "removed"];

impl std::str::FromStr for OldOwnerAfter {
    type Err = String;

    fn from_str(name: &str) -> Result<Self, Self::Err> {
        match name {
            "member" => Ok(OldOwnerAfter::Member),
            "removed" => Ok(OldOwnerAfter::Removed),
            other => Err(format!(
                "Unknown choice \"{other}\". Use member or removed."
            )),
        }
    }
}

impl Display for OldOwnerAfter {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            OldOwnerAfter::Member => write!(f, "member"),
            OldOwnerAfter::Removed => write!(f, "removed"),
        }
    }
}

/// A tenant being handed to a new owner.
#[derive(Serialize, Deserialize, Debug, Clone)]
#[tsync]
pub struct TenantTransfer {
    pub id: i64,
    pub tenant_id: i64,
    pub tenant_name: String,
    pub from_email: String,
    pub to_email: String,
    pub old_owner_after: OldOwnerAfter,
    pub status: TenantTransferStatus,
    pub expires_at: DateTime<Utc>,
    /// Whether the signed-in user is the one it is offered to.
    pub is_recipient: bool,
}

/// Payload for creating an organization tenant. Personal tenants are
/// bootstrapped on signup and can't be created through this endpoint.
#[derive(Serialize, Deserialize, Debug, Clone)]
#[tsync]
pub struct TenantCreate {
    pub name: String,
}

#[derive(Serialize, Deserialize, Debug, Clone, Default)]
#[tsync]
pub struct TenantUpdate {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
}

impl TenantUpdate {
    pub fn is_empty(&self) -> bool {
        self.name.is_none()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn test_tenant_create() {
        let tenant_create = TenantCreate {
            name: "Acme".to_owned(),
        };
        let json = json!({ "name": "Acme" });
        assert_eq!(serde_json::to_value(tenant_create).unwrap(), json);
    }

    #[test]
    fn test_tenant_member_reads_the_api_row() {
        let member: TenantMember = serde_json::from_value(json!({
            "user_id": 7,
            "email": "someone@example.com",
            "role": 1,
            "is_you": false
        }))
        .unwrap();
        assert_eq!(member.role, TenantRole::Admin);
    }

    #[test]
    fn test_tenant_transfer_reads_the_api_body() {
        let transfer: TenantTransfer = serde_json::from_value(json!({
            "id": 3,
            "tenant_id": 7,
            "tenant_name": "Acme",
            "from_email": "owner@example.com",
            "to_email": "next@example.com",
            "old_owner_after": 1,
            "status": 1,
            "expires_at": "2027-01-07T10:00:00.000Z",
            "is_recipient": true
        }))
        .unwrap();
        assert_eq!(transfer.status, TenantTransferStatus::Accepted);
        assert_eq!(transfer.old_owner_after, OldOwnerAfter::Removed);
    }

    #[test]
    fn test_tenant_update_is_empty() {
        assert!(TenantUpdate::default().is_empty());
        assert!(!TenantUpdate {
            name: Some("Acme".to_owned())
        }
        .is_empty());
    }
}
