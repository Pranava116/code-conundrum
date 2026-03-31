use serde::{Serialize, Deserialize};
use mongodb::bson::{oid::ObjectId, DateTime};

#[derive(Debug, Serialize, Deserialize, Clone)]
#[serde(rename_all = "snake_case")]
pub enum MonitoringEventType {
    FullscreenExit,
    TabSwitch,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct MonitoringLog {
    #[serde(rename = "_id", skip_serializing_if = "Option::is_none")]
    pub id: Option<ObjectId>,
    #[serde(rename = "teamId")]
    pub team_id: ObjectId,
    #[serde(rename = "contestId")]
    pub contest_id: String,
    #[serde(rename = "eventType")]
    pub event_type: MonitoringEventType,
    pub timestamp: DateTime,
    #[serde(rename = "ipAddress", skip_serializing_if = "Option::is_none")]
    pub ip_address: Option<String>,
    #[serde(rename = "userAgent", skip_serializing_if = "Option::is_none")]
    pub user_agent: Option<String>,
    #[serde(rename = "createdAt", skip_serializing_if = "Option::is_none")]
    pub created_at: Option<DateTime>,
    #[serde(rename = "updatedAt", skip_serializing_if = "Option::is_none")]
    pub updated_at: Option<DateTime>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct MonitoringSummary {
    #[serde(rename = "_id", skip_serializing_if = "Option::is_none")]
    pub id: Option<ObjectId>,
    #[serde(rename = "teamId")]
    pub team_id: ObjectId,
    #[serde(rename = "contestId")]
    pub contest_id: String,
    #[serde(rename = "fullscreenExitCount")]
    pub fullscreen_exit_count: i32,
    #[serde(rename = "tabSwitchCount")]
    pub tab_switch_count: i32,
    #[serde(default)]
    pub flagged: bool,
    #[serde(rename = "autoBanned", default)]
    pub auto_banned: bool,
    #[serde(rename = "autoBannedAt", skip_serializing_if = "Option::is_none")]
    pub auto_banned_at: Option<DateTime>,
    #[serde(rename = "createdAt", skip_serializing_if = "Option::is_none")]
    pub created_at: Option<DateTime>,
    #[serde(rename = "updatedAt", skip_serializing_if = "Option::is_none")]
    pub updated_at: Option<DateTime>,
}
