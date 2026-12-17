use college_companion_lib::ai::types::{AiConfig, Catalog, ModelSettings, Session};
use college_companion_lib::library::{
    records::{AppSettings, Library, Semester},
    write::Manifest,
};
use college_companion_lib::records::{ClassRecord, Profile};
use std::{fs, path::Path};

fn main() {
    let directory = Path::new(env!("CARGO_MANIFEST_DIR")).join("../schemas");
    fs::create_dir_all(&directory).unwrap();
    for (name, schema) in [
        ("profile", schemars::schema_for!(Profile)),
        ("class", schemars::schema_for!(ClassRecord)),
        ("model-catalog", schemars::schema_for!(Catalog)),
        ("model-settings", schemars::schema_for!(ModelSettings)),
        ("ai-settings", schemars::schema_for!(AiConfig)),
        ("session", schemars::schema_for!(Session)),
        (
            "session-notes",
            schemars::schema_for!(college_companion_lib::plugins::SessionNotes),
        ),
        ("library", schemars::schema_for!(Library)),
        ("semester", schemars::schema_for!(Semester)),
        ("app-settings", schemars::schema_for!(AppSettings)),
        ("sync-manifest", schemars::schema_for!(Manifest)),
        (
            "sync-snapshot",
            schemars::schema_for!(college_companion_lib::sync::engine::Snapshot),
        ),
        (
            "portable-bundle",
            schemars::schema_for!(college_companion_lib::portability::BundleManifest),
        ),
        (
            "theme",
            schemars::schema_for!(college_companion_lib::themes::Theme),
        ),
        (
            "review-card",
            schemars::schema_for!(college_companion_lib::study::review::ReviewCard),
        ),
        (
            "resume-state",
            schemars::schema_for!(college_companion_lib::sync::resume::ResumeState),
        ),
        (
            "chapter",
            schemars::schema_for!(college_companion_lib::study::records::Chapter),
        ),
        (
            "material",
            schemars::schema_for!(college_companion_lib::study::records::Material),
        ),
        (
            "source-chunks",
            schemars::schema_for!(college_companion_lib::study::records::Chunks),
        ),
        (
            "source-ref",
            schemars::schema_for!(college_companion_lib::study::records::Citation),
        ),
        (
            "proposition",
            schemars::schema_for!(college_companion_lib::study::records::Proposition),
        ),
        (
            "reasoning-chain",
            schemars::schema_for!(college_companion_lib::study::records::ReasoningChain),
        ),
        (
            "ingestion-job",
            schemars::schema_for!(college_companion_lib::study::jobs::JobInfo),
        ),
    ] {
        fs::write(
            directory.join(format!("{name}.schema.json")),
            format!("{}\n", serde_json::to_string_pretty(&schema).unwrap()),
        )
        .unwrap();
    }
}
