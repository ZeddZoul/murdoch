use std::sync::{Arc, RwLock};

use regex::RegexSet;

use crate::error::{MurdochError, Result};
use crate::models::{FilterResult, PatternType};


pub struct PatternSet {
    pub slurs: RegexSet,
    pub invite_links: RegexSet,
    pub phishing_urls: RegexSet,
}

impl PatternSet {
    pub fn new(
        slurs: &[String],
        invite_links: &[String],
        phishing_urls: &[String],
    ) -> Result<Self> {
        Ok(Self {
            slurs: RegexSet::new(slurs)?,
            invite_links: RegexSet::new(invite_links)?,
            phishing_urls: RegexSet::new(phishing_urls)?,
        })
    }


    pub fn empty() -> Result<Self> {
        Self::new(&[], &[], &[])
    }
}


pub struct RegexFilter {
    patterns: Arc<RwLock<PatternSet>>,
}

impl RegexFilter {
    pub fn new(patterns: PatternSet) -> Self {
        Self {
            patterns: Arc::new(RwLock::new(patterns)),
        }
    }

    pub fn evaluate(&self, content: &str) -> FilterResult {
        let patterns = self
            .patterns
            .read()
            .map_err(|_| MurdochError::InternalState("lock poisoned".to_string()))
            .expect("lock should not be poisoned in tests");


        if patterns.slurs.is_match(content) {
            return FilterResult::Violation {
                reason: "Matched slur pattern".to_string(),
                pattern_type: PatternType::Slur,
            };
        }


        if patterns.invite_links.is_match(content) {
            return FilterResult::Violation {
                reason: "Matched invite link pattern".to_string(),
                pattern_type: PatternType::InviteLink,
            };
        }


        if patterns.phishing_urls.is_match(content) {
            return FilterResult::Violation {
                reason: "Matched phishing URL pattern".to_string(),
                pattern_type: PatternType::PhishingUrl,
            };
        }

        FilterResult::Pass
    }


    pub fn try_evaluate(&self, content: &str) -> Result<FilterResult> {
        let patterns = self
            .patterns
            .read()
            .map_err(|_| MurdochError::InternalState("lock poisoned".to_string()))?;

        if patterns.slurs.is_match(content) {
            return Ok(FilterResult::Violation {
                reason: "Matched slur pattern".to_string(),
                pattern_type: PatternType::Slur,
            });
        }

        if patterns.invite_links.is_match(content) {
            return Ok(FilterResult::Violation {
                reason: "Matched invite link pattern".to_string(),
                pattern_type: PatternType::InviteLink,
            });
        }

        if patterns.phishing_urls.is_match(content) {
            return Ok(FilterResult::Violation {
                reason: "Matched phishing URL pattern".to_string(),
                pattern_type: PatternType::PhishingUrl,
            });
        }

        Ok(FilterResult::Pass)
    }


    pub fn update_patterns(&self, new_patterns: PatternSet) -> Result<()> {
        let mut patterns = self
            .patterns
            .write()
            .map_err(|_| MurdochError::InternalState("lock poisoned".to_string()))?;

        *patterns = new_patterns;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use crate::filter::{PatternSet, RegexFilter};
    use crate::models::{FilterResult, PatternType};

    fn test_patterns() -> PatternSet {
        PatternSet::new(
            &["badword".to_string(), "slur\\d+".to_string()],
            &["discord\\.gg/".to_string(), "invite\\.link".to_string()],
            &["phish\\.com".to_string(), "scam\\.net".to_string()],
        )
        .expect("test patterns should compile")
    }

    #[test]
    fn evaluate_slur_match() {
        let filter = RegexFilter::new(test_patterns());
        let result = filter.evaluate("this contains badword here");

        assert!(matches!(
            result,
            FilterResult::Violation {
                pattern_type: PatternType::Slur,
                ..
            }
        ));
    }

    #[test]
    fn evaluate_slur_regex_match() {
        let filter = RegexFilter::new(test_patterns());
        let result = filter.evaluate("slur123 is bad");

        assert!(matches!(
            result,
            FilterResult::Violation {
                pattern_type: PatternType::Slur,
                ..
            }
        ));
    }

    #[test]
    fn evaluate_invite_link_match() {
        let filter = RegexFilter::new(test_patterns());
        let result = filter.evaluate("join us at discord.gg/abc123");

        assert!(matches!(
            result,
            FilterResult::Violation {
                pattern_type: PatternType::InviteLink,
                ..
            }
        ));
    }

    #[test]
    fn evaluate_phishing_match() {
        let filter = RegexFilter::new(test_patterns());
        let result = filter.evaluate("click here: http://phish.com/login");

        assert!(matches!(
            result,
            FilterResult::Violation {
                pattern_type: PatternType::PhishingUrl,
                ..
            }
        ));
    }

    #[test]
    fn evaluate_clean_message_passes() {
        let filter = RegexFilter::new(test_patterns());
        let result = filter.evaluate("hello, this is a normal message");

        assert_eq!(result, FilterResult::Pass);
    }

    #[test]
    fn update_patterns_runtime() {
        let filter = RegexFilter::new(PatternSet::empty().expect("empty should work"));

        assert_eq!(filter.evaluate("newbadword"), FilterResult::Pass);

 
        let new_patterns = PatternSet::new(&["newbadword".to_string()], &[], &[])
            .expect("new patterns should compile");
        filter
            .update_patterns(new_patterns)
            .expect("update should succeed");

        assert!(matches!(
            filter.evaluate("newbadword"),
            FilterResult::Violation {
                pattern_type: PatternType::Slur,
                ..
            }
        ));
    }

    #[test]
    fn empty_patterns_pass_everything() {
        let filter = RegexFilter::new(PatternSet::empty().expect("empty should work"));

        assert_eq!(filter.evaluate("anything goes"), FilterResult::Pass);
        assert_eq!(filter.evaluate("discord.gg/test"), FilterResult::Pass);
    }
}

#[cfg(test)]
mod property_tests {
    use crate::filter::{PatternSet, RegexFilter};
    use crate::models::{FilterResult, PatternType};
    use proptest::prelude::*;


