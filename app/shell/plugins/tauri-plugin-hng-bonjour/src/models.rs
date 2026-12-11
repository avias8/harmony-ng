use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BrowseRequest {
    pub timeout_ms: u64,
}

/// One Hub as the Swift side reports it.
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct BonjourHub {
    /// Bonjour instance name.
    pub instance: String,
    /// `http://<ipv4>:<port>` from the resolved connection.
    pub origin: String,
    /// TXT record, keys lower-cased.
    pub txt: std::collections::HashMap<String, String>,
}

#[derive(Debug, Deserialize)]
pub struct BrowseResponse {
    pub hubs: Vec<BonjourHub>,
}
