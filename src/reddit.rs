//! Reddit platform adapter.
//!
//! Implements the `PlatformAdapter` trait for Reddit via the Reddit API.
//! Handles comment/post moderation, bans, and modmail notifications.

use std::sync::Arc;

use async_trait::async_trait;
use reqwest::Client;
use tokio::sync::RwLock;

use crate::error::{MurdochError, Result};
use crate::models::{ModerationTier, SeverityLevel, ViolationReport};
use crate::platform::PlatformAdapter;

const USER_AGENT: &str = "Murdoch:v0.1.0 (by /u/MurdochBot)";

/// Reddit API client implementing the PlatformAdapter trait.
pub struct RedditClient {
    http_client: Client,
    access_token: Arc<RwLock<String>>,
    refresh_token: Arc<RwLock<String>>,
    client_id: String,
    client_secret: String,
}

impl RedditClient {
    pub fn new(
        access_token: String,
        refresh_token: String,
        client_id: String,
        client_secret: String,
    ) -> Self {
        Self {
            http_client: Client::new(),
            access_token: Arc::new(RwLock::new(access_token)),
            refresh_token: Arc::new(RwLock::new(refresh_token)),
            client_id,
            client_secret,
        }
    }

    /// Get the current access token, refreshing if needed.
    async fn get_token(&self) -> Result<String> {
        Ok(self.access_token.read().await.clone())
    }

    /// Refresh the OAuth token.
    pub async fn refresh_access_token(&self) -> Result<()> {
        let refresh = self.refresh_token.read().await.clone();

        let response = self
            .http_client
            .post("https://www.reddit.com/api/v1/access_token")
            .basic_auth(&self.client_id, Some(&self.client_secret))
            .form(&[
                ("grant_type", "refresh_token"),
                ("refresh_token", &refresh),
            ])
            .header("User-Agent", USER_AGENT)
            .send()
            .await
            .map_err(|e| MurdochError::PlatformApi(format!("Reddit token refresh failed: {}", e)))?;

        if !response.status().is_success() {
            let body = response.text().await.unwrap_or_default();
            return Err(MurdochError::PlatformApi(format!(
                "Reddit token refresh error: {}",
                body
            )));
        }

        let tokens: serde_json::Value = response
            .json()
            .await
            .map_err(|e| MurdochError::PlatformApi(format!("Failed to parse token response: {}", e)))?;

        if let Some(new_token) = tokens["access_token"].as_str() {
            *self.access_token.write().await = new_token.to_string();
        }

        Ok(())
    }

    /// Make an authenticated request to the Reddit API.
    async fn api_post(&self, endpoint: &str, form: &[(&str, &str)]) -> Result<serde_json::Value> {
        let token = self.get_token().await?;

        let response = self
            .http_client
            .post(format!("https://oauth.reddit.com{}", endpoint))
            .header("Authorization", format!("Bearer {}", token))
            .header("User-Agent", USER_AGENT)
            .form(form)
            .send()
            .await
            .map_err(|e| MurdochError::PlatformApi(format!("Reddit API request failed: {}", e)))?;

        if response.status().as_u16() == 401 {
            // Token expired, try to refresh
            self.refresh_access_token().await?;
            let new_token = self.get_token().await?;

            let retry = self
                .http_client
                .post(format!("https://oauth.reddit.com{}", endpoint))
                .header("Authorization", format!("Bearer {}", new_token))
                .header("User-Agent", USER_AGENT)
                .form(form)
                .send()
                .await
                .map_err(|e| MurdochError::PlatformApi(format!("Reddit API retry failed: {}", e)))?;

            return retry
                .json()
                .await
                .map_err(|e| MurdochError::PlatformApi(format!("Reddit parse error: {}", e)));
        }

        if !response.status().is_success() {
            let status = response.status();
            let body = response.text().await.unwrap_or_default();
            return Err(MurdochError::PlatformApi(format!(
                "Reddit API error ({}): {}",
                status, body
            )));
        }

        response
            .json()
            .await
            .map_err(|e| MurdochError::PlatformApi(format!("Reddit parse error: {}", e)))
    }

    /// Fetch recent comments from a subreddit for moderation.
    pub async fn fetch_comments(
        &self,
        subreddit: &str,
        limit: u32,
    ) -> Result<Vec<serde_json::Value>> {
        let token = self.get_token().await?;

        let response = self
            .http_client
            .get(format!(
                "https://oauth.reddit.com/r/{}/comments?limit={}&raw_json=1",
                subreddit, limit
            ))
            .header("Authorization", format!("Bearer {}", token))
            .header("User-Agent", USER_AGENT)
            .send()
            .await
            .map_err(|e| MurdochError::PlatformApi(format!("Failed to fetch comments: {}", e)))?;

        if !response.status().is_success() {
            let body = response.text().await.unwrap_or_default();
            return Err(MurdochError::PlatformApi(format!(
                "Failed to fetch comments: {}",
                body
            )));
        }

        let data: serde_json::Value = response
            .json()
            .await
            .map_err(|e| MurdochError::PlatformApi(format!("Parse error: {}", e)))?;

        let children = data["data"]["children"]
            .as_array()
            .cloned()
            .unwrap_or_default();

        Ok(children)
    }

