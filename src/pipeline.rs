//! Mod-Director pipeline orchestration.
//!
//! Composes RegexFilter, MessageBuffer, GeminiAnalyzer, and a pluggable PlatformAdapter
//! into a unified message processing pipeline with warning system integration.
//!
//! This module is platform-agnostic — it operates on `IncomingMessage` and delegates
//! all platform actions through the `PlatformAdapter` trait.

use std::sync::Arc;

use chrono::Utc;
use tokio::sync::RwLock;

use crate::analyzer::{GeminiAnalyzer, EnhancedAnalysisResponse};
use crate::buffer::MessageBuffer;
use crate::context::{ContextMessage, ContextTracker};
use crate::database::Database;
use crate::discord::ViolationReportBuilder;
use crate::error::Result;
use crate::filter::RegexFilter;
use crate::models::{BufferedMessage, DetectionLayer, FilterResult, FlushTrigger, SeverityLevel};
use crate::platform::{IncomingMessage, PlatformAdapter};
use crate::rules::RulesEngine;
use crate::warnings::WarningSystem;

/// The Mod-Director pipeline orchestrator.
///
/// Platform-agnostic: accepts `IncomingMessage` and delegates actions
/// through any `PlatformAdapter` implementation.
#[derive(Clone)]
pub struct ModDirectorPipeline {
    /// Layer 1: Regex filter for instant pattern matching.
    regex_filter: Arc<RegexFilter>,
    /// Layer 2: Message buffer for batching.
    message_buffer: Arc<MessageBuffer>,
    /// Layer 3: Gemini analyzer for semantic analysis.
    gemini_analyzer: Option<Arc<GeminiAnalyzer>>,
    /// Platform adapter for executing moderation actions.
    platform: Arc<dyn PlatformAdapter>,
    /// Whether Gemini is available (for graceful degradation).
    gemini_available: Arc<RwLock<bool>>,
    /// Conversation context tracker.
    context_tracker: Arc<ContextTracker>,
    /// Rules engine for server-specific rules.
    rules_engine: Option<Arc<RulesEngine>>,
    /// Warning system for escalation.
    warning_system: Option<Arc<WarningSystem>>,
    /// WebSocket manager for real-time updates.
    websocket_manager: Option<Arc<crate::websocket::WebSocketManager>>,
    /// Database for server config.
    database: Option<Arc<Database>>,
}

impl ModDirectorPipeline {
    pub fn new(
        regex_filter: RegexFilter,
        message_buffer: MessageBuffer,
        gemini_analyzer: Option<GeminiAnalyzer>,
        platform: Arc<dyn PlatformAdapter>,
    ) -> Self {
        Self {
            regex_filter: Arc::new(regex_filter),
            message_buffer: Arc::new(message_buffer),
            gemini_analyzer: gemini_analyzer.map(Arc::new),
            platform,
            gemini_available: Arc::new(RwLock::new(true)),
            context_tracker: Arc::new(ContextTracker::new()),
            rules_engine: None,
            warning_system: None,
            websocket_manager: None,
            database: None,
        }
    }

    pub fn with_rules_engine(mut self, rules_engine: RulesEngine) -> Self {
        self.rules_engine = Some(Arc::new(rules_engine));
        self
    }

    pub fn with_warning_system(mut self, warning_system: Arc<WarningSystem>) -> Self {
        self.warning_system = Some(warning_system);
        self
    }

    pub fn with_websocket_manager(
        mut self,
        websocket_manager: Arc<crate::websocket::WebSocketManager>,
    ) -> Self {
        self.websocket_manager = Some(websocket_manager);
        self
    }

    pub fn with_database(mut self, database: Arc<Database>) -> Self {
        self.database = Some(database);
        self
    }

    /// Get server config from database, with defaults if not configured.
    async fn get_server_config(&self, guild_id: u64) -> crate::database::ServerConfig {
        if let Some(db) = &self.database {
            match db.get_server_config(guild_id).await {
                Ok(config) => config,
                Err(e) => {
                    tracing::warn!(guild_id = guild_id, error = %e, "Failed to get server config, using defaults");
                    crate::database::ServerConfig::new(guild_id)
                }
            }
        } else {
            crate::database::ServerConfig::new(guild_id)
        }
    }

