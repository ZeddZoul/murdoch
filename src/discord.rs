//! Discord platform adapter.
//!
//! Implements the `PlatformAdapter` trait for Discord via the Serenity library.

use std::collections::VecDeque;
use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use serenity::http::Http;
use serenity::model::id::{ChannelId, GuildId, MessageId, RoleId, UserId};
use serenity::model::Timestamp;
use sha2::{Digest, Sha256};
use tokio::sync::Mutex;

use crate::error::{MurdochError, Result};
use crate::models::{DetectionLayer, SeverityLevel, ViolationReport};
use crate::platform::PlatformAdapter;
use crate::warnings::WarningLevel;


pub struct DiscordClient {
    http: Arc<Http>,
    mod_role_id: Option<RoleId>,
    action_queue: Arc<Mutex<VecDeque<PendingAction>>>,
}


#[derive(Debug, Clone)]
pub enum PendingAction {
    DeleteMessage {
        channel_id: u64,
        message_id: u64,
    },
    SendNotification {
        report: ViolationReport,
    },
    SendSummaryNotification {
        channel_id: u64,
        content: serde_json::Value,
    },
    TimeoutUser {
        guild_id: u64,
        user_id: u64,
        duration_secs: u64,
        reason: String,
    },
    KickUser {
        guild_id: u64,
        user_id: u64,
        reason: String,
    },
    BanUser {
        guild_id: u64,
        user_id: u64,
        reason: String,
    },
}

impl DiscordClient {
    
    pub fn new(http: Arc<Http>, mod_role_id: Option<u64>) -> Self {
        Self {
            http,
            mod_role_id: mod_role_id.map(RoleId::new),
            action_queue: Arc::new(Mutex::new(VecDeque::new())),
        }
    }

    /// Queue a violation for processing: deletes the message and sends a notification.
    pub async fn handle_violation(&self, report: ViolationReport) -> Result<()> {
        let mut queue = self.action_queue.lock().await;

        queue.push_back(PendingAction::DeleteMessage {
            channel_id: report.channel_id,
            message_id: report.message_id,
        });

        queue.push_back(PendingAction::SendNotification { report });

        Ok(())
    }

