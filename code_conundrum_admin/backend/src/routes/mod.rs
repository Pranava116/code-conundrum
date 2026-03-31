use axum::Router;
use std::sync::Arc;
use crate::state::AppState;

pub mod users;
pub mod teams;
pub mod rounds;
pub mod questions;
pub mod leaderboard;

pub fn create_router(state: Arc<AppState>) -> Router<Arc<AppState>> {
    Router::new()
        .nest("/api/users", users::router(state.clone()))
        .nest("/api/admin/teams", teams::router(state.clone()))
        .nest("/api/admin/round", rounds::router(state.clone()))
        .nest("/api/admin/questions", questions::router(state.clone()))
        .nest("/api/admin/leaderboard", leaderboard::router(state))
}
