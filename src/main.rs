use axum::Router;
use sqlx::PgPool;
use tower_http::trace::TraceLayer;
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

mod config;
mod db;
mod errors;
mod middleware;
mod models;
mod routes;
mod services;

use services::flags::FlagService;

#[derive(Clone)]
pub struct AppState {
    pub pool: PgPool,
    pub jwt_secret: String,
    pub jwt_access_expiry_secs: i64,
    pub jwt_refresh_expiry_secs: i64,
    pub flag_service: FlagService,
    pub openviking_url: String,
}

#[tokio::main]
async fn main() {
    //init tracing
    tracing_subscriber::registry()
        .with(tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| {
            "seneschal_api=debug,tower_http=debug".into()
        }))
        .with(tracing_subscriber::fmt::layer())
        .init();

    //load .env for local dev (in Docker, env comes from compose)
    dotenvy::dotenv().ok();

    //load config
    let config = config::AppConfig::from_env();
    let port = config.server_port;

    //create db pool
    let pool = db::create_pool(&config.database_url).await;

    //run migrations
    tracing::info!("running database migrations...");
    sqlx::migrate!("./migrations")
        .run(&pool)
        .await
        .expect("failed to run migrations");
    tracing::info!("migrations completed successfully");

    //init feature flag service (loads from DB + background reload)
    let flag_service = FlagService::new(&pool)
        .await
        .expect("failed to init feature flag service");

    //build app state
    let state = AppState {
        pool,
        jwt_secret: config.jwt_secret,
        jwt_access_expiry_secs: config.jwt_access_expiry_secs as i64,
        jwt_refresh_expiry_secs: config.jwt_refresh_expiry_secs as i64,
        flag_service,
        openviking_url: config.openviking_url,
    };

    //build router — public + protected routes
    let app = Router::new()
        .merge(routes::health::routes())
        .merge(routes::auth::routes())
        .merge(routes::users::routes())
        .merge(routes::flags::routes())
        .merge(routes::changes::routes())
        .merge(routes::search::routes())
        .merge(routes::subscriptions::routes())
        .with_state(state)
        .layer(TraceLayer::new_for_http());

    //start server
    let addr = format!("0.0.0.0:{}", port);
    tracing::info!("seneschal-api listening on {}", addr);
    let listener = tokio::net::TcpListener::bind(&addr)
        .await
        .expect("failed to bind to address");
    axum::serve(listener, app)
        .await
        .expect("server error");
}
