//! Spaced-repetition and calibration state, one card per proposition, stored in the
//! class vault at `memory/reviews/<proposition-id>.json` so it syncs with the class.
//! The FSRS arithmetic runs in the frontend (`src/lib/fsrs.ts`); this module only
//! validates and persists the result, so a bad value can never enter the vault.
use crate::{
    error::{AppError, Result},
    library,
    storage::{atomic_json, read_json_limited, safe_join},
    workspace::Context,
};
use chrono::{DateTime, Utc};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::{fs, path::Path};
use uuid::Uuid;

pub const FOLDER: &str = "memory/reviews";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum Rating {
    Again,
    Hard,
    Good,
    Easy,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum Confidence {
    Low,
    Medium,
    High,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ReviewCard {
    #[schemars(range(min = 1, max = 1))]
    pub schema_version: u32,
    pub proposition_id: Uuid,
    pub chapter_id: Option<Uuid>,
    /// FSRS memory stability in days.
    pub stability: f64,
    /// FSRS difficulty, 1 (easy) to 10 (hard).
    pub difficulty: f64,
    pub due: DateTime<Utc>,
    pub last_review: Option<DateTime<Utc>>,
    pub reps: u32,
    pub lapses: u32,
    pub last_rating: Option<Rating>,
    pub last_confidence: Option<Confidence>,
    /// High confidence with a wrong answer: corrected first (hypercorrection effect).
    pub hypercorrection_flag: bool,
    /// Reviews given with high confidence, and how many of those were recalled.
    pub confident_reviews: u32,
    pub confident_correct: u32,
    pub updated_at: DateTime<Utc>,
    pub writer_device_id: Uuid,
}
impl ReviewCard {
    pub fn validate(&self) -> Result<()> {
        let invalid = |m: &str| Err(AppError::new("invalid_review", m));
        if self.schema_version != 1 {
            return invalid("This review card uses a newer format.");
        }
        if !self.stability.is_finite() || !(0.001..=36_500.0).contains(&self.stability) {
            return invalid("Review stability is outside its range.");
        }
        if !self.difficulty.is_finite() || !(1.0..=10.0).contains(&self.difficulty) {
            return invalid("Review difficulty is outside its range.");
        }
        if self.lapses > self.reps
            || self.confident_correct > self.confident_reviews
            || self.confident_reviews > self.reps
        {
            return invalid("Review counters are inconsistent.");
        }
        Ok(())
    }
}

pub fn read_all(root: &Path) -> Result<Vec<ReviewCard>> {
    let folder = safe_join(root, FOLDER)?;
    if !folder.is_dir() {
        return Ok(vec![]);
    }
    let mut cards = vec![];
    for entry in fs::read_dir(folder)? {
        let entry = entry?;
        let path = entry.path();
        if !entry.file_type()?.is_file() || path.extension().is_none_or(|e| e != "json") {
            continue;
        }
        // A damaged card is skipped (it will be rebuilt on the next review), never fatal.
        let Ok(card) = read_json_limited::<ReviewCard>(&path, &[1], 64 * 1024) else {
            continue;
        };
        let matches = path
            .file_stem()
            .and_then(|s| s.to_str())
            .and_then(|s| Uuid::parse_str(s).ok())
            == Some(card.proposition_id);
        if matches && card.validate().is_ok() {
            cards.push(card);
        }
        if cards.len() > 5000 {
            break;
        }
    }
    Ok(cards)
}

pub fn save(context: &Context, root: &Path, mut card: ReviewCard) -> Result<Vec<ReviewCard>> {
    library::ensure_writable_class(root)?;
    let proposition = safe_join(
        root,
        &format!("memory/propositions/{}.json", card.proposition_id),
    )?;
    if !proposition.is_file() {
        return Err(AppError::new(
            "unknown_proposition",
            "This idea is no longer in the class.",
        ));
    }
    card.writer_device_id = context.device;
    card.updated_at = Utc::now();
    card.validate()?;
    let target = safe_join(root, &format!("{FOLDER}/{}.json", card.proposition_id))?;
    library::write::coordinated(root, context.device, || {
        fs::create_dir_all(safe_join(root, FOLDER)?)?;
        atomic_json(&target, &card, true)
    })?;
    read_all(root)
}

#[cfg(test)]
mod tests {
    use super::*;
    pub(crate) fn card(id: Uuid) -> ReviewCard {
        ReviewCard {
            schema_version: 1,
            proposition_id: id,
            chapter_id: None,
            stability: 3.17,
            difficulty: 5.3,
            due: Utc::now(),
            last_review: Some(Utc::now()),
            reps: 1,
            lapses: 0,
            last_rating: Some(Rating::Good),
            last_confidence: Some(Confidence::High),
            hypercorrection_flag: false,
            confident_reviews: 1,
            confident_correct: 1,
            updated_at: Utc::now(),
            writer_device_id: Uuid::new_v4(),
        }
    }
    #[test]
    fn rejects_out_of_range_and_inconsistent_cards() {
        let id = Uuid::new_v4();
        assert!(card(id).validate().is_ok());
        for broken in [
            ReviewCard {
                stability: f64::NAN,
                ..card(id)
            },
            ReviewCard {
                stability: 0.0,
                ..card(id)
            },
            ReviewCard {
                difficulty: 11.0,
                ..card(id)
            },
            ReviewCard {
                lapses: 2,
                ..card(id)
            },
            ReviewCard {
                confident_correct: 2,
                ..card(id)
            },
            ReviewCard {
                schema_version: 2,
                ..card(id)
            },
        ] {
            assert!(broken.validate().is_err());
        }
        let text = serde_json::to_string(&card(id)).unwrap();
        assert!(text.contains("\"hypercorrectionFlag\":false"));
        assert!(text.contains("\"lastRating\":\"good\""));
    }
}
