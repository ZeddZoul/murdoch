






use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use chrono::{DateTime, Utc};
use futures::stream::{self, StreamExt};
use serde::{Deserialize, Serialize};
use serenity::http::Http;
use serenity::model::id::UserId;
use sqlx::Row;

use crate::cache::CacheService;
use crate::database::Database;
use crate::error::{MurdochError, Result};


#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UserInfo {
    pub user_id: u64,
    pub username: String,
    pub discriminator: Option<String>,
    pub avatar: Option<String>,
    pub cached_at: DateTime<Utc>,
}

impl UserInfo {
    
    pub fn deleted(user_id: u64) -> Self {
        Self {
            user_id,
            username: format!("Deleted User #{}", user_id),
            discriminator: None,
            avatar: None,
            cached_at: Utc::now(),
        }
    }

    
    pub fn is_stale(&self) -> bool {
        let age = Utc::now().signed_duration_since(self.cached_at);
        age.num_hours() >= 24
    }
}


pub struct UserService {
    cache: Arc<CacheService>,
    db: Arc<Database>,
    discord_http: Arc<Http>,
}

impl UserService {
    
    pub fn new(cache: Arc<CacheService>, db: Arc<Database>, discord_http: Arc<Http>) -> Self {
        Self {
            cache,
            db,
            discord_http,
        }
    }

    
    
    
    
    
    
    
    
