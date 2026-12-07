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
        ("library", schemars::schema_for!(Library)),
        ("semester", schemars::schema_for!(Semester)),
        ("app-settings", schemars::schema_for!(AppSettings)),
        ("sync-manifest", schemars::schema_for!(Manifest)),
    ] {
        fs::write(
            directory.join(format!("{name}.schema.json")),
            format!("{}\n", serde_json::to_string_pretty(&schema).unwrap()),
        )
        .unwrap();
    }
}
