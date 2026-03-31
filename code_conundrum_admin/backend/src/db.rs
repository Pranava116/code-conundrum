use mongodb::{Client, options::ClientOptions};
use std::env;

pub async fn connect_db() -> mongodb::error::Result<Client> {
    let mongo_uri = env::var("MONGO_URI").unwrap_or_else(|_| "mongodb://localhost:27017/conundrum".to_string());
    
    // Parse your connection string into an options struct
    let mut client_options = ClientOptions::parse(&mongo_uri).await?;
    
    // Manually set an option (optional)
    client_options.app_name = Some("Code Conundrum Admin Rust".to_string());
    
    // Get a handle to the cluster
    let client = Client::with_options(client_options)?;
    
    println!("Successfully connected to MongoDB.");
    
    Ok(client)
}