    pub async fn get_user_info(&self, user_id: u64) -> Result<Option<Arc<UserInfo>>> {
        
        if let Some(cached) = self.cache.users().get(&user_id).await {
            
            let user_info: UserInfo =
                serde_json::from_slice(&cached).map_err(MurdochError::Json)?;

            
            if user_info.username.starts_with("Deleted User #") {
                return Ok(None);
            }

            return Ok(Some(Arc::new(user_info)));
        }

        
        if let Some(user_info) = self.get_from_database(user_id).await? {
            if !user_info.is_stale() {
                
                let bytes = serde_json::to_vec(&user_info).map_err(MurdochError::Json)?;
                self.cache.users().insert(user_id, Arc::new(bytes)).await;

                
                if user_info.username.starts_with("Deleted User #") {
                    return Ok(None);
                }

                return Ok(Some(Arc::new(user_info)));
            }
        }

        
        self.fetch_from_discord(user_id).await
    }

    
    async fn get_from_database(&self, user_id: u64) -> Result<Option<UserInfo>> {
        let row = sqlx::query(
            "SELECT user_id, username, discriminator, avatar, cached_at, updated_at
             FROM user_cache WHERE user_id = ?",
        )
        .bind(user_id as i64)
        .fetch_optional(self.db.pool())
        .await
        .map_err(|e| MurdochError::Database(format!("Failed to query user_cache: {}", e)))?;

        match row {
            Some(row) => {
                let cached_at_str: String = row
                    .try_get("cached_at")
                    .map_err(|e| MurdochError::Database(format!("Invalid cached_at: {}", e)))?;

                let cached_at = DateTime::parse_from_rfc3339(&cached_at_str)
                    .map_err(|e| {
                        MurdochError::Database(format!("Invalid cached_at format: {}", e))
                    })?
                    .with_timezone(&Utc);

                Ok(Some(UserInfo {
                    user_id: row
                        .try_get::<i64, _>("user_id")
                        .map_err(|e| MurdochError::Database(format!("Invalid user_id: {}", e)))?
                        as u64,
                    username: row
                        .try_get("username")
                        .map_err(|e| MurdochError::Database(format!("Invalid username: {}", e)))?,
                    discriminator: row.try_get("discriminator").map_err(|e| {
                        MurdochError::Database(format!("Invalid discriminator: {}", e))
                    })?,
                    avatar: row
                        .try_get("avatar")
                        .map_err(|e| MurdochError::Database(format!("Invalid avatar: {}", e)))?,
                    cached_at,
                }))
            }
            None => Ok(None),
        }
    }

    
    async fn fetch_from_discord(&self, user_id: u64) -> Result<Option<Arc<UserInfo>>> {
        let mut retry_count = 0;
        let max_retries = 3;

        loop {
            match self.discord_http.get_user(UserId::new(user_id)).await {
                Ok(user) => {
                    let user_info = UserInfo {
                        user_id,
                        username: user.name.clone(),
                        discriminator: user.discriminator.map(|d| d.get().to_string()),
                        avatar: user.avatar.map(|h| h.to_string()),
                        cached_at: Utc::now(),
                    };

                    
                    self.store_in_database(&user_info).await?;

                    
                    let bytes = serde_json::to_vec(&user_info).map_err(MurdochError::Json)?;
                    self.cache.users().insert(user_id, Arc::new(bytes)).await;

                    return Ok(Some(Arc::new(user_info)));
                }
                Err(serenity::Error::Http(http_err)) => {
                    
                    if http_err.status_code() == Some(reqwest::StatusCode::NOT_FOUND) {
                        
                        let deleted_info = UserInfo::deleted(user_id);
                        self.store_in_database(&deleted_info).await?;

                        let bytes =
                            serde_json::to_vec(&deleted_info).map_err(MurdochError::Json)?;
                        self.cache.users().insert(user_id, Arc::new(bytes)).await;

                        return Ok(None);
                    }

                    
                    if http_err.status_code() == Some(reqwest::StatusCode::TOO_MANY_REQUESTS) {
                        retry_count += 1;
                        if retry_count > max_retries {
                            
                            if let Some(user_info) = self.get_from_database(user_id).await? {
                                tracing::warn!(
                                    user_id = user_id,
                                    "Rate limited, using stale cache"
                                );
                                let bytes =
                                    serde_json::to_vec(&user_info).map_err(MurdochError::Json)?;
                                self.cache.users().insert(user_id, Arc::new(bytes)).await;
                                return Ok(Some(Arc::new(user_info)));
                            }

                            return Err(MurdochError::RateLimited {
                                retry_after_ms: 60000, 
                            });
                        }

                        
                        let backoff_ms = 1000 * (1 << (retry_count - 1));
                        tracing::warn!(
                            user_id = user_id,
                            retry_count = retry_count,
                            backoff_ms = backoff_ms,
                            "Rate limited, retrying"
                        );
                        tokio::time::sleep(Duration::from_millis(backoff_ms)).await;
                        continue;
                    }

                    
                    return Err(MurdochError::DiscordApi(Box::new(serenity::Error::Http(
                        http_err,
                    ))));
                }
                Err(e) => {
                    return Err(MurdochError::DiscordApi(Box::new(e)));
                }
            }
        }
    }

    
    async fn store_in_database(&self, user_info: &UserInfo) -> Result<()> {
        sqlx::query(
            "INSERT INTO user_cache (user_id, username, discriminator, avatar, cached_at, updated_at)
             VALUES (?, ?, ?, ?, ?, ?)
             ON CONFLICT(user_id) DO UPDATE SET
                username = excluded.username,
                discriminator = excluded.discriminator,
                avatar = excluded.avatar,
                updated_at = excluded.updated_at",
        )
        .bind(user_info.user_id as i64)
        .bind(&user_info.username)
        .bind(&user_info.discriminator)
        .bind(&user_info.avatar)
        .bind(user_info.cached_at.to_rfc3339())
        .bind(Utc::now().to_rfc3339())
        .execute(self.db.pool())
        .await
        .map_err(|e| MurdochError::Database(format!("Failed to store user_cache: {}", e)))?;

        Ok(())
    }

    
    pub async fn invalidate_user(&self, user_id: u64) -> Result<()> {
        self.cache.invalidate_user(user_id).await;
        Ok(())
    }

    
    
    
    
    
    
    
    