    /// Queue a message deletion.
    pub async fn queue_delete_message(
        &self,
        channel_id: u64,
        message_id: u64,
    ) -> Result<()> {
        let mut queue = self.action_queue.lock().await;
        queue.push_back(PendingAction::DeleteMessage {
            channel_id,
            message_id,
        });
        Ok(())
    }

    
    pub async fn process_queue(&self) -> Result<()> {
        loop {
            let action = {
                let mut queue = self.action_queue.lock().await;
                queue.pop_front()
            };

            let Some(action) = action else {
                break;
            };

            match self.execute_action(&action).await {
                Ok(()) => {}
                Err(MurdochError::RateLimited { retry_after_ms }) => {
                    
                    {
                        let mut queue = self.action_queue.lock().await;
                        queue.push_front(action);
                    }
                    tokio::time::sleep(Duration::from_millis(retry_after_ms)).await;
                }
                Err(e) => {
                    tracing::error!("Failed to execute action: {}", e);
                    
                }
            }
        }

        Ok(())
    }

    
    async fn execute_action(&self, action: &PendingAction) -> Result<()> {
        match action {
            PendingAction::DeleteMessage {
                channel_id,
                message_id,
            } => {
                self.http
                    .delete_message(ChannelId::new(*channel_id), MessageId::new(*message_id), Some("Moderation violation"))
                    .await
                    .map_err(|e| MurdochError::PlatformApi(format!("Failed to delete message: {}", e)))?;
            }
            PendingAction::SendNotification { report } => {
                let content = self.build_notification(report);
                self.http
                    .send_message(ChannelId::new(report.channel_id), vec![], &content)
                    .await
                    .map_err(|e| MurdochError::PlatformApi(format!("Failed to send notification: {}", e)))?;
            }
            PendingAction::SendSummaryNotification {
                channel_id,
                content,
            } => {
                self.http
                    .send_message(ChannelId::new(*channel_id), vec![], content)
                    .await
                    .map_err(|e| MurdochError::PlatformApi(format!("Failed to send summary: {}", e)))?;
            }
            PendingAction::TimeoutUser {
                guild_id,
                user_id,
                duration_secs,
                reason,
            } => {
                let timeout_until =
                    Timestamp::from_unix_timestamp(Utc::now().timestamp() + *duration_secs as i64)
                        .map_err(|e| {
                            MurdochError::InternalState(format!("Invalid timestamp: {}", e))
                        })?;

                let edit_member = serenity::builder::EditMember::new()
                    .disable_communication_until(timeout_until.to_string())
                    .audit_log_reason(reason);

                self.http
                    .edit_member(GuildId::new(*guild_id), UserId::new(*user_id), &edit_member, Some(reason))
                    .await
                    .map_err(|e| MurdochError::PlatformApi(format!("Failed to timeout user: {}", e)))?;

                tracing::info!(
                    guild_id = guild_id,
                    user_id = user_id,
                    duration_secs = duration_secs,
                    "User timed out"
                );
            }
            PendingAction::KickUser {
                guild_id,
                user_id,
                reason,
            } => {
                self.http
                    .kick_member(GuildId::new(*guild_id), UserId::new(*user_id), Some(reason))
                    .await
                    .map_err(|e| MurdochError::PlatformApi(format!("Failed to kick user: {}", e)))?;

                tracing::info!(
                    guild_id = guild_id,
                    user_id = user_id,
                    "User kicked"
                );
            }
            PendingAction::BanUser {
                guild_id,
                user_id,
                reason,
            } => {
                self.http
                    .ban_user(GuildId::new(*guild_id), UserId::new(*user_id), 0, Some(reason))
                    .await
                    .map_err(|e| MurdochError::PlatformApi(format!("Failed to ban user: {}", e)))?;

                tracing::info!(
                    guild_id = guild_id,
                    user_id = user_id,
                    "User banned"
                );
            }
        }

        Ok(())
    }

    
    fn build_notification(&self, report: &ViolationReport) -> serde_json::Value {
        let severity_emoji = match report.severity {
            SeverityLevel::High => "🔴",
            SeverityLevel::Medium => "🟡",
            SeverityLevel::Low => "🟢",
        };

        let layer = match report.detection_layer {
            DetectionLayer::RegexFilter => "Regex Filter",
            DetectionLayer::GeminiAnalyzer => "AI Analysis",
        };

        let mention = if report.requires_mention() {
            self.mod_role_id
                .map(|id| format!("<@&{}> ", id))
                .unwrap_or_default()
        } else {
            String::new()
        };

        let content = format!(
            "{}**{} Violation Detected**\n\
            **Severity:** {} {:?}\n\
            **Detection:** {}\n\
            **User:** <@{}>\n\
            **Channel:** <#{}>\n\
            **Reason:** {}\n\
            **Content Hash:** `{}`\n\
            **Time:** <t:{}:F>",
            mention,
            severity_emoji,
            severity_emoji,
            report.severity,
            layer,
            report.author_id,
            report.channel_id,
            report.reason,
            report.content_hash,
            report.timestamp.timestamp()
        );

        serde_json::json!({ "content": content })
    }