    /// Runs a message through regex → buffer → Gemini analysis.
    pub async fn process_message(&self, message: &IncomingMessage) -> Result<()> {
        let context_msg = ContextMessage {
            message_id: message.message_id,
            author_id: message.author_id,
            author_name: message.author_name.clone(),
            content: message.content.clone(),
            timestamp: Utc::now(),
            is_reply_to: message.reply_to_author_id,
            channel_id: message.channel_id,
        };
        self.context_tracker.add_message(context_msg).await;

        let filter_result = self.regex_filter.evaluate(&message.content);

        match filter_result {
            FilterResult::Violation {
                reason,
                pattern_type,
            } => {
                // Immediate violation from regex
                let severity = match pattern_type {
                    crate::models::PatternType::Slur => SeverityLevel::High,
                    crate::models::PatternType::InviteLink => SeverityLevel::Medium,
                    crate::models::PatternType::PhishingUrl => SeverityLevel::High,
                    crate::models::PatternType::Spam => SeverityLevel::Medium,
                };

                let report = ViolationReportBuilder::new()
                    .message_id(message.message_id)
                    .author_id(message.author_id)
                    .channel_id(message.channel_id)
                    .reason(format!("{} ({:?})", reason, pattern_type))
                    .severity(severity)
                    .detection_layer(DetectionLayer::RegexFilter)
                    .content(&message.content)
                    .timestamp(Utc::now())
                    .build()?;

                // Delete message and send notification via platform adapter
                self.platform.delete_message(message.channel_id, message.message_id).await?;
                self.platform.send_violation_notification(message.channel_id, &report).await?;

                // Record violation and execute warning action
                if let Some(community_id) = message.community_id {
                    self.handle_warning_escalation(
                        community_id,
                        message.author_id,
                        message.message_id,
                        &format!("{} ({:?})", reason, pattern_type),
                        &severity,
                        "regex",
                    )
                    .await?;

                    // Broadcast violation event to WebSocket clients
                    let action_taken = "message_deleted"; // Regex violations always delete
                    self.broadcast_violation_event(
                        community_id,
                        message.author_id,
                        match severity {
                            SeverityLevel::High => "high",
                            SeverityLevel::Medium => "medium",
                            SeverityLevel::Low => "low",
                        },
                        &format!("{} ({:?})", reason, pattern_type),
                        action_taken,
                    )
                    .await;
                }

                self.platform.process_queue().await?;

                tracing::info!(
                    message_id = message.message_id,
                    author_id = message.author_id,
                    "Regex filter violation detected"
                );
            }
            FilterResult::Pass => {
                // Check if Gemini is available
                let gemini_available = *self.gemini_available.read().await;

                if gemini_available && self.gemini_analyzer.is_some() {
                    let guild_id = message.community_id.unwrap_or(0);
                    let server_config = self.get_server_config(guild_id).await;

                    let (threshold, _timeout) = match server_config.moderation_tier {
                        crate::models::ModerationTier::Free => (15, 20),
                        crate::models::ModerationTier::Standard => (10, 10),
                        crate::models::ModerationTier::Pro => (5, 3),
                    };

                    let buffered = BufferedMessage {
                        message_id: message.message_id,
                        content: message.content.clone(),
                        author_id: message.author_id,
                        channel_id: message.channel_id,
                        community_id: message.community_id,
                        timestamp: Utc::now(),
                    };

                    if let Some(trigger) = self.message_buffer.add_for_guild(guild_id, buffered, threshold) {
                        if matches!(trigger, FlushTrigger::CountThreshold) {
                            self.flush_buffer_for_guild(guild_id).await?;
                        }
                    }
                }
                // If Gemini unavailable, message passes through (graceful degradation)
            }
        }

        Ok(())
    }

    /// Handle warning escalation for a violation.
    async fn handle_warning_escalation(
        &self,
        community_id: u64,
        user_id: u64,
        message_id: u64,
        reason: &str,
        severity: &SeverityLevel,
        detection_type: &str,
    ) -> Result<()> {
        let Some(warning_system) = &self.warning_system else {
            return Ok(());
        };

        let severity_str = match severity {
            SeverityLevel::High => "high",
            SeverityLevel::Medium => "medium",
            SeverityLevel::Low => "low",
        };

        let warning_level = warning_system
            .record_violation(
                user_id,
                community_id,
                message_id,
                reason,
                severity_str,
                detection_type,
            )
            .await?;

        // Execute the appropriate platform action
        self.platform
            .execute_warning_action(community_id, user_id, &warning_level, reason)
            .await?;

        // If user was kicked, mark them as kicked for future escalation
        if warning_level == crate::warnings::WarningLevel::Kick {
            warning_system
                .mark_kicked(user_id, community_id)
                .await?;
        }

        tracing::info!(
            user_id = user_id,
            community_id = community_id,
            warning_level = ?warning_level,
            "Warning escalation applied"
        );

        Ok(())
    }

