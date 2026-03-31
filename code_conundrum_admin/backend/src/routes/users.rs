use axum::{
    extract::{Path, State},
    http::StatusCode,
    routing::{get, post, delete},
    Json, Router,
    middleware
};
use axum_extra::extract::cookie::{Cookie, CookieJar};
use mongodb::bson::{doc, oid::ObjectId};
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use std::str::FromStr;
use bcrypt::verify;

use crate::{
    state::AppState,
    error::AppError,
    models::{user::{User, UserRole}, team::Team},
    middleware::auth::{authenticate, authorize_admin},
    utils::jwt::create_token,
};

#[derive(Deserialize)]
pub struct LoginRequest {
    email: String,
    password: String,
}

#[derive(Serialize)]
pub struct LoginResponse {
    success: bool,
    message: String,
    user: UserResponse,
}

#[derive(Serialize)]
pub struct UserResponse {
    id: String,
    email: String,
    role: UserRole,
    team: Option<Team>,
}

#[derive(Serialize)]
pub struct GeneralResponse {
    success: bool,
    message: String,
}

#[derive(Serialize)]
pub struct UsersListResponse {
    success: bool,
    data: Vec<User>,
}

pub async fn login_user(
    State(state): State<Arc<AppState>>,
    jar: CookieJar,
    Json(payload): Json<LoginRequest>,
) -> Result<(CookieJar, Json<LoginResponse>), AppError> {
    let users_collection = state.db.collection::<User>("users");
    let teams_collection = state.db.collection::<Team>("teams");

    let mut existing_user = users_collection.find_one(doc! { "email": &payload.email }).await?;

    if existing_user.is_none() {
        let team = teams_collection.find_one(doc! { "teamName": &payload.email }).await?;
        if let Some(t) = team {
            existing_user = users_collection.find_one(doc! { "teamId": t.id.unwrap() }).await?;
        }
    }

    let user = existing_user.ok_or_else(|| AppError::Unauthorized("Invalid credentials".into()))?;

    let valid_password = verify(&payload.password, &user.password)
        .map_err(|_| AppError::InternalServerError("Bcrypt error".into()))?;

    if !valid_password {
        return Err(AppError::Unauthorized("Invalid credentials".into()));
    }

    if user.banned {
        return Err(AppError::Forbidden("This account has been banned".into()));
    }

    if let UserRole::TEAM = user.role {
        if let Some(team_id) = user.team_id {
            if let Some(t) = teams_collection.find_one(doc! { "_id": team_id }).await? {
                if t.banned {
                    return Err(AppError::Forbidden("This team has been banned".into()));
                }
            }
        }
    }

    let user_id_str = user.id.unwrap().to_string();
    let secret = std::env::var("JWT_SECRET").unwrap_or_else(|_| "secret".into());
    let token = create_token(&user_id_str, &secret)
        .map_err(|_| AppError::InternalServerError("Failed to create token".into()))?;

    let cookie = Cookie::build(("jwt", token))
        .http_only(true)
        .same_site(axum_extra::extract::cookie::SameSite::Strict)
        .path("/")
        .build();

    let mut team_info = None;
    if let UserRole::TEAM = user.role {
        if let Some(team_id) = user.team_id {
            team_info = teams_collection.find_one(doc! { "_id": team_id }).await?;
        }
    }

    let res = LoginResponse {
        success: true,
        message: "Login successful".into(),
        user: UserResponse {
            id: user_id_str,
            email: user.email,
            role: user.role,
            team: team_info,
        },
    };

    Ok((jar.add(cookie), Json(res)))
}

pub async fn logout_user(
    jar: CookieJar,
) -> Result<(CookieJar, Json<GeneralResponse>), AppError> {
    let cookie = Cookie::build(("jwt", ""))
        .http_only(true)
        .path("/")
        // Expire cookie
        .max_age(time::Duration::seconds(-1))
        .build();

    Ok((
        jar.add(cookie),
        Json(GeneralResponse {
            success: true,
            message: "Logged out successfully".into(),
        }),
    ))
}

pub async fn get_all_users(
    State(state): State<Arc<AppState>>,
) -> Result<Json<UsersListResponse>, AppError> {
    let users_collection = state.db.collection::<User>("users");
    let mut cursor = users_collection.find(doc! {}).await?;
    let mut users = Vec::new();
    
    use futures::StreamExt;
    while let Some(result) = cursor.next().await {
        if let Ok(mut u) = result {
            // "select(-password)" logic behavior mimicking
            u.password = String::new(); 
            users.push(u);
        }
    }

    Ok(Json(UsersListResponse {
        success: true,
        data: users,
    }))
}

pub async fn delete_user_by_id(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> Result<Json<GeneralResponse>, AppError> {
    let user_oid = ObjectId::from_str(&id)
        .map_err(|_| AppError::BadRequest("Invalid ID format".into()))?;
    
    let users_collection = state.db.collection::<User>("users");
    let user = users_collection.find_one(doc! { "_id": user_oid }).await?
        .ok_or_else(|| AppError::NotFound("User not found".into()))?;

    if let UserRole::ADMIN = user.role {
        return Err(AppError::BadRequest("Cannot delete admin users".into()));
    }

    users_collection.delete_one(doc! { "_id": user_oid }).await?;

    Ok(Json(GeneralResponse {
        success: true,
        message: "User deleted successfully".into(),
    }))
}

pub fn router(state: Arc<AppState>) -> Router<Arc<AppState>> {
    Router::new()
        // Auth endpoints
        .route("/auth", post(login_user))
        .route("/logout", post(logout_user))
        // Admin endpoints (require auth + admin role)
        .nest(
            "/",
            Router::new()
                .route("/", get(get_all_users))
                .route("/:id", delete(delete_user_by_id))
                .route_layer(middleware::from_fn(authorize_admin))
                .route_layer(middleware::from_fn_with_state(state.clone(), authenticate))
        )
}