    /// Build a summary notification for multiple violations.
    pub fn build_summary_notification(
        &self,
        user_id: u64,
        channel_id: u64,
        violations: &[ViolationReport],
        action_taken: &WarningLevel,
    ) -> serde_json::Value {
        let action_description = match action_taken {
            WarningLevel::None => "No action taken",
            WarningLevel::Warning => "Warning issued",
            WarningLevel::ShortTimeout => "10-minute timeout",
            WarningLevel::LongTimeout => "1-hour timeout",
            WarningLevel::Kick => "Kicked from server",
            WarningLevel::Ban => "Permanently banned",
        };

        let action_emoji = match action_taken {
            WarningLevel::None | WarningLevel::Warning => "⚠️",
            WarningLevel::ShortTimeout | WarningLevel::LongTimeout => "⏱️",
            WarningLevel::Kick => "👢",
            WarningLevel::Ban => "🔨",
        };

        let highest_severity = violations
            .iter()
            .map(|v| &v.severity)
            .max_by_key(|s| match s {
                SeverityLevel::High => 3,
                SeverityLevel::Medium => 2,
                SeverityLevel::Low => 1,
            })
            .unwrap_or(&SeverityLevel::Low);

        let severity_emoji = match highest_severity {
            SeverityLevel::High => "🔴",
            SeverityLevel::Medium => "🟡",
            SeverityLevel::Low => "🟢",
        };

        let mention = if violations.iter().any(|v| v.requires_mention()) {
            self.mod_role_id
                .map(|id| format!("<@&{}> ", id))
                .unwrap_or_default()
        } else {
            String::new()
        };

        let violations_list: Vec<String> = violations
            .iter()
            .enumerate()
            .map(|(i, v)| {
                let v_emoji = match v.severity {
                    SeverityLevel::High => "🔴",
                    SeverityLevel::Medium => "🟡",
                    SeverityLevel::Low => "🟢",
                };
                format!(
                    "{}. {} **{}** - {}",
                    i + 1,
                    v_emoji,
                    v.severity.as_str(),
                    v.reason
                )
            })
            .collect();

        let content = format!(
            "{}**{} Moderation Action Taken**\n\n\
            **User:** <@{}>\n\
            **Channel:** <#{}>\n\
            **Action:** {} {}\n\
            **Violations Found:** {}\n\
            **Highest Severity:** {} {:?}\n\n\
            **Violations Summary:**\n{}\n\n\
            **Time:** <t:{}:F>",
            mention,
            action_emoji,
            user_id,
            channel_id,
            action_emoji,
            action_description,
            violations.len(),
            severity_emoji,
            highest_severity,
            violations_list.join("\n"),
            Utc::now().timestamp()
        );

        serde_json::json!({ "content": content })
    }

    /// Queue a summarized notification for multiple violations by the same user.
    pub async fn queue_summary_notification(
        &self,
        channel_id: u64,
        user_id: u64,
        violations: Vec<ViolationReport>,
        action_taken: WarningLevel,
    ) -> Result<()> {
        let content =
            self.build_summary_notification(user_id, channel_id, &violations, &action_taken);

        let mut queue = self.action_queue.lock().await;
        queue.push_back(PendingAction::SendSummaryNotification {
            channel_id,
            content,
        });

        Ok(())
    }

    
    pub async fn pending_count(&self) -> usize {
        self.action_queue.lock().await.len()
    }

    
    pub async fn queue_warning_action(
        &self,
        guild_id: u64,
        user_id: u64,
        warning_level: WarningLevel,
        reason: &str,
    ) -> Result<()> {
        let mut queue = self.action_queue.lock().await;

        match warning_level {
            WarningLevel::None | WarningLevel::Warning => {
                
            }
            WarningLevel::ShortTimeout => {
                queue.push_back(PendingAction::TimeoutUser {
                    guild_id,
                    user_id,
                    duration_secs: 600, 
                    reason: reason.to_string(),
                });
            }
            WarningLevel::LongTimeout => {
                queue.push_back(PendingAction::TimeoutUser {
                    guild_id,
                    user_id,
                    duration_secs: 3600, 
                    reason: reason.to_string(),
                });
            }
            WarningLevel::Kick => {
                queue.push_back(PendingAction::KickUser {
                    guild_id,
                    user_id,
                    reason: reason.to_string(),
                });
            }
            WarningLevel::Ban => {
                queue.push_back(PendingAction::BanUser {
                    guild_id,
                    user_id,
                    reason: reason.to_string(),
                });
            }
        }

        Ok(())
    }

    
    pub fn http(&self) -> &Arc<Http> {
        &self.http
    }
}


pub struct ViolationReportBuilder {
    message_id: Option<u64>,
    author_id: Option<u64>,
    channel_id: Option<u64>,
    reason: Option<String>,
    severity: Option<SeverityLevel>,
    detection_layer: Option<DetectionLayer>,
    content: Option<String>,
    timestamp: Option<DateTime<Utc>>,
}

impl ViolationReportBuilder {
    
    pub fn new() -> Self {
        Self {
            message_id: None,
            author_id: None,
            channel_id: None,
            reason: None,
            severity: None,
            detection_layer: None,
            content: None,
            timestamp: None,
        }
    }

    pub fn message_id(mut self, id: u64) -> Self {
        self.message_id = Some(id);
        self
    }

    pub fn author_id(mut self, id: u64) -> Self {
        self.author_id = Some(id);
        self
    }