    /// Handle warning escalation silently (record violation, return level, don't queue action).
    /// This is used when we want to accumulate violations and send a summarized notification.
    async fn handle_warning_escalation_silent(
        &self,
        community_id: u64,
        user_id: u64,
        message_id: u64,
        reason: &str,
        severity: &SeverityLevel,
        detection_type: &str,
    ) -> Result<crate::warnings::WarningLevel> {
        let Some(warning_system) = &self.warning_system else {
            return Ok(crate::warnings::WarningLevel::Warning);
        };

        let severity_str = match severity {
            SeverityLevel::High => "high",
            SeverityLevel::Medium => "medium",
            SeverityLevel::Low => "low",
        };

        let warning_level = warning_system
            .record_violation(
                user_id,
                community_id,
                message_id,
                reason,
                severity_str,
                detection_type,
            )
            .await?;

        // If user was kicked, mark them as kicked for future escalation
        if warning_level == crate::warnings::WarningLevel::Kick {
            warning_system
                .mark_kicked(user_id, community_id)
                .await?;
        }

        tracing::debug!(
            user_id = user_id,
            community_id = community_id,
            warning_level = ?warning_level,
            "Warning recorded (silent)"
        );

        Ok(warning_level)
    }

    /// Broadcast violation event to WebSocket clients.
    async fn broadcast_violation_event(
        &self,
        guild_id: u64,
        user_id: u64,
        severity: &str,
        reason: &str,
        action_taken: &str,
    ) {
        if let Some(ws_manager) = &self.websocket_manager {
            let event = crate::websocket::WsEvent::Violation(crate::websocket::ViolationEvent {
                guild_id: guild_id.to_string(),
                user_id: user_id.to_string(),
                username: None, // Will be enriched by frontend if needed
                severity: severity.to_string(),
                reason: reason.to_string(),
                action_taken: action_taken.to_string(),
                timestamp: chrono::Utc::now().to_rfc3339(),
            });

            if let Err(e) = ws_manager.broadcast_to_guild(&guild_id.to_string(), event) {
                tracing::error!("Failed to broadcast violation event: {}", e);
            }
        }
    }

    /// Retrieve rules from the rules engine.
    async fn get_server_rules(&self, guild_id: Option<u64>) -> Option<String> {
        let rules_engine = self.rules_engine.as_ref()?;
        let guild_id = guild_id?;
        match rules_engine.get_rules(guild_id).await {
            Ok(Some(rules)) => {
                tracing::debug!(
                    community_id = guild_id,
                    "Using server-specific rules for analysis"
                );
                Some(rules.rules_text)
            }
            Ok(None) => {
                tracing::debug!(community_id = guild_id, "No server rules configured");
                None
            }
            Err(e) => {
                tracing::warn!(community_id = guild_id, error = %e, "Failed to fetch server rules");
                None
            }
        }
    }

    /// Flush the message buffer for a specific guild and process with Gemini.
    pub async fn flush_buffer_for_guild(&self, guild_id: u64) -> Result<()> {
        let Some(analyzer) = &self.gemini_analyzer else {
            return Ok(());
        };

        let messages = self.message_buffer.flush_guild(guild_id);
        if messages.is_empty() {
            return Ok(());
        }

        tracing::debug!(guild_id = guild_id, count = messages.len(), "Flushing buffer to Gemini");

        // Get channel ID from first message for context
        let channel_id = messages.first().map(|m| m.channel_id).unwrap_or(0);

        let server_config = self.get_server_config(guild_id).await;

        // Get server rules if available
        let server_rules = self.get_server_rules(Some(guild_id)).await;

        // Get conversation context
        let context = self
            .context_tracker
            .get_context(channel_id, server_rules)
            .await;

        // Use enhanced analysis with context
        match analyzer
            .analyze_with_context(messages.clone(), context)
            .await
        {
            Ok(response) => {
                // Mark Gemini as available
                *self.gemini_available.write().await = true;

                // Process response
                self.process_analysis_response(response, &messages, &server_config).await?;
            }
            Err(e) => {
                tracing::error!(guild_id = guild_id, error = %e, "Gemini analysis failed, returning messages to buffer");

                // Mark Gemini as available for graceful degradation
                *self.gemini_available.write().await = false;

                // Return messages to buffer for retry
                self.message_buffer.return_messages_to_guild(guild_id, messages);
            }
        }

        Ok(())
    }

