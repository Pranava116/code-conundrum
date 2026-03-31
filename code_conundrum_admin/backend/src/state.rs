use mongodb::Client;
use redis::aio::MultiplexedConnection;
use std::sync::Arc;
use tokio::sync::Mutex;

use crate::{db::connect_db, redis_client::connect_redis};

pub struct AppState {
    pub db: Client,
    pub redis: Option<Mutex<MultiplexedConnection>>,
}

pub async fn init_state() -> Arc<AppState> {
    let db = connect_db().await.expect("Failed to initialize database");
    let redis = match connect_redis().await {
        Ok(Some(conn)) => Some(Mutex::new(conn)),
        _ => None,
    };
    
    Arc::new(AppState { db, redis })
}
