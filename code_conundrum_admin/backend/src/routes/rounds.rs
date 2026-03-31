use axum::{
    extract::{Path, State},
    routing::{get, post, patch, delete},
    Json, Router,
    middleware
};
use mongodb::bson::{doc, oid::ObjectId, DateTime};
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use std::str::FromStr;
use chrono::Utc;

use crate::{
    state::AppState,
    error::AppError,
    models::{
        round::{Round, RoundStatus},
        question::Question,
        submission::Submission,
        penalty::Penalty,
        answer::Answer
    },
    middleware::auth::{authenticate, authorize_admin},
    routes::users::GeneralResponse,
};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateRoundRequest {
    pub round_number: i32,
    pub duration: i32,
    pub status: Option<RoundStatus>,
}

#[derive(Serialize)]
pub struct RoundResponse {
    success: bool,
    message: String,
    data: Round,
}

#[derive(Serialize)]
pub struct RoundsResponse {
    success: bool,
    message: String,
    data: Vec<Round>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateRoundRequest {
    pub round_number: Option<i32>,
    pub duration: Option<i32>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExtendRoundRequest {
    pub extra_seconds: i32,
}

async fn auto_end_expired_live_rounds(state: &Arc<AppState>) -> Result<(), AppError> {
    let rounds_collection = state.db.collection::<Round>("rounds");
    let now = DateTime::now();
    
    rounds_collection.update_many(
        doc! {
            "status": "LIVE",
            "isPaused": false,
            "endTime": { "$ne": mongodb::bson::Bson::Null, "$lte": now }
        },
        doc! {
            "$set": {
                "status": "ENDED",
                "submissionLocked": true,
                "isPaused": false,
                "pauseStartAt": mongodb::bson::Bson::Null
            }
        }
    ).await?;
    
    Ok(())
}

pub async fn create_round(
    State(state): State<Arc<AppState>>,
    Json(payload): Json<CreateRoundRequest>,
) -> Result<Json<RoundResponse>, AppError> {
    let rounds_collection = state.db.collection::<Round>("rounds");

    let existing = rounds_collection.find_one(doc! { "roundNumber": payload.round_number }).await?;
    if existing.is_some() {
        return Err(AppError::BadRequest("Round number already exists".into()));
    }

    let new_round = Round {
        id: Some(ObjectId::new()),
        round_number: payload.round_number,
        duration: payload.duration,
        status: payload.status.unwrap_or(RoundStatus::DRAFT),
        start_time: None,
        end_time: None,
        is_paused: false,
        pause_start_at: None,
        total_pause_duration: 0,
        submission_locked: false,
        created_at: Some(DateTime::now()),
        updated_at: Some(DateTime::now()),
    };

    rounds_collection.insert_one(new_round.clone()).await?;

    Ok(Json(RoundResponse {
        success: true,
        message: "Round successfully created".into(),
        data: new_round,
    }))
}

pub async fn get_rounds(
    State(state): State<Arc<AppState>>,
) -> Result<Json<RoundsResponse>, AppError> {
    auto_end_expired_live_rounds(&state).await?;
    
    let rounds_collection = state.db.collection::<Round>("rounds");
    let options = mongodb::options::FindOptions::builder()
        .sort(doc! { "createdAt": -1 })
        .build();
    let mut cursor = rounds_collection.find(doc! {}).with_options(options).await?;
    let mut rounds = Vec::new();
    
    use futures::StreamExt;
    while let Some(Ok(round)) = cursor.next().await {
        rounds.push(round);
    }

    Ok(Json(RoundsResponse {
        success: true,
        message: "Successfully retrieved rounds".into(),
        data: rounds,
    }))
}

pub async fn get_round_by_id(
    State(state): State<Arc<AppState>>,
    Path(round_id): Path<String>,
) -> Result<Json<RoundResponse>, AppError> {
    auto_end_expired_live_rounds(&state).await?;

    let round_oid = ObjectId::from_str(&round_id).map_err(|_| AppError::BadRequest("Invalid Round ID".into()))?;
    let rounds_collection = state.db.collection::<Round>("rounds");

    let round = rounds_collection.find_one(doc! { "_id": round_oid }).await?
        .ok_or_else(|| AppError::NotFound("Round not found".into()))?;

    Ok(Json(RoundResponse {
        success: true,
        message: "Successfully retrieved round".into(),
        data: round,
    }))
}

pub async fn update_round(
    State(state): State<Arc<AppState>>,
    Path(round_id): Path<String>,
    Json(payload): Json<UpdateRoundRequest>,
) -> Result<Json<RoundResponse>, AppError> {
    let round_oid = ObjectId::from_str(&round_id).map_err(|_| AppError::BadRequest("Invalid ID".into()))?;
    let rounds_collection = state.db.collection::<Round>("rounds");

    let round = rounds_collection.find_one(doc! { "_id": round_oid }).await?
        .ok_or_else(|| AppError::NotFound("Round not found".into()))?;

    if matches!(round.status, RoundStatus::LIVE) {
        return Err(AppError::BadRequest("Cannot edit a LIVE round".into()));
    }

    if let Some(r_no) = payload.round_number {
        if r_no != round.round_number {
            let existing = rounds_collection.find_one(doc! { 
                "roundNumber": r_no, 
                "_id": { "$ne": round_oid } 
            }).await?;
            if existing.is_some() {
                return Err(AppError::BadRequest("Round number already exists".into()));
            }
        }
    }

    let mut update_doc = doc! {};
    if let Some(r_no) = payload.round_number {
        update_doc.insert("roundNumber", r_no);
    }
    if let Some(dur) = payload.duration {
        update_doc.insert("duration", dur);
    }

    if update_doc.is_empty() {
        return Ok(Json(RoundResponse {
            success: true,
            message: "No changes made".into(),
            data: round,
        }));
    }

    let options = mongodb::options::FindOneAndUpdateOptions::builder()
        .return_document(mongodb::options::ReturnDocument::After)
        .build();

    let updated = rounds_collection.find_one_and_update(
        doc! { "_id": round_oid },
        doc! { "$set": update_doc },
    ).with_options(options).await?
    .ok_or_else(|| AppError::InternalServerError("Failed to update round".into()))?;

    Ok(Json(RoundResponse {
        success: true,
        message: "Round updated successfully".into(),
        data: updated,
    }))
}

pub async fn start_round(
    State(state): State<Arc<AppState>>,
    Path(round_id): Path<String>,
) -> Result<Json<RoundResponse>, AppError> {
    let round_oid = ObjectId::from_str(&round_id).map_err(|_| AppError::BadRequest("Invalid ID".into()))?;
    let rounds_collection = state.db.collection::<Round>("rounds");

    let round = rounds_collection.find_one(doc! { "_id": round_oid }).await?
        .ok_or_else(|| AppError::NotFound("Round not found".into()))?;

    let any_live = rounds_collection.find_one(doc! { "status": "LIVE" }).await?;
    if any_live.is_some() {
        return Err(AppError::BadRequest("Cannot start a round while another is ongoing".into()));
    }

    let pre_start_delay_ms = 10 * 1000;
    let now = Utc::now().timestamp_millis();
    let planned_start_ms = now + pre_start_delay_ms;

    let start_time = DateTime::from_millis(planned_start_ms);
    let end_time = DateTime::from_millis(planned_start_ms + (round.duration as i64 * 1000));

    let options = mongodb::options::FindOneAndUpdateOptions::builder()
        .return_document(mongodb::options::ReturnDocument::After)
        .build();

    let updated = rounds_collection.find_one_and_update(
        doc! { "_id": round_oid },
        doc! { "$set": {
            "status": "LIVE",
            "startTime": start_time,
            "endTime": end_time
        } },
    ).with_options(options).await?
    .ok_or_else(|| AppError::InternalServerError("Failed to start round".into()))?;

    Ok(Json(RoundResponse {
        success: true,
        message: "Round has started".into(),
        data: updated,
    }))
}

// Keeping it brief, porting remainder of simple actions...
pub async fn end_round(
    State(state): State<Arc<AppState>>,
    Path(round_id): Path<String>,
) -> Result<Json<GeneralResponse>, AppError> {
    let round_oid = ObjectId::from_str(&round_id).map_err(|_| AppError::BadRequest("Invalid ID".into()))?;
    let rounds_collection = state.db.collection::<Round>("rounds");

    let round = rounds_collection.find_one(doc! { "_id": round_oid }).await?
        .ok_or_else(|| AppError::NotFound("Round not found".into()))?;

    if !matches!(round.status, RoundStatus::LIVE) {
        return Err(AppError::BadRequest("Only LIVE rounds can be ended".into()));
    }

    rounds_collection.update_one(
        doc! { "_id": round_oid },
        doc! { "$set": {
            "status": "ENDED",
            "endTime": DateTime::now(),
            "submissionLocked": true
        } }
    ).await?;

    Ok(Json(GeneralResponse {
        success: true,
        message: "Round ended successfully".into(),
    }))
}

pub fn router(state: Arc<AppState>) -> Router<Arc<AppState>> {
    Router::new()
        .route("/", post(create_round).get(get_rounds))
        .route("/:roundId", get(get_round_by_id).patch(update_round))
        // Control operations requiring admin
        .route("/:roundId/start", post(start_round))
        .route("/:roundId/end", post(end_round))
        .route_layer(middleware::from_fn(authorize_admin))
        .route_layer(middleware::from_fn_with_state(state, authenticate))
}
