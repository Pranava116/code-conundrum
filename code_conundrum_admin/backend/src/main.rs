pub mod db;
pub mod redis_client;
pub mod state;
pub mod models;
pub mod error;
pub mod routes;
pub mod middleware;
pub mod utils;

use axum::{routing::get, Router, extract::State};
use std::net::SocketAddr;
use std::sync::Arc;
use dotenvy::dotenv;
use state::{init_state, AppState};

#[tokio::main]
async fn main() {
    println!("Starting Axum server for Code Conundrum...");
    _ = dotenv();
    
    let shared_state = init_state().await;
    
    // build our application with a route
    let app = Router::new()
        .merge(routes::create_router(shared_state.clone()))
        .route("/", get(health_check))
        .with_state(shared_state);

    let port: u16 = std::env::var("PORT").unwrap_or_else(|_| "5000".to_string()).parse().unwrap_or(5000);
    let addr = SocketAddr::from(([0, 0, 0, 0], port));
    println!("Listening on {}", addr);
    
    let listener = tokio::net::TcpListener::bind(addr).await.unwrap();
    axum::serve(listener, app).await.unwrap();
}

async fn health_check(State(state): State<Arc<AppState>>) -> &'static str {
    "Code Conundrum API High-Performance Rust Backend is Running!"
}