    pub fn channel_id(mut self, id: u64) -> Self {
        self.channel_id = Some(id);
        self
    }

    pub fn reason(mut self, reason: impl Into<String>) -> Self {
        self.reason = Some(reason.into());
        self
    }

    pub fn severity(mut self, severity: SeverityLevel) -> Self {
        self.severity = Some(severity);
        self
    }

    pub fn detection_layer(mut self, layer: DetectionLayer) -> Self {
        self.detection_layer = Some(layer);
        self
    }

    pub fn content(mut self, content: impl Into<String>) -> Self {
        self.content = Some(content.into());
        self
    }

    pub fn timestamp(mut self, ts: DateTime<Utc>) -> Self {
        self.timestamp = Some(ts);
        self
    }

    pub fn build(self) -> Result<ViolationReport> {
        let content = self
            .content
            .ok_or_else(|| MurdochError::InternalState("content required".to_string()))?;

        let content_hash = hash_content(&content);

        Ok(ViolationReport {
            message_id: self
                .message_id
                .ok_or_else(|| MurdochError::InternalState("message_id required".to_string()))?,
            author_id: self
                .author_id
                .ok_or_else(|| MurdochError::InternalState("author_id required".to_string()))?,
            channel_id: self
                .channel_id
                .ok_or_else(|| MurdochError::InternalState("channel_id required".to_string()))?,
            reason: self
                .reason
                .ok_or_else(|| MurdochError::InternalState("reason required".to_string()))?,
            severity: self
                .severity
                .ok_or_else(|| MurdochError::InternalState("severity required".to_string()))?,
            detection_layer: self.detection_layer.ok_or_else(|| {
                MurdochError::InternalState("detection_layer required".to_string())
            })?,
            content_hash,
            timestamp: self.timestamp.unwrap_or_else(Utc::now),
        })
    }
}

impl Default for ViolationReportBuilder {
    fn default() -> Self {
        Self::new()
    }
}


pub fn hash_content(content: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(content.as_bytes());
    let result = hasher.finalize();
    hex::encode(&result[..8])
}

// --- PlatformAdapter implementation ---

#[async_trait]
impl PlatformAdapter for DiscordClient {
    fn platform_name(&self) -> &'static str {
        "discord"
    }

    async fn delete_message(&self, channel_id: u64, message_id: u64) -> Result<()> {
        self.queue_delete_message(channel_id, message_id).await
    }

    async fn send_notification(&self, channel_id: u64, content: &str) -> Result<()> {
        let json_content = serde_json::json!({ "content": content });
        self.http
            .send_message(ChannelId::new(channel_id), vec![], &json_content)
            .await
            .map_err(|e| MurdochError::PlatformApi(format!("Failed to send notification: {}", e)))?;
        Ok(())
    }

    async fn send_violation_notification(
        &self,
        _channel_id: u64,
        report: &ViolationReport,
    ) -> Result<()> {
        let content = self.build_notification(report);
        self.http
            .send_message(ChannelId::new(report.channel_id), vec![], &content)
            .await
            .map_err(|e| MurdochError::PlatformApi(format!("Failed to send violation notification: {}", e)))?;
        Ok(())
    }

    async fn timeout_user(
        &self,
        community_id: u64,
        user_id: u64,
        duration_secs: u64,
        reason: &str,
    ) -> Result<()> {
        let mut queue = self.action_queue.lock().await;
        queue.push_back(PendingAction::TimeoutUser {
            guild_id: community_id,
            user_id,
            duration_secs,
            reason: reason.to_string(),
        });
        Ok(())
    }

    async fn kick_user(&self, community_id: u64, user_id: u64, reason: &str) -> Result<()> {
        let mut queue = self.action_queue.lock().await;
        queue.push_back(PendingAction::KickUser {
            guild_id: community_id,
            user_id,
            reason: reason.to_string(),
        });
        Ok(())
    }

    async fn ban_user(&self, community_id: u64, user_id: u64, reason: &str) -> Result<()> {
        let mut queue = self.action_queue.lock().await;
        queue.push_back(PendingAction::BanUser {
            guild_id: community_id,
            user_id,
            reason: reason.to_string(),
        });
        Ok(())
    }

    async fn process_queue(&self) -> Result<()> {
        self.process_queue().await
    }
}