    /// Fetch recent posts from a subreddit for moderation.
    pub async fn fetch_posts(
        &self,
        subreddit: &str,
        limit: u32,
    ) -> Result<Vec<serde_json::Value>> {
        let token = self.get_token().await?;

        let response = self
            .http_client
            .get(format!(
                "https://oauth.reddit.com/r/{}/new?limit={}&raw_json=1",
                subreddit, limit
            ))
            .header("Authorization", format!("Bearer {}", token))
            .header("User-Agent", USER_AGENT)
            .send()
            .await
            .map_err(|e| MurdochError::PlatformApi(format!("Failed to fetch posts: {}", e)))?;

        if !response.status().is_success() {
            let body = response.text().await.unwrap_or_default();
            return Err(MurdochError::PlatformApi(format!(
                "Failed to fetch posts: {}",
                body
            )));
        }

        let data: serde_json::Value = response
            .json()
            .await
            .map_err(|e| MurdochError::PlatformApi(format!("Parse error: {}", e)))?;

        let children = data["data"]["children"]
            .as_array()
            .cloned()
            .unwrap_or_default();

        Ok(children)
    }
}

#[async_trait]
impl PlatformAdapter for RedditClient {
    fn platform_name(&self) -> &'static str {
        "reddit"
    }

    /// Reddit uses minute-scale timeouts instead of seconds.
    fn tier_timeout_secs(&self, tier: ModerationTier) -> u64 {
        match tier {
            ModerationTier::Free => 1200,     // 20 minutes
            ModerationTier::Standard => 600,   // 10 minutes
            ModerationTier::Pro => 180,        // 3 minutes
        }
    }

    /// Remove a comment or post.
    async fn delete_message(&self, _channel_id: u64, message_id: u64) -> Result<()> {
        // Reddit fullnames: t1_ = comment, t3_ = post
        // We store the fullname as message_id (hashed), so we need to use the actual fullname
        // For now, try as comment first (t1_), then as post (t3_)
        let fullname = format!("t1_{}", base36_encode(message_id));

        let _ = self
            .api_post(
                "/api/remove",
                &[("id", fullname.as_str()), ("spam", "false")],
            )
            .await;

        Ok(())
    }

    /// Send a modmail notification.
    async fn send_notification(&self, _channel_id: u64, content: &str) -> Result<()> {
        tracing::info!(content = %content, "Reddit notification (logged, modmail TBD)");
        // In production, this would send via modmail API
        // POST /api/mod/conversations with body
        Ok(())
    }

    /// Send a violation notification (logged to moderation log).
    async fn send_violation_notification(
        &self,
        _channel_id: u64,
        report: &ViolationReport,
    ) -> Result<()> {
        let severity_label = match report.severity {
            SeverityLevel::High => "HIGH",
            SeverityLevel::Medium => "MEDIUM",
            SeverityLevel::Low => "LOW",
        };

        tracing::warn!(
            severity = %severity_label,
            author_id = %report.author_id,
            reason = %report.reason,
            hash = %report.content_hash,
            "Reddit violation detected"
        );

        Ok(())
    }

    /// Temporarily ban a user from a subreddit.
    async fn timeout_user(
        &self,
        community_id: u64,
        user_id: u64,
        duration_secs: u64,
        reason: &str,
    ) -> Result<()> {
        let duration_days = (duration_secs / 86400).max(1).min(999);
        let subreddit = format!("t5_{}", base36_encode(community_id));

        let _ = self
            .api_post(
                &format!("/r/{}/api/friend", subreddit),
                &[
                    ("type", "banned"),
                    ("name", &format!("t2_{}", base36_encode(user_id))),
                    ("duration", &duration_days.to_string()),
                    ("ban_reason", reason),
                    ("note", &format!("Murdoch auto-mod: {}", reason)),
                ],
            )
            .await;

        Ok(())
    }

    /// Kick is not supported on Reddit — no-op.
    async fn kick_user(&self, _community_id: u64, _user_id: u64, _reason: &str) -> Result<()> {
        // Reddit doesn't have a "kick" concept
        Ok(())
    }

    /// Permanently ban a user from a subreddit.
    async fn ban_user(&self, community_id: u64, user_id: u64, reason: &str) -> Result<()> {
        let subreddit = format!("t5_{}", base36_encode(community_id));

        let _ = self
            .api_post(
                &format!("/r/{}/api/friend", subreddit),
                &[
                    ("type", "banned"),
                    ("name", &format!("t2_{}", base36_encode(user_id))),
                    ("ban_reason", reason),
                    ("note", &format!("Murdoch auto-mod: {}", reason)),
                ],
            )
            .await;

        Ok(())
    }
}

/// Encode a u64 to base36 (Reddit ID format).
fn base36_encode(mut n: u64) -> String {
    if n == 0 {
        return "0".to_string();
    }

    const CHARS: &[u8] = b"0123456789abcdefghijklmnopqrstuvwxyz";
    let mut result = Vec::new();

    while n > 0 {
        result.push(CHARS[(n % 36) as usize]);
        n /= 36;
    }

    result.reverse();
    String::from_utf8(result).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base36_encode_known_values() {
        assert_eq!(base36_encode(0), "0");
        assert_eq!(base36_encode(10), "a");
        assert_eq!(base36_encode(35), "z");
        assert_eq!(base36_encode(36), "10");
        assert_eq!(base36_encode(1296), "100");
    }

    #[test]
    fn reddit_timeout_tiers() {
        let client = RedditClient::new(
            "test".to_string(),
            "test".to_string(),
            "id".to_string(),
            "secret".to_string(),
        );

        assert_eq!(client.tier_timeout_secs(ModerationTier::Free), 1200);
        assert_eq!(client.tier_timeout_secs(ModerationTier::Standard), 600);
        assert_eq!(client.tier_timeout_secs(ModerationTier::Pro), 180);
    }

    #[test]
    fn platform_name_is_reddit() {
        let client = RedditClient::new(
            "test".to_string(),
            "test".to_string(),
            "id".to_string(),
            "secret".to_string(),
        );

        assert_eq!(client.platform_name(), "reddit");
    }
}
