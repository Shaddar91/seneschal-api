use std::collections::HashMap;
use std::sync::{Arc, RwLock};

use sqlx::PgPool;

use crate::errors::AppError;
use crate::models::flag::{FeatureFlag, FlagResponse};

//role hierarchy: admin(3) > premium(2) > free(1)
fn role_level(role: &str) -> u8 {
    match role {
        "admin" => 3,
        "premium" => 2,
        "free" => 1,
        _ => 0,
    }
}

#[derive(Clone)]
pub struct FlagService {
    cache: Arc<RwLock<HashMap<String, FeatureFlag>>>,
}

impl FlagService {
    //create service, load flags from DB, start background reload
    pub async fn new(pool: &PgPool) -> Result<Self, AppError> {
        let cache = Arc::new(RwLock::new(HashMap::new()));
        let service = Self { cache };

        //initial load
        service.reload(pool).await?;

        //background reload every 60 seconds
        let bg = service.clone();
        let bg_pool = pool.clone();
        tokio::spawn(async move {
            let mut interval = tokio::time::interval(std::time::Duration::from_secs(60));
            interval.tick().await; //skip first immediate tick
            loop {
                interval.tick().await;
                if let Err(e) = bg.reload(&bg_pool).await {
                    tracing::error!("flag cache reload failed: {:?}", e);
                }
            }
        });

        Ok(service)
    }

    async fn reload(&self, pool: &PgPool) -> Result<(), AppError> {
        let flags = sqlx::query_as::<_, FeatureFlag>(
            "SELECT id, name, description, enabled, required_role, metadata, created_at, updated_at \
             FROM feature_flags",
        )
        .fetch_all(pool)
        .await?;

        let mut map = HashMap::with_capacity(flags.len());
        for f in flags {
            map.insert(f.name.clone(), f);
        }

        let mut cache = self.cache.write().unwrap();
        *cache = map;
        tracing::debug!("reloaded {} feature flags", cache.len());
        Ok(())
    }

    //check if flag is enabled for the given role
    pub fn is_enabled(&self, flag_name: &str, user_role: &str) -> bool {
        let cache = self.cache.read().unwrap();
        cache.get(flag_name).map_or(false, |flag| {
            flag.enabled && role_level(user_role) >= role_level(&flag.required_role)
        })
    }

    //get all flags with enabled adjusted for the user's role
    pub fn get_flags_for_role(&self, role: &str) -> Vec<FlagResponse> {
        let cache = self.cache.read().unwrap();
        cache
            .values()
            .map(|flag| FlagResponse {
                name: flag.name.clone(),
                enabled: flag.enabled && role_level(role) >= role_level(&flag.required_role),
                description: flag.description.clone(),
            })
            .collect()
    }

    //return 403 if flag is not enabled for the role
    pub fn require(&self, flag_name: &str, role: &str) -> Result<(), AppError> {
        if self.is_enabled(flag_name, role) {
            Ok(())
        } else {
            Err(AppError::Forbidden(format!(
                "feature '{}' is not available",
                flag_name
            )))
        }
    }
}