    pub async fn get_users_batch(&self, user_ids: Vec<u64>) -> Result<HashMap<u64, Arc<UserInfo>>> {
        if user_ids.is_empty() {
            return Ok(HashMap::new());
        }

        let mut result_map: HashMap<u64, Arc<UserInfo>> = HashMap::with_capacity(user_ids.len());
        let mut missing_from_memory: Vec<u64> = Vec::new();

        
        for &user_id in &user_ids {
            if let Some(cached) = self.cache.users().get(&user_id).await {
                if let Ok(user_info) = serde_json::from_slice::<UserInfo>(&cached) {
                    if !user_info.username.starts_with("Deleted User #") {
                        result_map.insert(user_id, Arc::new(user_info));
                        continue;
                    }
                }
            }
            missing_from_memory.push(user_id);
        }

        if missing_from_memory.is_empty() {
            return Ok(result_map);
        }

        
        let mut missing_from_db: Vec<u64> = Vec::new();

        
        for chunk in missing_from_memory.chunks(500) {
            let placeholders: Vec<&str> = chunk.iter().map(|_| "?").collect();
            let query = format!(
                "SELECT user_id, username, discriminator, avatar, cached_at FROM user_cache WHERE user_id IN ({})",
                placeholders.join(",")
            );

            let mut query_builder = sqlx::query(&query);
            for &user_id in chunk {
                query_builder = query_builder.bind(user_id as i64);
            }

            let rows = query_builder
                .fetch_all(self.db.pool())
                .await
                .unwrap_or_default();

            let mut found_in_db: std::collections::HashSet<u64> = std::collections::HashSet::new();

            for row in rows {
                let user_id: i64 = row.get("user_id");
                let user_id = user_id as u64;
                let username: String = row.get("username");

                
                if username.starts_with("Deleted User #") {
                    found_in_db.insert(user_id);
                    continue;
                }

                let cached_at_str: String = row.get("cached_at");
                let cached_at = DateTime::parse_from_rfc3339(&cached_at_str)
                    .map(|dt| dt.with_timezone(&Utc))
                    .unwrap_or_else(|_| Utc::now());

                let user_info = UserInfo {
                    user_id,
                    username,
                    discriminator: row.get("discriminator"),
                    avatar: row.get("avatar"),
                    cached_at,
                };

                
                if !user_info.is_stale() {
                    
                    if let Ok(bytes) = serde_json::to_vec(&user_info) {
                        self.cache.users().insert(user_id, Arc::new(bytes)).await;
                    }
                    result_map.insert(user_id, Arc::new(user_info));
                    found_in_db.insert(user_id);
                } else {
                    
                    result_map.insert(user_id, Arc::new(user_info));
                    found_in_db.insert(user_id);
                    
                }
            }

            
            for &user_id in chunk {
                if !found_in_db.contains(&user_id) {
                    missing_from_db.push(user_id);
                }
            }
        }

        
        
        if !missing_from_db.is_empty() {
            
            let to_fetch: Vec<u64> = missing_from_db.into_iter().take(20).collect();

            let fetch_results: Vec<(u64, Option<Arc<UserInfo>>)> = stream::iter(to_fetch)
                .map(|user_id| async move {
                    match self.fetch_from_discord(user_id).await {
                        Ok(info) => (user_id, info),
                        Err(_) => (user_id, None),
                    }
                })
                .buffer_unordered(5)
                .collect()
                .await;

            for (user_id, user_info) in fetch_results {
                if let Some(info) = user_info {
                    result_map.insert(user_id, info);
                }
            }
        }

        Ok(result_map)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn user_info_deleted() {
        let info = UserInfo::deleted(123456);
        assert_eq!(info.user_id, 123456);
        assert_eq!(info.username, "Deleted User #123456");
        assert!(info.discriminator.is_none());
        assert!(info.avatar.is_none());
    }

    #[test]
    fn user_info_staleness() {
        let mut info = UserInfo {
            user_id: 123,
            username: "test".to_string(),
            discriminator: None,
            avatar: None,
            cached_at: Utc::now(),
        };

        assert!(!info.is_stale());

        
        info.cached_at = Utc::now() - chrono::Duration::hours(25);
        assert!(info.is_stale());
    }

    #[test]
    fn user_info_not_stale_at_23_hours() {
        let info = UserInfo {
            user_id: 123,
            username: "test".to_string(),
            discriminator: None,
            avatar: None,
            cached_at: Utc::now() - chrono::Duration::hours(23),
        };

        assert!(!info.is_stale());
    }
}
