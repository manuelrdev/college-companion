//! "Start where I stopped": each computer records where the learner last was in
//! `resume/<device-id>.json` inside the portable library. One file per device means
//! two computers never edit the same file, so this record cannot create sync conflicts.
use crate::{
    error::{AppError, Result},
    storage::{atomic_json, read_json_limited, safe_join},
    study::records::Phase,
    workspace::Context,
};
use chrono::{DateTime, Utc};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::fs;
use uuid::Uuid;

pub const FOLDER: &str = "resume";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum WorkspaceTab {
    Sessions,
    Chapters,
    Ideas,
    Review,
}

/// What the frontend reports. The device identity and time are added natively.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ResumeInput {
    pub semester_id: Option<Uuid>,
    pub class_id: Uuid,
    pub session_id: Option<Uuid>,
    pub chapter_id: Option<Uuid>,
    pub phase: Phase,
    pub workspace_tab: WorkspaceTab,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ResumeState {
    #[schemars(range(min = 1, max = 1))]
    pub schema_version: u32,
    pub device_id: Uuid,
    #[schemars(length(min = 1, max = 100))]
    pub device_name: String,
    pub updated_at: DateTime<Utc>,
    #[serde(flatten)]
    pub place: ResumeInput,
}
impl ResumeState {
    pub fn validate(&self) -> Result<()> {
        if self.schema_version != 1 {
            return Err(AppError::new(
                "unsupported_version",
                "A resume record uses a newer format.",
            ));
        }
        crate::records::validate_text(&self.device_name, "Device name", 100)
    }
}

/// True for library-relative paths this module owns: `resume/<uuid>.json`.
pub fn is_resume_path(relative: &str) -> bool {
    relative
        .strip_prefix("resume/")
        .and_then(|name| name.strip_suffix(".json"))
        .is_some_and(|id| Uuid::parse_str(id).is_ok() && !id.contains('/'))
}

fn path_for(device: Uuid) -> String {
    format!("{FOLDER}/{device}.json")
}

/// Records this computer's place. Unchanged places are not rewritten, so moving the
/// cursor around the same session does not churn sync.
pub fn save(context: &Context, device_name: &str, place: ResumeInput) -> Result<ResumeState> {
    let root = &context.root;
    let relative = path_for(context.device);
    let target = safe_join(root, &relative)?;
    if target.try_exists()? {
        if let Ok(existing) = read_json_limited::<ResumeState>(&target, &[1], 64 * 1024) {
            if existing.place == place && existing.device_name == device_name {
                return Ok(existing);
            }
        }
    }
    let state = ResumeState {
        schema_version: 1,
        device_id: context.device,
        device_name: device_name.chars().take(100).collect(),
        updated_at: Utc::now(),
        place,
    };
    state.validate()?;
    crate::library::write::coordinated(root, context.device, || {
        fs::create_dir_all(safe_join(root, FOLDER)?)?;
        atomic_json(&target, &state, true)
    })?;
    Ok(state)
}

fn all(context: &Context) -> Result<Vec<ResumeState>> {
    let folder = safe_join(&context.root, FOLDER)?;
    if !folder.is_dir() {
        return Ok(vec![]);
    }
    let mut states = vec![];
    for entry in fs::read_dir(folder)? {
        let entry = entry?;
        let Some(name) = entry.file_name().to_str().map(str::to_owned) else {
            continue;
        };
        if !is_resume_path(&format!("{FOLDER}/{name}")) || !entry.file_type()?.is_file() {
            continue;
        }
        // A damaged or newer record is ignored, never fatal.
        if let Ok(state) = read_json_limited::<ResumeState>(&entry.path(), &[1], 64 * 1024) {
            if state.validate().is_ok() && format!("{}.json", state.device_id) == name {
                states.push(state);
            }
        }
    }
    Ok(states)
}

/// The newest place recorded by another computer, if it is newer than this one's
/// own place and its class still belongs to the library.
pub fn latest_elsewhere(context: &Context, known_classes: &[Uuid]) -> Result<Option<ResumeState>> {
    let states = all(context)?;
    let own = states
        .iter()
        .find(|s| s.device_id == context.device)
        .map(|s| s.updated_at);
    Ok(states
        .into_iter()
        .filter(|s| s.device_id != context.device)
        .filter(|s| known_classes.contains(&s.place.class_id))
        .filter(|s| own.is_none_or(|own| s.updated_at > own))
        .max_by_key(|s| s.updated_at))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn context(root: &std::path::Path, device: Uuid) -> Context {
        Context {
            root: root.to_owned(),
            device,
            support: root.join("support"),
            cache: root.join("cache"),
        }
    }
    fn place(class: Uuid, phase: Phase) -> ResumeInput {
        ResumeInput {
            semester_id: None,
            class_id: class,
            session_id: Some(Uuid::new_v4()),
            chapter_id: None,
            phase,
            workspace_tab: WorkspaceTab::Sessions,
        }
    }

    #[test]
    fn each_device_writes_its_own_file_and_sees_the_others_newer_place() {
        let dir = tempfile::tempdir().unwrap();
        let (mac, pc, class) = (Uuid::new_v4(), Uuid::new_v4(), Uuid::new_v4());
        let at_school = save(
            &context(dir.path(), mac),
            "School MacBook",
            place(class, Phase::Teach),
        )
        .unwrap();
        assert!(dir.path().join(format!("resume/{mac}.json")).is_file());
        assert!(is_resume_path(&format!("resume/{mac}.json")));
        // At home the PC sees where the Mac stopped.
        let seen = latest_elsewhere(&context(dir.path(), pc), &[class])
            .unwrap()
            .unwrap();
        assert_eq!(seen, at_school);
        // The Mac does not offer its own place back to itself.
        assert!(latest_elsewhere(&context(dir.path(), mac), &[class])
            .unwrap()
            .is_none());
        // Once the PC moves on, the older Mac place is no longer offered.
        std::thread::sleep(std::time::Duration::from_millis(5));
        save(
            &context(dir.path(), pc),
            "Home PC",
            place(class, Phase::Practice),
        )
        .unwrap();
        assert!(latest_elsewhere(&context(dir.path(), pc), &[class])
            .unwrap()
            .is_none());
        // A deleted class is never offered.
        assert!(latest_elsewhere(&context(dir.path(), mac), &[])
            .unwrap()
            .is_none());
    }

    #[test]
    fn unchanged_places_are_not_rewritten_and_bad_records_are_ignored() {
        let dir = tempfile::tempdir().unwrap();
        let device = Uuid::new_v4();
        let class = Uuid::new_v4();
        let value = place(class, Phase::Plan);
        let first = save(&context(dir.path(), device), "Mac", value.clone()).unwrap();
        let second = save(&context(dir.path(), device), "Mac", value).unwrap();
        assert_eq!(first.updated_at, second.updated_at);
        fs::write(
            dir.path().join(format!("resume/{}.json", Uuid::new_v4())),
            "{bad",
        )
        .unwrap();
        fs::write(dir.path().join("resume/notes.txt"), "ignored").unwrap();
        assert!(
            latest_elsewhere(&context(dir.path(), Uuid::new_v4()), &[class])
                .unwrap()
                .is_some()
        );
        assert!(!is_resume_path("resume/../profile.json"));
        assert!(!is_resume_path("resume/sub/x.json"));
    }
}
