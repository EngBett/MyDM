//! Rust mirror of `packages/protocol` (serde, camelCase).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use specta::Type;

use crate::model::MediaKind;

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct CaptureRequest {
    pub url: String,
    pub kind: MediaKind,
    pub page_url: String,
    pub page_title: Option<String>,
    pub filename_hint: Option<String>,
    #[serde(default)]
    pub headers: BTreeMap<String, String>,
    pub format_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ResolveRequest {
    pub url: String,
    pub kind: MediaKind,
    pub page_url: String,
    #[serde(default)]
    pub headers: BTreeMap<String, String>,
}

#[derive(Debug, Deserialize)]
pub struct PairRequest {
    pub code: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PairResponse {
    pub token: String,
    pub app_version: String,
}

#[derive(Debug, Serialize)]
pub struct HealthResponse {
    pub app: &'static str,
    pub version: &'static str,
    pub paired: bool,
}

#[derive(Debug, Serialize)]
pub struct CaptureResponse {
    pub id: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CaptureRules {
    pub enabled: bool,
    pub extensions: Vec<String>,
    pub min_size_kib: u64,
}
