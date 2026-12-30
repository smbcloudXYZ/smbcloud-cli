use serde::{Deserialize, Serialize};

/// A project's smbCloud Storage app. The server key is never part of this
/// type, only its last four characters.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StorageApp {
    pub id: String,
    pub project_id: i64,
    pub name: String,
    /// 0 is active.
    pub status: i32,
    #[serde(default)]
    pub server_key_last4: Option<String>,
    #[serde(default)]
    pub buckets: Vec<StorageBucket>,
    #[serde(default)]
    pub scopes: Vec<StorageScope>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StorageBucket {
    pub name: String,
    pub objects: i64,
    pub bytes: i64,
}

/// Files that share chunks. `logical_bytes` is what the files add up to,
/// `stored_bytes` what is kept after deduplication and compression.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StorageScope {
    pub name: String,
    /// `None` means the default quota.
    #[serde(default)]
    pub quota_bytes: Option<i64>,
    pub logical_bytes: i64,
    pub stored_bytes: i64,
}

/// A new server key, shown once.
#[derive(Clone, Deserialize)]
pub struct StorageServerKey {
    pub server_key: String,
}

impl std::fmt::Debug for StorageServerKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("StorageServerKey(<redacted>)")
    }
}
