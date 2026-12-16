use super::types::{RoutingMode, Tier};
use crate::error::{AppError, Result};
use regex::Regex;
use std::sync::OnceLock;
#[derive(Debug, Clone, PartialEq)]
pub enum Decision {
    Routed(Tier, &'static str),
    Ambiguous,
}
fn patterns() -> &'static Vec<Regex> {
    static PATTERNS: OnceLock<Vec<Regex>> = OnceLock::new();
    PATTERNS.get_or_init(|| [
        r"(?i)```(?:python|py|javascript|js|typescript|ts|tsx|jsx|java|c\+\+|cpp|c|rust|rs|go|sql|swift|kotlin|bash|sh|html|css|ruby|php|json|yaml)\b",
        r"(?i)(traceback \(most recent call last\)|syntaxerror:|typeerror:|referenceerror:|error\[E\d{3,}\]|\bsegmentation fault\b)",
        r"(?im)^\s*(?:def \w+\([^\n]*\):|fn \w+\(|(?:const|let|var) \w+\s*=|SELECT\s+.+\s+FROM\b|import \w+ from |#include\s*<)",
        r"(?i)\b(?:write|fix|debug|refactor|compile|implement|unit[- ]?test|trace|optimize|run)\b.{0,90}\b(?:code|program|function|python|javascript|typescript|java|rust|sql|algorithm|compiler|stack trace|hash map)\b",
        r"(?i)\b(?:explain|teach|show)\b.{0,70}\b(?:programming syntax|code snippet|this code|compiler error|python code|javascript code)\b",
    ].into_iter().map(|p|Regex::new(p).expect("valid bounded routing pattern")).collect())
}
pub fn detect(prompt: &str, previous: Option<Tier>, mode: RoutingMode) -> Decision {
    let bounded: String = prompt.chars().take(20_000).collect();
    if matches!(mode, RoutingMode::ForceCoding) {
        return Decision::Routed(Tier::Coding, "You selected Force Coding.");
    }
    if patterns()[..3].iter().any(|p| p.is_match(&bounded)) {
        return Decision::Routed(
            Tier::Coding,
            "Programming syntax or an explicit coding request was detected.",
        );
    }
    let lower = bounded.to_lowercase();
    let noncoding = [
        "photosynthesis",
        "cell division",
        "biology",
        "poem",
        "poetry",
        "calculus",
        "acceleration",
        "newton",
        "chemistry",
        "history",
        "study schedule",
    ];
    if noncoding.iter().any(|s| lower.contains(s))
        && ![
            "code",
            "python",
            "javascript",
            "typescript",
            "rust",
            "sql",
            "debug",
            "refactor",
            "compile",
        ]
        .iter()
        .any(|s| lower.contains(s))
    {
        return Decision::Routed(Tier::Strong, "A conceptual learning topic was detected.");
    }
    if patterns()[3..].iter().any(|p| p.is_match(&bounded)) {
        return Decision::Routed(
            Tier::Coding,
            "An explicit programming request was detected.",
        );
    }
    if matches!(mode, RoutingMode::Conceptual) {
        return Decision::Routed(
            Tier::Strong,
            "You identified this as a conceptual question.",
        );
    }
    if previous == Some(Tier::Coding) {
        return Decision::Routed(Tier::Coding, "Continuing this programming thread.");
    }
    if [
        "recursion",
        "hash map",
        "hashmap",
        "collisions",
        "algorithm",
        "binary tree",
        "linked list",
        "complexity",
        "data structure",
        "programming",
    ]
    .iter()
    .any(|s| lower.contains(s))
    {
        return Decision::Ambiguous;
    }
    Decision::Routed(Tier::Strong, "Conceptual tutoring.")
}
#[derive(Debug, Clone, Copy)]
pub enum Purpose {
    ConceptualTutor,
    CodingTutor,
    IntentClassifier,
    /// Bounded structured help: recall checks, concept extraction, chain
    /// suggestions, and search expansion. Always the Cheap tier.
    StudyAssistant,
    /// Turns with learner images. Always the Vision tier.
    VisionTutor,
}
impl Purpose {
    pub fn tier(self) -> Tier {
        match self {
            Self::ConceptualTutor => Tier::Strong,
            Self::CodingTutor => Tier::Coding,
            Self::IntentClassifier | Self::StudyAssistant => Tier::Cheap,
            Self::VisionTutor => Tier::Vision,
        }
    }
}
pub fn enforce(purpose: Purpose, tier: Tier) -> Result<()> {
    if purpose.tier() != tier {
        return Err(AppError::new(
            "routing_policy",
            "This task cannot use the requested model tier.",
        ));
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn isolates_code_and_avoids_common_false_positives() {
        for text in [
            "Debug this Python function",
            "```rust\nfn main() {}\n```",
            "Traceback (most recent call last):",
            "SELECT name FROM students",
            "Implement a hash map",
        ] {
            assert!(
                matches!(
                    detect(text, None, RoutingMode::Auto),
                    Decision::Routed(Tier::Coding, _)
                ),
                "{text}"
            );
        }
        for text in [
            "What is a function in calculus?",
            "Optimize my study schedule",
            "Write a play script",
            "My class starts tomorrow",
        ] {
            assert!(
                matches!(
                    detect(text, None, RoutingMode::Auto),
                    Decision::Routed(Tier::Strong, _)
                ),
                "{text}"
            );
        }
        assert_eq!(
            detect("Explain recursion", None, RoutingMode::Auto),
            Decision::Ambiguous
        );
        assert!(matches!(
            detect(
                "What about the next case?",
                Some(Tier::Coding),
                RoutingMode::Auto
            ),
            Decision::Routed(Tier::Coding, _)
        ));
        assert!(matches!(
            detect(
                "Now explain cell division",
                Some(Tier::Coding),
                RoutingMode::Auto
            ),
            Decision::Routed(Tier::Strong, _)
        ));
        assert!(matches!(
            detect("Debug this Python code", None, RoutingMode::Conceptual),
            Decision::Routed(Tier::Coding, _)
        ));
        for tier in Tier::ALL {
            assert_eq!(
                enforce(Purpose::CodingTutor, tier).is_ok(),
                tier == Tier::Coding
            );
            assert_eq!(
                enforce(Purpose::IntentClassifier, tier).is_ok(),
                tier == Tier::Cheap
            );
            assert_eq!(
                enforce(Purpose::StudyAssistant, tier).is_ok(),
                tier == Tier::Cheap
            );
            assert_eq!(
                enforce(Purpose::VisionTutor, tier).is_ok(),
                tier == Tier::Vision
            );
        }
    }
}
