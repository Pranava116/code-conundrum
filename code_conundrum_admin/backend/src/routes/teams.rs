use axum::{
    extract::{Path, State},
    routing::{get, post, patch, delete},
    Json, Router,
    middleware
};
use mongodb::bson::{doc, oid::ObjectId};
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use std::str::FromStr;
use chrono::Utc;

use crate::{
    state::AppState,
    error::AppError,
    models::{team::Team, penalty::Penalty, team_round::TeamRound},
    middleware::auth::{authenticate, authorize_admin},
    routes::users::GeneralResponse,
};

#[derive(Serialize)]
pub struct TeamsResponse {
    success: bool,
    message: String,
    data: Vec<Team>,
}

#[derive(Deserialize)]
pub struct UpdateStatusRequest {
    banned: bool,
}

#[derive(Serialize)]
pub struct TeamResponse {
    success: bool,
    message: String,
    data: Option<Team>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")] // Match JS payload
pub struct PenaltyRequest {
    team_id: String,
    round_id: String,
    time_deducted: Option<i32>,
    score_deducted: Option<i32>,
    reason: String,
}

#[derive(Serialize)]
pub struct PenaltiesResponse {
    success: bool,
    message: String,
    data: Vec<Penalty>,
}

pub async fn get_teams(
    State(state): State<Arc<AppState>>,
) -> Result<Json<TeamsResponse>, AppError> {
    let teams_collection = state.db.collection::<Team>("teams");
    let mut cursor = teams_collection.find(doc! {}).await?;
    let mut teams = Vec::new();
    
    use futures::StreamExt;
    while let Some(Ok(team)) = cursor.next().await {
        teams.push(team);
    }

    Ok(Json(TeamsResponse {
        success: true,
        message: "Teams retrieved successfully".into(),
        data: teams,
    }))
}

pub async fn get_banned_teams(
    State(state): State<Arc<AppState>>,
) -> Result<Json<TeamsResponse>, AppError> {
    let teams_collection = state.db.collection::<Team>("teams");
    let mut cursor = teams_collection.find(doc! { "banned": true }).await?;
    let mut teams = Vec::new();
    
    use futures::StreamExt;
    while let Some(Ok(team)) = cursor.next().await {
        teams.push(team);
    }

    Ok(Json(TeamsResponse {
        success: true,
        message: "Banned teams retrieved successfully".into(),
        data: teams,
    }))
}

pub async fn update_team_status(
    State(state): State<Arc<AppState>>,
    Path(team_id): Path<String>,
    Json(payload): Json<UpdateStatusRequest>,
) -> Result<Json<TeamResponse>, AppError> {
    let oid = ObjectId::from_str(&team_id).map_err(|_| AppError::BadRequest("Invalid ID".into()))?;
    
    let update_doc = if payload.banned {
        doc! { 
            "$set": { 
                "banned": true, 
                "bannedAt": mongodb::bson::DateTime::now() 
            } 
        }
    } else {
        doc! { 
            "$set": { "banned": false }, 
            "$unset": { "bannedAt": "" } 
        }
    };

    let teams_collection = state.db.collection::<Team>("teams");
    let options = mongodb::options::FindOneAndUpdateOptions::builder()
        .return_document(mongodb::options::ReturnDocument::After)
        .build();

    let updated_team = teams_collection.find_one_and_update(
        doc! { "_id": oid },
        update_doc,
    ).with_options(options).await?;

    if updated_team.is_none() {
        return Err(AppError::NotFound("Team not found".into()));
    }

    let message = if payload.banned { "Team banned successfully" } else { "Team unbanned successfully" };

    Ok(Json(TeamResponse {
        success: true,
        message: message.into(),
        data: updated_team,
    }))
}

pub async fn penalize_teams(
    State(state): State<Arc<AppState>>,
    Path(team_id_path): Path<String>,
    Json(payload): Json<PenaltyRequest>,
) -> Result<Json<GeneralResponse>, AppError> {
    // teamId comes from path normally in `/:teamId/penalties`, but old_backend body also had it based on schema? 
    // We'll trust the path variable prioritizing over body logic.
    let team_oid = ObjectId::from_str(&team_id_path).map_err(|_| AppError::BadRequest("Invalid Team ID".into()))?;
    let round_oid = ObjectId::from_str(&payload.round_id).map_err(|_| AppError::BadRequest("Invalid Round ID".into()))?;
    
    let teams_collection = state.db.collection::<Team>("teams");
    let team = teams_collection.find_one(doc!{"_id": team_oid}).await?
        .ok_or_else(|| AppError::NotFound("Team not found".into()))?;

    let penalties_collection = state.db.collection::<Penalty>("penalties");
    
    let time_deducted = payload.time_deducted.unwrap_or(0);
    let score_deducted = payload.score_deducted.unwrap_or(0);

    let new_penalty = Penalty {
        id: Some(ObjectId::new()),
        team_id: team_oid,
        round_id: round_oid,
        time_deducted,
        score_deducted,
        reason: payload.reason,
        created_at: Some(mongodb::bson::DateTime::now()),
        updated_at: Some(mongodb::bson::DateTime::now()),
    };

    penalties_collection.insert_one(new_penalty).await?;

    let team_rounds_collection = state.db.collection::<TeamRound>("teamrounds");
    let team_round = team_rounds_collection.find_one(doc!{"teamId": team_oid, "roundId": round_oid}).await?;

    let mut tr_score = 0;
    let mut tr_time = 0;

    if let Some(mut tr) = team_round {
        tr_score = tr.score;
        tr_time = tr.time;
        // Calculate dynamic deductions
        let actual_score_deduction = tr_score.min(score_deducted);
        let actual_time_deduction = tr_time.min(time_deducted);
        
        tr_score -= actual_score_deduction;
        tr_time -= actual_time_deduction;

        team_rounds_collection.update_one(
            doc!{"_id": tr.id.unwrap()},
            doc!{ "$set": { "score": tr_score, "time": tr_time } }
        ).await?;
        
        let mut global_score = team.score.max(0) - actual_score_deduction;
        if global_score < 0 { global_score = 0; }
        
        let mut global_time = team.time.max(0) - actual_time_deduction;
        if global_time < 0 { global_time = 0; }

        teams_collection.update_one(
            doc!{"_id": team_oid},
            doc!{ "$set": { "score": global_score, "time": global_time } }
        ).await?;

    } else {
        // If team round didn't exist, create it with 0
        let new_tr = TeamRound {
            id: Some(ObjectId::new()),
            team_id: team_oid,
            round_id: round_oid,
            score: 0,
            time: 0,
            created_at: Some(mongodb::bson::DateTime::now()),
            updated_at: Some(mongodb::bson::DateTime::now()),
        };
        team_rounds_collection.insert_one(new_tr).await?;
        
        // Deduction on 0 is 0
    }

    Ok(Json(GeneralResponse {
        success: true,
        message: "Penalty applied and scores updated".into(),
    }))
}

pub async fn get_penalized_teams(
    State(state): State<Arc<AppState>>,
) -> Result<Json<PenaltiesResponse>, AppError> {
    let penalties_collection = state.db.collection::<Penalty>("penalties");
    let options = mongodb::options::FindOptions::builder()
        .sort(doc! { "createdAt": -1 })
        .build();
    let mut cursor = penalties_collection.find(doc! {}).with_options(options).await?;
    
    let mut penalties = Vec::new();
    use futures::StreamExt;
    while let Some(Ok(pen)) = cursor.next().await {
        penalties.push(pen);
    }

    Ok(Json(PenaltiesResponse {
        success: true,
        message: "Penalties retrieved successfully".into(),
        data: penalties,
    }))
}

pub async fn delete_penalty(
    State(state): State<Arc<AppState>>,
    Path(penalty_id): Path<String>,
) -> Result<Json<GeneralResponse>, AppError> {
    let penalty_oid = ObjectId::from_str(&penalty_id).map_err(|_| AppError::BadRequest("Invalid Penalty ID".into()))?;
    
    let penalties_collection = state.db.collection::<Penalty>("penalties");
    let penalty = penalties_collection.find_one_and_delete(doc! {"_id": penalty_oid}).await?
        .ok_or_else(|| AppError::NotFound("Penalty not found".into()))?;
        
    let team_id = penalty.team_id;
    let round_id = penalty.round_id;
    let score_deducted = penalty.score_deducted;
    let time_deducted = penalty.time_deducted;

    let team_rounds_collection = state.db.collection::<TeamRound>("teamrounds");
    let teams_collection = state.db.collection::<Team>("teams");

    // Add back to team round
    team_rounds_collection.update_one(
        doc! { "teamId": team_id, "roundId": round_id },
        doc! { "$inc": { "score": score_deducted, "time": time_deducted } }
    ).await?;

    // Add back to global team
    teams_collection.update_one(
        doc! { "_id": team_id },
        doc! { "$inc": { "score": score_deducted, "time": time_deducted } }
    ).await?;

    Ok(Json(GeneralResponse {
        success: true,
        message: "Penalty deleted and scores updated".into(),
    }))
}

pub fn router(state: Arc<AppState>) -> Router<Arc<AppState>> {
    Router::new()
        .route("/", get(get_teams))
        .route("/banned", get(get_banned_teams))
        .route("/:teamId/status", patch(update_team_status))
        .route("/:teamId/penalties", post(penalize_teams))
        .route("/penalties/all", get(get_penalized_teams))
        .route("/penalties/:penaltyId", delete(delete_penalty))
        .route_layer(middleware::from_fn(authorize_admin))
        .route_layer(middleware::from_fn_with_state(state, authenticate))
}