    /// Process analysis response violations and execute warnings/notifications.
    async fn process_analysis_response(
        &self,
        response: EnhancedAnalysisResponse,
        messages: &[BufferedMessage],
        server_config: &crate::database::ServerConfig,
    ) -> Result<()> {
        // Handle coordinated harassment if detected
        if response.coordinated_harassment.is_valid() {
            tracing::warn!(
                target_user = ?response.coordinated_harassment.target_user_id,
                participants = ?response.coordinated_harassment.participant_ids,
                "Coordinated harassment detected"
            );
        }

        // Handle escalation detection
        if response.escalation_detected {
            tracing::warn!(
                escalating_user = ?response.escalating_user_id,
                "Escalation pattern detected"
            );
        }

        // Group violations by user for summarized notifications
        use std::collections::HashMap;
        let mut user_violations: HashMap<u64, Vec<crate::models::ViolationReport>> =
            HashMap::new();
        let mut user_warning_levels: HashMap<u64, crate::warnings::WarningLevel> =
            HashMap::new();
        let mut user_channel_ids: HashMap<u64, u64> = HashMap::new();
        let mut user_community_ids: HashMap<u64, u64> = HashMap::new();

        for violation in response.violations {
            // Find the original message
            let Some(original) = messages
                .iter()
                .find(|m| m.message_id.to_string() == violation.message_id)
            else {
                continue;
            };

            let severity = SeverityLevel::from_score(violation.severity);

            // Skip violations below server's severity threshold
            if violation.severity < server_config.severity_threshold {
                tracing::debug!(
                    message_id = %original.message_id,
                    severity = violation.severity,
                    threshold = server_config.severity_threshold,
                    "Skipping violation below threshold"
                );
                continue;
            }

            let report = ViolationReportBuilder::new()
                .message_id(original.message_id)
                .author_id(original.author_id)
                .channel_id(original.channel_id)
                .reason(violation.reason.clone())
                .severity(severity)
                .detection_layer(DetectionLayer::GeminiAnalyzer)
                .content(&original.content)
                .timestamp(Utc::now())
                .build()?;

            // Queue message deletion
            self.platform
                .delete_message(original.channel_id, original.message_id)
                .await?;

            let user_id = original.author_id;
            user_violations.entry(user_id).or_default().push(report);
            user_channel_ids.insert(user_id, original.channel_id);
            if let Some(community_id) = original.community_id {
                user_community_ids.insert(user_id, community_id);
            }

            // Record violation and get warning level
            if let Some(community_id) = original.community_id {
                let warning_level = self
                    .handle_warning_escalation_silent(
                        community_id,
                        original.author_id,
                        original.message_id,
                        &violation.reason,
                        &severity,
                        "ai",
                    )
                    .await?;

                // Keep highest warning level for this user
                let current_level = user_warning_levels
                    .get(&user_id)
                    .cloned()
                    .unwrap_or(crate::warnings::WarningLevel::None);
                if warning_level > current_level {
                    user_warning_levels.insert(user_id, warning_level);
                }

                // Broadcast violation event to WebSocket clients
                self.broadcast_violation_event(
                    community_id,
                    user_id,
                    match severity {
                        SeverityLevel::High => "high",
                        SeverityLevel::Medium => "medium",
                        SeverityLevel::Low => "low",
                    },
                    &violation.reason,
                    "message_deleted",
                )
                .await;
            }

            tracing::info!(
                message_id = %original.message_id,
                author_id = %original.author_id,
                severity = ?severity,
                "Gemini analyzer violation detected"
            );
        }

        // Send summarized notification per user
        for (user_id, violations) in user_violations {
            if violations.is_empty() {
                continue;
            }

            let Some(channel_id) = user_channel_ids.get(&user_id).cloned() else {
                tracing::warn!(
                    user_id = user_id,
                    "No channel ID for user, skipping notification"
                );
                continue;
            };
            let warning_level = user_warning_levels
                .get(&user_id)
                .cloned()
                .unwrap_or(crate::warnings::WarningLevel::Warning);

            // Queue the warning action (timeout/kick/ban)
            if let Some(community_id) = user_community_ids.get(&user_id) {
                let first_reason = violations
                    .first()
                    .map(|v| v.reason.as_str())
                    .unwrap_or("Multiple violations");
                self.platform
                    .execute_warning_action(
                        *community_id,
                        user_id,
                        &warning_level,
                        first_reason,
                    )
                    .await?;
            }

            // Queue summarized notification
            self.platform
                .send_summary_notification(
                    channel_id,
                    user_id,
                    &violations,
                    &warning_level,
                )
                .await?;

            tracing::info!(user_id = user_id, "Sent summarized violation notification");
        }

        self.platform.process_queue().await?;
        Ok(())
    }

