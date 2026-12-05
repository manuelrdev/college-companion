use college_companion_lib::records::{ClassRecord, Profile};
use std::{fs, path::Path};

fn main() {
    let directory = Path::new(env!("CARGO_MANIFEST_DIR")).join("../schemas");
    fs::create_dir_all(&directory).unwrap();
    for (name, schema) in [
        ("profile", schemars::schema_for!(Profile)),
        ("class", schemars::schema_for!(ClassRecord)),
    ] {
        fs::write(
            directory.join(format!("{name}.schema.json")),
            format!("{}\n", serde_json::to_string_pretty(&schema).unwrap()),
        )
        .unwrap();
    }
}