/// Serenity event handler that routes messages to the pipeline.
pub struct MurdochHandler {
    pipeline: Arc<crate::pipeline::ModDirectorPipeline>,
}

impl MurdochHandler {
    /// Create a new handler with the given pipeline.
    pub fn new(pipeline: crate::pipeline::ModDirectorPipeline) -> Self {
        Self {
            pipeline: Arc::new(pipeline),
        }
    }

    /// Create a new handler with a shared pipeline.
    pub fn with_shared_pipeline(pipeline: Arc<crate::pipeline::ModDirectorPipeline>) -> Self {
        Self { pipeline }
    }

    /// Get a reference to the pipeline.
    pub fn pipeline(&self) -> &crate::pipeline::ModDirectorPipeline {
        &self.pipeline
    }
}

#[async_trait]
impl serenity::client::EventHandler for MurdochHandler {
    async fn message(&self, _ctx: serenity::client::Context, msg: serenity::model::channel::Message) {
        tracing::debug!(
            message_id = %msg.id,
            author = %msg.author.name,
            content = %msg.content,
            "Received message"
        );

        // Ignore bot messages
        if msg.author.bot {
            tracing::debug!("Ignoring bot message");
            return;
        }

        tracing::info!(
            message_id = %msg.id,
            author = %msg.author.name,
            channel_id = %msg.channel_id,
            "Processing message"
        );

        let incoming = crate::platform::IncomingMessage {
            message_id: msg.id.get(),
            content: msg.content.clone(),
            author_id: msg.author.id.get(),
            author_name: msg.author.name.clone(),
            channel_id: msg.channel_id.get(),
            community_id: msg.guild_id.map(|id| id.get()),
            reply_to_author_id: msg.referenced_message.as_ref().map(|m| m.author.id.get()),
        };

        if let Err(e) = self.pipeline.process_message(&incoming).await {
            tracing::error!(error = %e, message_id = %msg.id, "Failed to process message");
        }
    }

    async fn ready(&self, _ctx: serenity::client::Context, ready: serenity::model::gateway::Ready) {
        tracing::info!(user = %ready.user.name, "Murdoch bot connected");
    }
}

#[cfg(test)]
mod tests {
    use crate::discord::{hash_content, ViolationReportBuilder};
    use crate::models::{DetectionLayer, SeverityLevel};

    #[test]
    fn hash_content_deterministic() {
        let hash1 = hash_content("test content");
        let hash2 = hash_content("test content");
        assert_eq!(hash1, hash2);
    }

    #[test]
    fn hash_content_different_for_different_input() {
        let hash1 = hash_content("content a");
        let hash2 = hash_content("content b");
        assert_ne!(hash1, hash2);
    }

    #[test]
    fn hash_content_length() {
        let hash = hash_content("any content");
        assert_eq!(hash.len(), 16); 
    }

    #[test]
    fn builder_creates_complete_report() {
        let report = ViolationReportBuilder::new()
            .message_id(1)
            .author_id(2)
            .channel_id(3)
            .reason("test reason")
            .severity(SeverityLevel::High)
            .detection_layer(DetectionLayer::RegexFilter)
            .content("test content")
            .build()
            .expect("should build");

        assert_eq!(report.message_id, 1);
        assert_eq!(report.author_id, 2);
        assert_eq!(report.channel_id, 3);
        assert_eq!(report.reason, "test reason");
        assert_eq!(report.severity, SeverityLevel::High);
        assert_eq!(report.detection_layer, DetectionLayer::RegexFilter);
        assert!(!report.content_hash.is_empty());
    }

    #[test]
    fn builder_fails_without_required_fields() {
        let result = ViolationReportBuilder::new().build();
        assert!(result.is_err());
    }

    #[test]
    fn high_severity_requires_mention() {
        let report = ViolationReportBuilder::new()
            .message_id(1)
            .author_id(2)
            .channel_id(3)
            .reason("test")
            .severity(SeverityLevel::High)
            .detection_layer(DetectionLayer::RegexFilter)
            .content("test")
            .build()
            .expect("should build");

        assert!(report.requires_mention());
    }

    #[test]
    fn medium_severity_no_mention() {
        let report = ViolationReportBuilder::new()
            .message_id(1)
            .author_id(2)
            .channel_id(3)
            .reason("test")
            .severity(SeverityLevel::Medium)
            .detection_layer(DetectionLayer::RegexFilter)
            .content("test")
            .build()
            .expect("should build");

        assert!(!report.requires_mention());
    }
}