    /// Flush the message buffer and process with Gemini (compatibility/default).
    pub async fn flush_buffer(&self) -> Result<()> {
        self.flush_buffer_for_guild(0).await
    }

    /// Check if a timeout flush is needed.
    pub fn should_flush(&self) -> bool {
        self.message_buffer.should_flush().is_some()
    }

    /// Get reference to the message buffer.
    pub fn buffer(&self) -> &MessageBuffer {
        &self.message_buffer
    }

    /// Check if Gemini is currently available.
    pub async fn is_gemini_available(&self) -> bool {
        *self.gemini_available.read().await
    }

    /// Set Gemini availability (for testing).
    pub async fn set_gemini_available(&self, available: bool) {
        *self.gemini_available.write().await = available;
    }
}



/// Spawn a background task to check for timeout flushes.
pub fn spawn_flush_task(pipeline: Arc<ModDirectorPipeline>) {
    tokio::spawn(async move {
        let mut interval = tokio::time::interval(std::time::Duration::from_secs(1));

        loop {
            interval.tick().await;

            // 1. Check guild 0 (compatibility / tests)
            if pipeline.should_flush() {
                if let Err(e) = pipeline.flush_buffer().await {
                    tracing::error!(error = %e, "Timeout flush for guild 0 failed");
                }
            }

            // 2. Check active guilds
            let active_guilds = pipeline.buffer().active_guilds();
            for guild_id in active_guilds {
                let config = pipeline.get_server_config(guild_id).await;
                let timeout_secs = match config.moderation_tier {
                    crate::models::ModerationTier::Free => 20,
                    crate::models::ModerationTier::Standard => 10,
                    crate::models::ModerationTier::Pro => 3,
                };

                if pipeline.buffer().should_flush_guild(guild_id, timeout_secs) {
                    if let Err(e) = pipeline.flush_buffer_for_guild(guild_id).await {
                        tracing::error!(guild_id = guild_id, error = %e, "Timeout flush failed");
                    }
                }
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use crate::buffer::MessageBuffer;
    use crate::filter::{PatternSet, RegexFilter};
    use crate::models::FilterResult;
    use crate::pipeline::ModDirectorPipeline;
    use crate::platform::PlatformAdapter;
    use crate::error::Result;
    use crate::models::ViolationReport;
    use async_trait::async_trait;
    use std::sync::Arc;

    struct MockAdapter;

    #[async_trait]
    impl PlatformAdapter for MockAdapter {
        fn platform_name(&self) -> &'static str { "mock" }
        async fn delete_message(&self, _channel_id: u64, _message_id: u64) -> Result<()> { Ok(()) }
        async fn send_notification(&self, _channel_id: u64, _content: &str) -> Result<()> { Ok(()) }
        async fn send_violation_notification(&self, _channel_id: u64, _report: &ViolationReport) -> Result<()> { Ok(()) }
        async fn timeout_user(&self, _community_id: u64, _user_id: u64, _duration_secs: u64, _reason: &str) -> Result<()> { Ok(()) }
        async fn kick_user(&self, _community_id: u64, _user_id: u64, _reason: &str) -> Result<()> { Ok(()) }
        async fn ban_user(&self, _community_id: u64, _user_id: u64, _reason: &str) -> Result<()> { Ok(()) }
        async fn process_queue(&self) -> Result<()> { Ok(()) }
    }

    fn test_pipeline() -> ModDirectorPipeline {
        let patterns =
            PatternSet::new(&["badword".to_string()], &["discord\\.gg".to_string()], &[])
                .expect("patterns should compile");

        let regex_filter = RegexFilter::new(patterns);
        let message_buffer = MessageBuffer::with_config(10, 30);
        let platform = Arc::new(MockAdapter);

        ModDirectorPipeline::new(regex_filter, message_buffer, None, platform)
    }

    #[test]
    fn pipeline_regex_filter_works() {
        let pipeline = test_pipeline();

        // Test that regex filter is accessible
        let result = pipeline.regex_filter.evaluate("contains badword here");
        assert!(matches!(result, FilterResult::Violation { .. }));

        let result = pipeline.regex_filter.evaluate("clean message");
        assert!(matches!(result, FilterResult::Pass));
    }

    #[tokio::test]
    async fn pipeline_graceful_degradation() {
        let pipeline = test_pipeline();

        // Initially available
        assert!(pipeline.is_gemini_available().await);

        // Set unavailable
        pipeline.set_gemini_available(false).await;
        assert!(!pipeline.is_gemini_available().await);

        // Set available again
        pipeline.set_gemini_available(true).await;
        assert!(pipeline.is_gemini_available().await);
    }
}

#[cfg(test)]
mod property_tests {
    use crate::buffer::MessageBuffer;
    use crate::filter::{PatternSet, RegexFilter};
    use crate::pipeline::ModDirectorPipeline;
    use crate::platform::{PlatformAdapter};
    use crate::error::Result;
    use crate::models::ViolationReport;
    use async_trait::async_trait;
    use proptest::prelude::*;
    use std::sync::Arc;

    struct MockAdapter;

    #[async_trait]
    impl PlatformAdapter for MockAdapter {
        fn platform_name(&self) -> &'static str { "mock" }
        async fn delete_message(&self, _channel_id: u64, _message_id: u64) -> Result<()> { Ok(()) }
        async fn send_notification(&self, _channel_id: u64, _content: &str) -> Result<()> { Ok(()) }
        async fn send_violation_notification(&self, _channel_id: u64, _report: &ViolationReport) -> Result<()> { Ok(()) }
        async fn timeout_user(&self, _community_id: u64, _user_id: u64, _duration_secs: u64, _reason: &str) -> Result<()> { Ok(()) }
        async fn kick_user(&self, _community_id: u64, _user_id: u64, _reason: &str) -> Result<()> { Ok(()) }
        async fn ban_user(&self, _community_id: u64, _user_id: u64, _reason: &str) -> Result<()> { Ok(()) }
        async fn process_queue(&self) -> Result<()> { Ok(()) }
    }

    fn test_pipeline_with_gemini(gemini_available: bool) -> ModDirectorPipeline {
        let patterns =
            PatternSet::new(&["badword".to_string()], &[], &[]).expect("patterns should compile");

        let regex_filter = RegexFilter::new(patterns);
        let message_buffer = MessageBuffer::with_config(10, 30);
        let platform = Arc::new(MockAdapter);

        let pipeline = ModDirectorPipeline::new(regex_filter, message_buffer, None, platform);

        // Set initial availability synchronously via internal state
        // (In real code, this would be set based on actual API availability)
        let rt = tokio::runtime::Runtime::new().unwrap();
        rt.block_on(async {
            pipeline.set_gemini_available(gemini_available).await;
        });

        pipeline
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(100))]

        /// **Feature: murdoch-discord-bot, Property 13: Graceful Degradation on Gemini Unavailability**
        /// **Validates: Requirements 5.3**
        ///
        /// For any period when the Gemini API is unavailable, the system SHALL
        /// continue processing messages through regex-only filtering.
        #[test]
        fn prop_graceful_degradation_regex_still_works(
            clean_content in "[a-z ]{5,50}".prop_filter("no badword", |s| !s.contains("badword")),
            bad_content in "[a-z ]{0,20}badword[a-z ]{0,20}",
        ) {
            // Test with Gemini unavailable
            let pipeline = test_pipeline_with_gemini(false);

            // Regex filter should still work
            let clean_result = pipeline.regex_filter.evaluate(&clean_content);
            prop_assert!(
                matches!(clean_result, crate::models::FilterResult::Pass),
                "Clean content should pass even when Gemini unavailable"
            );

            let bad_result = pipeline.regex_filter.evaluate(&bad_content);
            prop_assert!(
                matches!(bad_result, crate::models::FilterResult::Violation { .. }),
                "Bad content should be caught by regex even when Gemini unavailable"
            );
        }

        /// Verify that availability state can be toggled.
        #[test]
        fn prop_availability_toggle(initial in any::<bool>(), final_state in any::<bool>()) {
            let pipeline = test_pipeline_with_gemini(initial);

            let rt = tokio::runtime::Runtime::new().unwrap();
            rt.block_on(async {
                // Verify initial state
                prop_assert_eq!(pipeline.is_gemini_available().await, initial);

                // Toggle to final state
                pipeline.set_gemini_available(final_state).await;
                prop_assert_eq!(pipeline.is_gemini_available().await, final_state);

                Ok(())
            })?;
        }
    }
}
