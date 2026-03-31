use axum::{
    http::StatusCode,
    response::{IntoResponse, Response},
    Json,
};
use serde_json::json;

pub enum AppError {
    InternalServerError(String),
    DatabaseError(mongodb::error::Error),
    RedisError(redis::RedisError),
    NotFound(String),
    BadRequest(String),
    Unauthorized(String),
    Forbidden(String),
}

// Map MongoDB errors into our AppError
impl From<mongodb::error::Error> for AppError {
    fn from(inner: mongodb::error::Error) -> Self {
        AppError::DatabaseError(inner)
    }
}

// Map Redis errors into our AppError
impl From<redis::RedisError> for AppError {
    fn from(inner: redis::RedisError) -> Self {
        AppError::RedisError(inner)
    }
}

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        let (status, error_message) = match self {
            AppError::InternalServerError(msg) => (StatusCode::INTERNAL_SERVER_ERROR, msg),
            AppError::DatabaseError(e) => (StatusCode::INTERNAL_SERVER_ERROR, format!("DB Error: {}", e)),
            AppError::RedisError(e) => (StatusCode::INTERNAL_SERVER_ERROR, format!("Cache Error: {}", e)),
            AppError::NotFound(msg) => (StatusCode::NOT_FOUND, msg),
            AppError::BadRequest(msg) => (StatusCode::BAD_REQUEST, msg),
            AppError::Unauthorized(msg) => (StatusCode::UNAUTHORIZED, msg),
            AppError::Forbidden(msg) => (StatusCode::FORBIDDEN, msg),
        };

        let body = Json(json!({
            "error": error_message,
            "success": false,
        }));

        (status, body).into_response()
    }
}
