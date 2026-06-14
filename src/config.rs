use std::env;

pub struct AppConfig {
    pub database_url: String,
    pub jwt_secret: String,
    pub jwt_access_expiry_secs: u64,
    pub jwt_refresh_expiry_secs: u64,
    pub server_port: u16,
    pub openviking_url: String,
}

impl AppConfig {
    pub fn from_env() -> Self {
        let database_url = env::var("DATABASE_URL")
            .expect("DATABASE_URL must be set — cannot start without a database connection");

        let jwt_secret = env::var("JWT_SECRET")
            .expect("JWT_SECRET must be set — cannot start without a signing key");

        let jwt_access_expiry_secs = env::var("JWT_ACCESS_EXPIRY_SECS")
            .unwrap_or_else(|_| "900".to_string())
            .parse::<u64>()
            .expect("JWT_ACCESS_EXPIRY_SECS must be a valid u64");

        let jwt_refresh_expiry_secs = env::var("JWT_REFRESH_EXPIRY_SECS")
            .unwrap_or_else(|_| "604800".to_string())
            .parse::<u64>()
            .expect("JWT_REFRESH_EXPIRY_SECS must be a valid u64");

        let server_port = env::var("SERVER_PORT")
            .unwrap_or_else(|_| "8080".to_string())
            .parse::<u16>()
            .expect("SERVER_PORT must be a valid u16");

        let openviking_url = env::var("OPENVIKING_URL")
            .expect("OPENVIKING_URL must be set — cannot start without the search backend URL");

        Self {
            database_url,
            jwt_secret,
            jwt_access_expiry_secs,
            jwt_refresh_expiry_secs,
            server_port,
            openviking_url,
        }
    }
}
