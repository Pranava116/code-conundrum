use redis::aio::MultiplexedConnection;
use std::env;

pub async fn connect_redis() -> Result<Option<MultiplexedConnection>, redis::RedisError> {
    let redis_url = if let Ok(url) = env::var("REDIS_URL") {
        url
    } else if let Ok(url) = env::var("UPSTASH_REDIS_URL") {
        url
    } else {
        // Fallback for upstash specific envs
        match (
            env::var("UPSTASH_REDIS_HOST"),
            env::var("UPSTASH_REDIS_PORT"),
            env::var("UPSTASH_REDIS_PASSWORD"),
        ) {
            (Ok(host), Ok(port), Ok(password)) => {
                format!("rediss://default:{}@{}:{}", password, host, port)
            }
            _ => {
                println!("Redis env vars not found. Running with DB fallback.");
                return Ok(None);
            }
        }
    };

    let client = redis::Client::open(redis_url)?;
    match client.get_multiplexed_tokio_connection().await {
        Ok(conn) => {
            println!("Redis connected successfully");
            Ok(Some(conn))
        }
        Err(e) => {
            println!("Redis unavailable ({}). Continuing without cache.", e);
            Ok(None)
        }
    }
}
