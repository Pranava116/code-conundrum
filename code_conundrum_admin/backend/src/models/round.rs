use serde::{Serialize, Deserialize};
use mongodb::bson::{oid::ObjectId, DateTime};

#[derive(Debug, Serialize, Deserialize, Clone)]
pub enum RoundStatus {
    DRAFT,
    LIVE,
    ENDED,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct Round {
    #[serde(rename = "_id", skip_serializing_if = "Option::is_none")]
    pub id: Option<ObjectId>,
    #[serde(rename = "roundNumber")]
    pub round_number: i32,
    pub duration: i32,
    pub status: RoundStatus,
    #[serde(rename = "startTime", skip_serializing_if = "Option::is_none")]
    pub start_time: Option<DateTime>,
    #[serde(rename = "endTime", skip_serializing_if = "Option::is_none")]
    pub end_time: Option<DateTime>,
    #[serde(rename = "isPaused")]
    pub is_paused: bool,
    #[serde(rename = "pauseStartAt", skip_serializing_if = "Option::is_none")]
    pub pause_start_at: Option<DateTime>,
    #[serde(rename = "totalPauseDuration")]
    pub total_pause_duration: i32,
    #[serde(rename = "submissionLocked")]
    pub submission_locked: bool,
    #[serde(rename = "createdAt", skip_serializing_if = "Option::is_none")]
    pub created_at: Option<DateTime>,
    #[serde(rename = "updatedAt", skip_serializing_if = "Option::is_none")]
    pub updated_at: Option<DateTime>,
}
