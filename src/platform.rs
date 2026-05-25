//! Platform abstraction layer.
//!
//! Defines the `PlatformAdapter` trait that all platform integrations (Discord, Telegram,
//! Slack, Reddit, etc.) must implement. This trait is the sole interface between the
//! platform-agnostic core moderation engine and platform-specific action execution.

use async_trait::async_trait;

use crate::error::Result;
use crate::models::{SeverityLevel, ViolationReport, ModerationTier};
use crate::warnings::WarningLevel;

/// Information about a user resolved from the platform.
#[derive(Debug, Clone)]
pub struct PlatformUserInfo {
    pub user_id: u64,
    pub username: String,
    pub display_name: Option<String>,
    pub avatar_url: Option<String>,
}

/// A platform-agnostic incoming message.
///
/// Platform adapters convert their native message types into this struct
/// before passing them to the core moderation pipeline.
#[derive(Debug, Clone)]
pub struct IncomingMessage {
    pub message_id: u64,
    pub content: String,
    pub author_id: u64,
    pub author_name: String,
    pub channel_id: u64,
    pub community_id: Option<u64>,
    /// The author ID of the message being replied to, if any.
    pub reply_to_author_id: Option<u64>,
}

/// The core abstraction that each platform must implement.
///
/// This trait defines every action the moderation engine can take on a platform.
/// Each method has a default no-op implementation so adapters only need to implement
/// the actions their platform supports.
///
/// # Platform Mapping
///
/// | Action              | Discord              | Telegram          | Slack               | Reddit            |
/// |---------------------|----------------------|-------------------|---------------------|-------------------|
/// | `delete_message`    | Delete message       | Delete message    | Delete message      | Remove comment    |
/// | `send_notification` | Send channel message | Send group msg    | Post to channel     | Send modmail      |
/// | `timeout_user`      | Communication disable| Restrict user     | (not supported)     | Temp ban          |
/// | `kick_user`         | Kick from guild      | Ban from group    | Remove from channel | (not supported)   |
/// | `ban_user`          | Ban from guild       | Ban from group    | Remove from workspace| Ban from sub     |
#[async_trait]
pub trait PlatformAdapter: Send + Sync {
    /// Returns the name of the platform (e.g., "discord", "telegram", "slack").
    fn platform_name(&self) -> &'static str;

    /// Get the message/comment count threshold for a given moderation tier on this platform.
    fn tier_threshold(&self, tier: ModerationTier) -> usize {
        match tier {
            ModerationTier::Free => 15,
            ModerationTier::Standard => 10,
            ModerationTier::Pro => 5,
        }
    }

    /// Get the timeout duration in seconds for a given moderation tier on this platform.
    fn tier_timeout_secs(&self, tier: ModerationTier) -> u64 {
        match tier {
            ModerationTier::Free => 20,
            ModerationTier::Standard => 10,
            ModerationTier::Pro => 3,
        }
    }

    /// Delete a message from a channel.
    async fn delete_message(&self, channel_id: u64, message_id: u64) -> Result<()>;

    /// Send a text notification to a channel.
    async fn send_notification(&self, channel_id: u64, content: &str) -> Result<()>;

    /// Send a formatted violation notification to a channel.
    ///
    /// The default implementation sends a plain text summary via `send_notification`.
    /// Platform adapters can override this to send rich embeds, cards, etc.
    async fn send_violation_notification(
        &self,
        channel_id: u64,
        report: &ViolationReport,
    ) -> Result<()> {
        let severity_label = match report.severity {
            SeverityLevel::High => "HIGH",
            SeverityLevel::Medium => "MEDIUM",
            SeverityLevel::Low => "LOW",
        };

        let content = format!(
            "[{}] Violation Detected\nUser: {}\nReason: {}\nHash: {}",
            severity_label, report.author_id, report.reason, report.content_hash
        );

        self.send_notification(channel_id, &content).await
    }

    /// Send a summarized notification for multiple violations by the same user.
    ///
    /// The default implementation sends a plain text summary via `send_notification`.
    async fn send_summary_notification(
        &self,
        channel_id: u64,
        user_id: u64,
        violations: &[ViolationReport],
        action_taken: &WarningLevel,
    ) -> Result<()> {
        let action_desc = action_taken.description();
        let content = format!(
            "Moderation Action: {} | User: {} | Violations: {}",
            action_desc,
            user_id,
            violations.len()
        );
        self.send_notification(channel_id, &content).await
    }

    /// Temporarily restrict a user's ability to communicate.
    async fn timeout_user(
        &self,
        community_id: u64,
        user_id: u64,
        duration_secs: u64,
        reason: &str,
    ) -> Result<()>;

    /// Remove a user from the community (they can rejoin).
    async fn kick_user(&self, community_id: u64, user_id: u64, reason: &str) -> Result<()>;

    /// Permanently ban a user from the community.
    async fn ban_user(&self, community_id: u64, user_id: u64, reason: &str) -> Result<()>;

    /// Execute the appropriate action for a given warning level.
    ///
    /// This dispatches to `timeout_user`, `kick_user`, or `ban_user` based on
    /// the warning level. Warning-only levels are no-ops at the platform level
    /// (the warning is recorded in the core database).
    async fn execute_warning_action(
        &self,
        community_id: u64,
        user_id: u64,
        warning_level: &WarningLevel,
        reason: &str,
    ) -> Result<()> {
        match warning_level {
            WarningLevel::None | WarningLevel::Warning => {
                // No platform action needed — warning is recorded in core DB
                Ok(())
            }
            WarningLevel::ShortTimeout => {
                self.timeout_user(community_id, user_id, 600, reason).await
            }
            WarningLevel::LongTimeout => {
                self.timeout_user(community_id, user_id, 3600, reason)
                    .await
            }
            WarningLevel::Kick => self.kick_user(community_id, user_id, reason).await,
            WarningLevel::Ban => self.ban_user(community_id, user_id, reason).await,
        }
    }

    /// Process any queued actions. Called after a batch of violations is handled.
    ///
    /// Some adapters (like Discord) queue actions to batch API calls. Others may
    /// execute immediately and treat this as a no-op.
    async fn process_queue(&self) -> Result<()> {
        Ok(())
    }
}