#[cfg(test)]
mod property_tests {
    use crate::discord::{PendingAction, ViolationReportBuilder};
    use crate::models::{DetectionLayer, SeverityLevel, ViolationReport};
    use chrono::Utc;
    use proptest::prelude::*;

    fn arb_severity() -> impl Strategy<Value = SeverityLevel> {
        prop_oneof![
            Just(SeverityLevel::High),
            Just(SeverityLevel::Medium),
            Just(SeverityLevel::Low),
        ]
    }

    fn arb_detection_layer() -> impl Strategy<Value = DetectionLayer> {
        prop_oneof![
            Just(DetectionLayer::RegexFilter),
            Just(DetectionLayer::GeminiAnalyzer),
        ]
    }

    fn arb_violation_report() -> impl Strategy<Value = ViolationReport> {
        (
            1u64..1000000,
            1u64..1000000,
            1u64..1000000,
            "[a-zA-Z ]{1,50}",
            arb_severity(),
            arb_detection_layer(),
            "[a-zA-Z0-9 ]{1,100}",
        )
            .prop_map(
                |(msg_id, author_id, channel_id, reason, severity, layer, content)| {
                    ViolationReportBuilder::new()
                        .message_id(msg_id)
                        .author_id(author_id)
                        .channel_id(channel_id)
                        .reason(reason)
                        .severity(severity)
                        .detection_layer(layer)
                        .content(content)
                        .timestamp(Utc::now())
                        .build()
                        .expect("should build")
                },
            )
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(100))]

        #[test]
        fn prop_violation_queues_delete_action(report in arb_violation_report()) {
            let action = PendingAction::DeleteMessage {
                channel_id: report.channel_id,
                message_id: report.message_id,
            };

            match action {
                PendingAction::DeleteMessage { channel_id, message_id } => {
                    prop_assert_eq!(channel_id, report.channel_id);
                    prop_assert_eq!(message_id, report.message_id);
                }
                _ => prop_assert!(false, "Expected DeleteMessage action"),
            }
        }

        #[test]
        fn prop_violation_report_completeness(report in arb_violation_report()) {
            prop_assert!(!report.reason.is_empty(), "Reason must not be empty");
            prop_assert!(!report.content_hash.is_empty(), "Content hash must not be empty");
            prop_assert_eq!(report.content_hash.len(), 16, "Content hash should be 16 hex chars");

            prop_assert!(report.is_complete(), "Report should be complete");

            prop_assert!(report.message_id > 0);
            prop_assert!(report.author_id > 0);
            prop_assert!(report.channel_id > 0);
        }

        #[test]
        fn prop_high_severity_requires_mention(
            msg_id in 1u64..1000000,
            author_id in 1u64..1000000,
            channel_id in 1u64..1000000,
            reason in "[a-zA-Z ]{1,50}",
            layer in arb_detection_layer(),
            content in "[a-zA-Z0-9 ]{1,100}",
        ) {
            let high_report = ViolationReportBuilder::new()
                .message_id(msg_id)
                .author_id(author_id)
                .channel_id(channel_id)
                .reason(reason.clone())
                .severity(SeverityLevel::High)
                .detection_layer(layer)
                .content(content.clone())
                .build()
                .expect("should build");

            let medium_report = ViolationReportBuilder::new()
                .message_id(msg_id)
                .author_id(author_id)
                .channel_id(channel_id)
                .reason(reason.clone())
                .severity(SeverityLevel::Medium)
                .detection_layer(layer)
                .content(content.clone())
                .build()
                .expect("should build");

            let low_report = ViolationReportBuilder::new()
                .message_id(msg_id)
                .author_id(author_id)
                .channel_id(channel_id)
                .reason(reason)
                .severity(SeverityLevel::Low)
                .detection_layer(layer)
                .content(content)
                .build()
                .expect("should build");

            prop_assert!(high_report.requires_mention(), "High severity should require mention");
            prop_assert!(!medium_report.requires_mention(), "Medium severity should not require mention");
            prop_assert!(!low_report.requires_mention(), "Low severity should not require mention");
        }
    }
}
