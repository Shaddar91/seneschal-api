use sqlx::postgres::{PgPool, PgPoolOptions};

pub async fn create_pool(database_url: &str) -> PgPool {
    PgPoolOptions::new()
        .min_connections(2)
        .max_connections(10)
        .connect(database_url)
        .await
        .expect("failed to connect to database")
}
