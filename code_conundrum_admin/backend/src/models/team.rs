use serde::{Serialize, Deserialize};
use mongodb::bson::{oid::ObjectId, DateTime};

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct Team {
    #[serde(rename = "_id", skip_serializing_if = "Option::is_none")]
    pub id: Option<ObjectId>,
    #[serde(rename = "teamName")]
    pub team_name: String,
    #[serde(rename = "teamMembers")]
    pub team_members: Vec<String>,
    #[serde(default)]
    pub banned: bool,
    #[serde(rename = "bannedAt", skip_serializing_if = "Option::is_none")]
    pub banned_at: Option<DateTime>,
    #[serde(default)]
    pub score: i32,
    #[serde(default)]
    pub time: i32,
    #[serde(rename = "createdAt", skip_serializing_if = "Option::is_none")]
    pub created_at: Option<DateTime>,
    #[serde(rename = "updatedAt", skip_serializing_if = "Option::is_none")]
    pub updated_at: Option<DateTime>,
}
