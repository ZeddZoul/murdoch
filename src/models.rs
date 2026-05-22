

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};


#[derive(Debug, Clone)]
pub struct BufferedMessage {
    pub message_id: u64,
    pub content: String,
    pub author_id: u64,
    pub channel_id: u64,
    pub community_id: Option<u64>,
    pub timestamp: DateTime<Utc>,
}


#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Violation {
    pub message_id: String,
    pub reason: String,
    pub severity: f32,
}




/// Severity classification for detected violations.
///
/// Thresholds:
///  - High:   score >= 0.7
///  - Medium: score >= 0.4
///  - Low:    score <  0.4


#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SeverityLevel {
    High,
    Medium,
    Low,
}

impl SeverityLevel {
    pub fn from_score(score: f32) -> Self {
        if score >= 0.7 {
            SeverityLevel::High
        } else if score >= 0.4 {
            SeverityLevel::Medium
        } else {
            SeverityLevel::Low
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            SeverityLevel::High => "High",
            SeverityLevel::Medium => "Medium",
            SeverityLevel::Low => "Low",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DetectionLayer {
    RegexFilter,
    GeminiAnalyzer,
}

#[derive(Debug, Clone)]
pub struct ViolationReport {
    pub message_id: u64,
    pub author_id: u64,
    pub channel_id: u64,
    pub reason: String,
    pub severity: SeverityLevel,
    pub detection_layer: DetectionLayer,
    pub content_hash: String,
    pub timestamp: DateTime<Utc>,
}

impl ViolationReport {
    pub fn is_complete(&self) -> bool {
        !self.reason.is_empty() && !self.content_hash.is_empty()
    }

    pub fn requires_mention(&self) -> bool {
        self.severity == SeverityLevel::High
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PatternType {
    Slur,
    InviteLink,
    PhishingUrl,
    Spam,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FilterResult {
    Violation {
        reason: String,
        pattern_type: PatternType,
    },
    Pass,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FlushTrigger {
    CountThreshold,
    Timeout,
    Manual,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ModerationTier {
    Free = 1,
    Standard = 2,
    Pro = 3,
}

impl Default for ModerationTier {
    fn default() -> Self {
        ModerationTier::Standard
    }
}

#[cfg(test)]
mod tests {
    use crate::models::{DetectionLayer, SeverityLevel, ViolationReport};
    use chrono::Utc;

    #[test]
    fn severity_from_score_high() {
        assert_eq!(SeverityLevel::from_score(0.7), SeverityLevel::High);
        assert_eq!(SeverityLevel::from_score(0.8), SeverityLevel::High);
        assert_eq!(SeverityLevel::from_score(1.0), SeverityLevel::High);
    }

    #[test]
    fn severity_from_score_medium() {
        assert_eq!(SeverityLevel::from_score(0.4), SeverityLevel::Medium);
        assert_eq!(SeverityLevel::from_score(0.5), SeverityLevel::Medium);
        assert_eq!(SeverityLevel::from_score(0.69), SeverityLevel::Medium);
    }

    #[test]
    fn severity_from_score_low() {
        assert_eq!(SeverityLevel::from_score(0.0), SeverityLevel::Low);
        assert_eq!(SeverityLevel::from_score(0.2), SeverityLevel::Low);
        assert_eq!(SeverityLevel::from_score(0.39), SeverityLevel::Low);
    }

    #[test]
    fn violation_report_completeness() {
        let report = ViolationReport {
            message_id: 1,
            author_id: 2,
            channel_id: 3,
            reason: "test reason".to_string(),
            severity: SeverityLevel::High,
            detection_layer: DetectionLayer::RegexFilter,
            content_hash: "abc123".to_string(),
            timestamp: Utc::now(),
        };
        assert!(report.is_complete());
    }

    #[test]
    fn violation_report_incomplete_empty_reason() {
        let report = ViolationReport {
            message_id: 1,
            author_id: 2,
            channel_id: 3,
            reason: "".to_string(),
            severity: SeverityLevel::High,
            detection_layer: DetectionLayer::RegexFilter,
            content_hash: "abc123".to_string(),
            timestamp: Utc::now(),
        };
        assert!(!report.is_complete());
    }

    #[test]
    fn high_severity_requires_mention() {
        let report = ViolationReport {
            message_id: 1,
            author_id: 2,
            channel_id: 3,
            reason: "test".to_string(),
            severity: SeverityLevel::High,
            detection_layer: DetectionLayer::RegexFilter,
            content_hash: "abc".to_string(),
            timestamp: Utc::now(),
        };
        assert!(report.requires_mention());
    }

    #[test]
    fn medium_severity_no_mention() {
        let report = ViolationReport {
            message_id: 1,
            author_id: 2,
            channel_id: 3,
            reason: "test".to_string(),
            severity: SeverityLevel::Medium,
            detection_layer: DetectionLayer::RegexFilter,
            content_hash: "abc".to_string(),
            timestamp: Utc::now(),
        };
        assert!(!report.requires_mention());
    }
}

#[cfg(test)]
mod property_tests {
    use crate::models::SeverityLevel;
    use proptest::prelude::*;

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(100))]

        #[test]
        fn prop_severity_classification(score in 0.0f32..=1.0f32) {
            let level = SeverityLevel::from_score(score);

            if score >= 0.7 {
                prop_assert_eq!(level, SeverityLevel::High,
                    "Score {} should be High, got {:?}", score, level);
            } else if score >= 0.4 {
                prop_assert_eq!(level, SeverityLevel::Medium,
                    "Score {} should be Medium, got {:?}", score, level);
            } else {
                prop_assert_eq!(level, SeverityLevel::Low,
                    "Score {} should be Low, got {:?}", score, level);
            }
        }

        #[test]
        fn prop_severity_boundaries(score in prop_oneof![
            Just(0.0f32),
            Just(0.39f32),
            Just(0.4f32),
            Just(0.69f32),
            Just(0.7f32),
            Just(1.0f32),
        ]) {
            let level = SeverityLevel::from_score(score);

            match score {
                s if s >= 0.7 => prop_assert_eq!(level, SeverityLevel::High),
                s if s >= 0.4 => prop_assert_eq!(level, SeverityLevel::Medium),
                _ => prop_assert_eq!(level, SeverityLevel::Low),
            }
        }
    }
}