    fn string_containing(pattern: &str) -> impl Strategy<Value = String> {
        let pattern = pattern.to_string();
        ("[a-z ]{0,20}", "[a-z ]{0,20}")
            .prop_map(move |(prefix, suffix)| format!("{}{}{}", prefix, pattern, suffix))
    }

    fn clean_string() -> impl Strategy<Value = String> {
  
        "[a-z ]{1,50}".prop_filter("must not contain patterns", |s| {
            !s.contains("badword")
                && !s.contains("discord.gg")
                && !s.contains("phish.com")
                && !s.contains("slur")
        })
    }

    fn test_patterns() -> PatternSet {
        PatternSet::new(
            &["badword".to_string()],
            &["discord\\.gg".to_string()],
            &["phish\\.com".to_string()],
        )
        .expect("test patterns should compile")
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(100))]

   
        #[test]
        fn prop_slur_pattern_flags_violation(content in string_containing("badword")) {
            let filter = RegexFilter::new(test_patterns());
            let result = filter.evaluate(&content);

            prop_assert!(
                matches!(result, FilterResult::Violation { pattern_type: PatternType::Slur, .. }),
                "Content '{}' should match slur pattern, got {:?}", content, result
            );
        }

        #[test]
        fn prop_invite_pattern_flags_violation(content in string_containing("discord.gg")) {
            let filter = RegexFilter::new(test_patterns());
            let result = filter.evaluate(&content);

            prop_assert!(
                matches!(result, FilterResult::Violation { pattern_type: PatternType::InviteLink, .. }),
                "Content '{}' should match invite pattern, got {:?}", content, result
            );
        }

        #[test]
        fn prop_phishing_pattern_flags_violation(content in string_containing("phish.com")) {
            let filter = RegexFilter::new(test_patterns());
            let result = filter.evaluate(&content);

            prop_assert!(
                matches!(result, FilterResult::Violation { pattern_type: PatternType::PhishingUrl, .. }),
                "Content '{}' should match phishing pattern, got {:?}", content, result
            );
        }

        #[test]
        fn prop_clean_messages_pass(content in clean_string()) {
            let filter = RegexFilter::new(test_patterns());
            let result = filter.evaluate(&content);

            prop_assert!(
                result == FilterResult::Pass,
                "Clean content '{}' should pass, got {:?}", content, result
            );
        }


        #[test]
        fn prop_runtime_pattern_updates(
            new_pattern in "[a-z]{3,10}",
            test_content in "[a-z ]{5,30}"
        ) {

            let filter = RegexFilter::new(PatternSet::empty().expect("empty should work"));


            prop_assert_eq!(filter.evaluate(&test_content), FilterResult::Pass);


            let content_with_pattern = format!("{} {}", test_content, new_pattern);
            let new_patterns = PatternSet::new(std::slice::from_ref(&new_pattern), &[], &[])
                .expect("pattern should compile");
            filter.update_patterns(new_patterns).expect("update should succeed");

            let result = filter.evaluate(&content_with_pattern);
            prop_assert!(
                matches!(result, FilterResult::Violation { pattern_type: PatternType::Slur, .. }),
                "Content '{}' should match new pattern '{}', got {:?}",
                content_with_pattern, new_pattern, result
            );
        }
    }
}