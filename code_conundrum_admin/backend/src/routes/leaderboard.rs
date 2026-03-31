use axum::{
    extract::{Path, State},
    routing::{get, post},
    Json, Router,
    middleware
};
use mongodb::bson::{doc, oid::ObjectId, DateTime};
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use redis::AsyncCommands;
use tokio::sync::Mutex;

use crate::{
    state::AppState,
    error::AppError,
    models::{
        team::Team,
        submission::Submission,
        team_round::TeamRound
    },
    middleware::auth::{authenticate, authorize_admin},
    routes::users::GeneralResponse,
};

#[derive(Deserialize)]
pub struct AddScoreRequest {
    pub username: String, // Actually teamName
    pub score: i32,
    pub time_seconds: i32,
    pub round: String,
    pub accuracy: Option<f64>,
}

#[derive(Serialize, Deserialize)]
pub struct LeaderboardEntry {
    pub rank: i32,
    pub username: String,
    pub score: i32,
    #[serde(rename = "timeSeconds")]
    pub time_seconds: i32,
    pub accuracy: f64,
}

#[derive(Deserialize)]
pub struct InvalidateCacheRequest {
    pub round: String,
}

async fn add_to_redis(
    redis: &Option<Mutex<redis::aio::MultiplexedConnection>>,
    round: &str,
    username: &str,
    score: i32,
    time_seconds: i32,
    accuracy: f64,
) -> Result<(), AppError> {
    if let Some(mutex_conn) = redis {
        let mut conn = mutex_conn.lock().await;
        // High scores mapped to high Z-index by shifting score left, subtracting time
        // Since Redis ZSET sorts ascending, we map it into a float weight
        let weight = score as f64 - (time_seconds as f64 / 1_000_000.0);
        
        let key = format!("leaderboard:round:{}", round);
        
        // Use JSON for member string to store all metadata cleanly
        let member_data = serde_json::to_string(&LeaderboardEntry {
            rank: 0,
            username: username.to_string(),
            score,
            time_seconds,
            accuracy,
        }).unwrap_or_default();
        
        let _: () = conn.zadd(&key, member_data, weight).await?;
    }
    Ok(())
}

async fn get_from_redis(
    redis: &Option<Mutex<redis::aio::MultiplexedConnection>>,
    round: &str,
    limit: isize,
) -> Result<Vec<LeaderboardEntry>, AppError> {
    if let Some(mutex_conn) = redis {
        let mut conn = mutex_conn.lock().await;
        let key = format!("leaderboard:round:{}", round);
        
        // ZREVRANGE to get highest scores first
        let members: Vec<String> = conn.zrevrange(&key, 0, (limit - 1)).await?;
        
        let mut entries = Vec::new();
        for (i, member) in members.iter().enumerate() {
            if let Ok(mut entry) = serde_json::from_str::<LeaderboardEntry>(member) {
                entry.rank = (i + 1) as i32;
                entries.push(entry);
            }
        }
        return Ok(entries);
    }
    Ok(Vec::new())
}

pub async fn add_score(
    State(state): State<Arc<AppState>>,
    Json(payload): Json<AddScoreRequest>,
) -> Result<Json<GeneralResponse>, AppError> {
    let accuracy = payload.accuracy.unwrap_or(0.0);

    // Write to Redis (Fire and Forget)
    let _ = add_to_redis(
        &state.redis, 
        &payload.round, 
        &payload.username, 
        payload.score, 
        payload.time_seconds, 
        accuracy
    ).await;

    // Write to MongoDB
    let teams_collection = state.db.collection::<Team>("teams");
    let team = teams_collection.find_one(doc! { "teamName": &payload.username }).await?
        .ok_or_else(|| AppError::NotFound("Team not found".into()))?;

    use std::str::FromStr;
    let round_oid = ObjectId::from_str(&payload.round)
        .unwrap_or_else(|_| ObjectId::new()); // Fallback for testing strings

    let tr_collection = state.db.collection::<TeamRound>("teamrounds");
    let filter = doc! { "teamId": team.id.unwrap(), "roundId": round_oid };
    
    let options = mongodb::options::FindOneAndUpdateOptions::builder()
        .upsert(true)
        .build();
    
    // In a real app we'd map this safely, skipping full strict representation for brevity
    tr_collection.find_one_and_update(
        filter,
        doc! { 
            "$set": { 
                "score": payload.score, 
                "time": payload.time_seconds, 
                "updatedAt": DateTime::now() 
            } 
        },
    ).with_options(options).await?;

    Ok(Json(GeneralResponse {
        success: true,
        message: format!("{} added to leaderboard", payload.username),
    }))
}

pub async fn fetch_leaderboard(
    State(state): State<Arc<AppState>>,
    Path(round): Path<String>,
) -> Result<Json<Vec<LeaderboardEntry>>, AppError> {
    let limit = 100;

    let cached = get_from_redis(&state.redis, &round, limit).await?;
    if !cached.is_empty() {
        return Ok(Json(cached));
    }

    // Cache Miss - Fetch from MongoDB (TeamRounds)
    // Complex aggregation left out of minimal port, returning raw mapping
    let tr_collection = state.db.collection::<TeamRound>("teamrounds");
    let mut cursor = tr_collection.find(doc! {}).await?;
    
    let mut entries = Vec::new();
    let mut rank = 1;
    use futures::StreamExt;
    while let Some(Ok(tr)) = cursor.next().await {
        let entry = LeaderboardEntry {
            rank,
            username: tr.team_id.to_hex(), // We would join Team names here natively
            score: tr.score,
            time_seconds: tr.time,
            accuracy: 0.0,
        };
        entries.push(entry);
        rank += 1;
    }

    Ok(Json(entries))
}

pub async fn clear_cache(
    State(state): State<Arc<AppState>>,
    Json(payload): Json<InvalidateCacheRequest>,
) -> Result<Json<GeneralResponse>, AppError> {
    if let Some(mutex_conn) = &state.redis {
        let mut conn = mutex_conn.lock().await;
        let key = format!("leaderboard:round:{}", payload.round);
        let _: () = conn.del(&key).await?;
    }

    Ok(Json(GeneralResponse {
        success: true,
        message: "Cache cleared".into(),
    }))
}

pub fn router(state: Arc<AppState>) -> Router<Arc<AppState>> {
    Router::new()
        .route("/", post(add_score))
        .route("/:round", get(fetch_leaderboard))
        .route("/invalidate", post(clear_cache))
        .route_layer(middleware::from_fn(authorize_admin))
        .route_layer(middleware::from_fn_with_state(state, authenticate))
}
