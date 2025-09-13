mod auth;
mod handlers;
mod models;
mod paystack;
mod routes;
mod webhook;

use auth::AuthState;
use routes::create_router;
use sqlx::PgPool;
use std::env;
use tower_http::cors::{Any, CorsLayer};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Load environment variables
    dotenv::dotenv().ok();

    // Initialize logging
    env_logger::init();

    // Get database URL from environment
    let database_url = env::var("DATABASE_URL")
        .expect("DATABASE_URL must be set");

    // Get JWT secret from environment
    let jwt_secret = env::var("JWT_SECRET")
        .expect("JWT_SECRET must be set");

    // Create database connection pool
    let db = PgPool::connect(&database_url).await?;

    // Run migrations
    sqlx::migrate!("./migrations").run(&db).await?;

    // Create auth state
    let auth_state = AuthState {
        jwt_secret,
        db: db.clone(),
    };

    // Create router
    let app = create_router(auth_state).layer(
        CorsLayer::new()
            .allow_origin(Any)
            .allow_methods(Any)
            .allow_headers(Any),
    );

    // Start server
    let port = env::var("PORT").unwrap_or_else(|_| "3000".to_string());
    let listener = tokio::net::TcpListener::bind(format!("0.0.0.0:{}", port)).await?;
    
    println!("🚀 Fintech Payment Rail Server running on http://0.0.0.0:{}", port);
    println!("📊 API Documentation:");
    println!("  POST /auth/register - Register new user");
    println!("  POST /auth/login - Login user");
    println!("  GET /auth/profile - Get user profile (protected)");
    println!("  POST /payouts - Initiate payout (protected)");
    println!("  GET /transactions - Get transaction history (protected)");
    println!("  GET /transactions/:id - Get specific transaction (protected)");
    println!("  POST /webhooks/paystack - Paystack webhook endpoint");
    
    axum::serve(listener, app).await?;

    Ok(())
}