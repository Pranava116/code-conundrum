use serde::{Serialize, Deserialize};
use mongodb::bson::{oid::ObjectId, DateTime};

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct Penalty {
    #[serde(rename = "_id", skip_serializing_if = "Option::is_none")]
    pub id: Option<ObjectId>,
    #[serde(rename = "teamId")]
    pub team_id: ObjectId,
    #[serde(rename = "roundId")]
    pub round_id: ObjectId,
    #[serde(rename = "timeDeducted")]
    pub time_deducted: i32,
    #[serde(rename = "scoreDeducted")]
    pub score_deducted: i32,
    pub reason: String,
    #[serde(rename = "createdAt", skip_serializing_if = "Option::is_none")]
    pub created_at: Option<DateTime>,
    #[serde(rename = "updatedAt", skip_serializing_if = "Option::is_none")]
    pub updated_at: Option<DateTime>,
}
