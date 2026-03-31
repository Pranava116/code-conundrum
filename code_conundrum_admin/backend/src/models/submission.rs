use serde::{Serialize, Deserialize};
use mongodb::bson::{oid::ObjectId, DateTime};

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct Submission {
    #[serde(rename = "_id", skip_serializing_if = "Option::is_none")]
    pub id: Option<ObjectId>,
    #[serde(rename = "teamId")]
    pub team_id: ObjectId,
    #[serde(rename = "roundId")]
    pub round_id: ObjectId,
    #[serde(rename = "questionsSolved")]
    pub questions_solved: i32,
    #[serde(rename = "timeSeconds")]
    pub time_seconds: i32,
    #[serde(rename = "submittedAt")]
    pub submitted_at: DateTime,
    pub accuracy: f64,
    #[serde(rename = "createdAt", skip_serializing_if = "Option::is_none")]
    pub created_at: Option<DateTime>,
    #[serde(rename = "updatedAt", skip_serializing_if = "Option::is_none")]
    pub updated_at: Option<DateTime>,
}
