use crate::{
    library, portability,
    records::{Accent, ClassInput},
    study,
    sync::{engine, runtime},
    vault::VaultService,
    workspace::Context,
};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::atomic::AtomicBool,
};
use uuid::Uuid;

struct Fixture {
    _temp: tempfile::TempDir,
    vault: VaultService,
    context: Context,
    class: Uuid,
    root: PathBuf,
}
impl Fixture {
    fn new() -> Self {
        let temp = tempfile::tempdir().unwrap();
        let parent = temp.path().join("learner");
        fs::create_dir(&parent).unwrap();
        let mut vault =
            VaultService::new(temp.path().join("support"), temp.path().join("cache")).unwrap();
        let selection = vault.choose_root(&parent).unwrap();
        vault
            .finish_onboarding(&selection.handle, crate::storage::tests::input())
            .unwrap();
        let data = vault
            .create_class(
                ClassInput {
                    title: "Logic".into(),
                    course_code: "EET 245".into(),
                    description: String::new(),
                    accent: Accent::Indigo,
                },
                None,
            )
            .unwrap();
        let class = data.active_class_id.unwrap();
        let root = vault.class_path(class).unwrap();
        let context = vault.local_context().unwrap();
        Self {
            _temp: temp,
            vault,
            context,
            class,
            root,
        }
    }
    fn classes(&mut self) -> Vec<(crate::vault::ClassSummary, PathBuf)> {
        self.vault
            .class_members()
            .unwrap()
            .into_iter()
            .map(|c| {
                let root = self.vault.class_path(c.id).unwrap();
                (c, root)
            })
            .collect()
    }
    fn write(&self, relative: &str, text: &str) {
        library::write::coordinated(&self.root, self.context.device, || {
            let path = crate::storage::safe_join(&self.root, relative)?;
            fs::create_dir_all(path.parent().unwrap())?;
            fs::write(path, text)?;
            Ok(())
        })
        .unwrap();
    }
    fn clone_context(&mut self) -> (tempfile::TempDir, Context) {
        let bundle = self._temp.path().join("library.ccbundle");
        let classes = self.classes();
        portability::export(
            &self.context,
            portability::Scope::Library,
            None,
            &classes,
            &bundle,
        )
        .unwrap();
        let inspection = portability::inspect(&self.context, &bundle).unwrap();
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("College Companion");
        let copied = portability::open_library(&self.context, inspection.handle, &root).unwrap();
        let context = Context {
            root: copied,
            device: Uuid::new_v4(),
            support: temp.path().join("support"),
            cache: temp.path().join("cache"),
        };
        fs::create_dir_all(&context.support).unwrap();
        library::write::register(&context.root, &context.support).unwrap();
        (temp, context)
    }
    fn relative(&self, file: &str) -> String {
        self.root
            .join(file)
            .strip_prefix(&self.context.root)
            .unwrap()
            .to_string_lossy()
            .replace('\\', "/")
    }
}
#[test]
fn bundle_round_trip_preserves_identity_plain_files_and_excludes_device_secrets() {
    let mut a = Fixture::new();
    a.write("notes/source.md", "Kirchhoff’s laws and Ω");
    let (_temp, b) = a.clone_context();
    assert_eq!(a.context.library().unwrap().id, b.library().unwrap().id);
    assert_eq!(
        fs::read(a.root.join("notes/source.md")).unwrap(),
        fs::read(b.root.join(a.relative("notes/source.md"))).unwrap()
    );
    assert!(!b.root.join("sync/device.json").exists());
    assert!(!b.root.join("ai-settings.json").exists());
    assert!(!b.root.join("search.sqlite").exists());
    let snapshot = engine::snapshot(&b, "Mac B".into()).unwrap();
    assert!(snapshot.files.keys().all(|p| engine::allowed_path(p)));
}
#[test]
fn bundle_copy_forks_ids_and_merge_is_idempotent() {
    let mut a = Fixture::new();
    a.write("notes/study.md", "truth table");
    let classes = a.classes();
    let bundle = a._temp.path().join("class.ccbundle");
    portability::export(
        &a.context,
        portability::Scope::Class,
        Some(a.class),
        &classes,
        &bundle,
    )
    .unwrap();
    let inspection = portability::inspect(&a.context, &bundle).unwrap();
    portability::import_into(&a.context, inspection.handle, false, None).unwrap();
    let count = a.context.library().unwrap().classes.len();
    portability::import_into(&a.context, inspection.handle, false, None).unwrap();
    assert_eq!(a.context.library().unwrap().classes.len(), count);
    portability::import_into(&a.context, inspection.handle, true, None).unwrap();
    let lib = a.context.library().unwrap();
    assert_eq!(lib.classes.len(), count + 1);
    let copy = lib.classes.iter().find(|c| c.id != a.class).unwrap();
    let record: crate::records::ClassRecord =
        crate::storage::read_json(&bpath(&a.context.root, &copy.path).join("class.json")).unwrap();
    assert_eq!(record.id, copy.id);
    assert_ne!(record.id, a.class);
    assert_eq!(
        fs::read_to_string(a.context.root.join(&copy.path).join("notes/study.md")).unwrap(),
        "truth table"
    );
}
fn bpath(root: &Path, relative: &str) -> PathBuf {
    crate::storage::safe_join(root, relative).unwrap()
}
#[test]
fn applying_school_theme_replaces_a_dark_base_and_persists_all_surfaces() {
    let a = Fixture::new();
    crate::themes::apply(&a.context, "midnight-indigo", "dark").unwrap();
    let before = fs::read(a.root.join("class.json")).unwrap();
    let theme = crate::themes::Theme {
        id: "school".into(),
        name: "School colors".into(),
        preferred_mode: "light".into(),
        colors: crate::themes::ThemeColors {
            primary: "#c20000".into(),
            secondary: "#ffffff".into(),
            canvas: "#ffffff".into(),
            surface: "#fffafa".into(),
            graph_glow: "#c20000".into(),
            sidebar: Some("#cc0c2f".into()),
            action: Some("#fcd116".into()),
        },
        source_url: Some("https://www.example.edu/".into()),
        confidence: Some("high".into()),
    };
    let result = crate::themes::extract::apply(&a.context, theme).unwrap();
    assert_eq!(result.mode, "light");
    assert_eq!(result.active_id, "school");
    let reopened = crate::themes::status(&a.context).unwrap();
    assert_eq!(reopened.mode, "light");
    for key in ["--bg-canvas", "--bg-surface", "--bg-elevated"] {
        assert_eq!(reopened.light[key], result.light[key]);
        assert!(crate::themes::contrast("#000000", &result.light[key]).unwrap() > 17.);
    }
    assert_eq!(reopened.light["--bg-sidebar"], "#cc0c2f");
    assert_eq!(reopened.light["--action-bg"], "#fcd116");
    for (foreground, background) in [
        ("--sidebar-text", "--bg-sidebar"),
        ("--sidebar-muted", "--bg-sidebar"),
        ("--sidebar-selected-text", "--sidebar-selected"),
        ("--action-text", "--action-bg"),
    ] {
        assert!(
            crate::themes::contrast(&reopened.light[foreground], &reopened.light[background])
                .unwrap()
                >= 4.5
        );
    }
    assert_eq!(fs::read(a.root.join("class.json")).unwrap(), before);
    let dark = crate::themes::apply(&a.context, "school", "dark").unwrap();
    assert_eq!(dark.mode, "dark");
    assert!(crate::themes::contrast("#ffffff", &dark.dark["--bg-canvas"]).unwrap() > 15.);
}
#[test]
fn offline_concurrent_edits_preserve_both_and_resolve_to_a_shared_descendant() {
    let mut a = Fixture::new();
    a.write("notes/source.md", "base");
    let (_temp, b) = a.clone_context();
    let relative = a.relative("notes/source.md");
    a.write("notes/source.md", "A edit");
    fs::write(b.root.join(&relative), "B edit").unwrap();
    let b_snapshot = engine::snapshot(&b, "Mac B".into()).unwrap();
    let a_snapshot = engine::snapshot(&a.context, "Mac A".into()).unwrap();
    let applied = engine::apply(&a.context, &b_snapshot, &engine::objects(&b).unwrap()).unwrap();
    assert_eq!(applied.conflicts, 1);
    assert_eq!(
        fs::read_to_string(a.root.join("notes/source.md")).unwrap(),
        "A edit"
    );
    let conflict = engine::conflicts(&a.context).unwrap().remove(0);
    assert_eq!(
        fs::read_to_string(a.context.root.join(conflict.copy_path.unwrap())).unwrap(),
        "B edit"
    );
    assert!(!engine::needed(&a.context, &b_snapshot).unwrap());
    engine::apply(&b, &a_snapshot, &engine::objects(&a.context).unwrap()).unwrap();
    engine::resolve(&a.context, conflict.id, "remote").unwrap();
    let resolved = engine::snapshot(&a.context, "Mac A".into()).unwrap();
    engine::apply(&b, &resolved, &engine::objects(&a.context).unwrap()).unwrap();
    assert_eq!(fs::read_to_string(b.root.join(relative)).unwrap(), "B edit");
    assert!(engine::conflicts(&b).unwrap().is_empty());
    assert!(!engine::needed(&b, &resolved).unwrap());
}
#[test]
fn bridge_catches_up_after_publisher_is_off_and_deduplicates_lan_revisions() {
    let mut a = Fixture::new();
    a.write("notes/source.md", "base");
    let (_temp, b) = a.clone_context();
    a.write("notes/source.md", "updated while B was off");
    let snapshot = engine::snapshot(&a.context, "A".into()).unwrap();
    let bridge = a._temp.path().join("bridge");
    runtime::bridge_publish(&a.context, &bridge, &snapshot).unwrap();
    let batches = runtime::bridge_batches(&b, &bridge).unwrap();
    assert_eq!(batches.len(), 1);
    engine::apply(&b, &batches[0].0, &batches[0].1).unwrap();
    assert!(runtime::bridge_batches(&b, &bridge).unwrap().is_empty());
    assert_eq!(
        fs::read_to_string(b.root.join(a.relative("notes/source.md"))).unwrap(),
        "updated while B was off"
    );
    // The exact same snapshot arriving later over the other transport does nothing.
    assert_eq!(
        engine::apply(&b, &snapshot, &engine::objects(&a.context).unwrap())
            .unwrap()
            .changed,
        0
    );
}
#[test]
fn incomplete_cloud_batch_never_changes_files_or_infers_a_deletion() {
    let mut a = Fixture::new();
    a.write("notes/source.md", "base");
    let (_temp, b) = a.clone_context();
    a.write("notes/source.md", "next");
    let snapshot = engine::snapshot(&a.context, "A".into()).unwrap();
    let empty = tempfile::tempdir().unwrap();
    let bytes = fs::read(b.root.join("sync/manifest.json")).unwrap();
    assert_eq!(
        engine::apply(&b, &snapshot, empty.path()).unwrap_err().code,
        "sync_waiting"
    );
    assert_eq!(fs::read(b.root.join("sync/manifest.json")).unwrap(), bytes);
    assert_eq!(
        fs::read_to_string(b.root.join(a.relative("notes/source.md"))).unwrap(),
        "base"
    );
}
#[test]
fn deletion_and_rename_tombstones_have_local_recovery() {
    let mut a = Fixture::new();
    a.write("notes/old.md", "recover me");
    let (_temp, b) = a.clone_context();
    fs::rename(a.root.join("notes/old.md"), a.root.join("notes/new.md")).unwrap();
    let snapshot = engine::snapshot(&a.context, "A".into()).unwrap();
    assert!(snapshot.files[&a.relative("notes/old.md")].tombstone);
    engine::apply(&b, &snapshot, &engine::objects(&a.context).unwrap()).unwrap();
    assert!(!b.root.join(a.relative("notes/old.md")).exists());
    let deleted = engine::deleted(&b).unwrap();
    assert_eq!(deleted.len(), 1);
    engine::restore(&b, deleted[0].id).unwrap();
    assert_eq!(
        fs::read_to_string(b.root.join(a.relative("notes/old.md"))).unwrap(),
        "recover me"
    );
}
#[test]
fn interrupted_sync_receipt_recovers_before_normal_writes() {
    let mut a = Fixture::new();
    a.write("notes/source.md", "base");
    let (_temp, b) = a.clone_context();
    a.write("notes/source.md", "recovered");
    let snapshot = engine::snapshot(&a.context, "A".into()).unwrap();
    let cache = engine::objects(&b).unwrap();
    for state in snapshot.files.values().filter(|s| !s.tombstone) {
        fs::copy(
            engine::object_path(&engine::objects(&a.context).unwrap(), &state.sha256).unwrap(),
            cache.join(&state.sha256),
        )
        .unwrap();
    }
    let receipt = b
        .support
        .join("libraries")
        .join(b.library().unwrap().id.to_string())
        .join("pending-sync.json");
    fs::create_dir_all(receipt.parent().unwrap()).unwrap();
    crate::storage::atomic_json(&receipt, &snapshot, false).unwrap();
    assert_eq!(
        library::write::reconcile(&b.root, &b.library().unwrap(), b.device)
            .unwrap_err()
            .code,
        "sync_recovery"
    );
    engine::recover_pending(&b).unwrap();
    assert!(!receipt.exists());
    assert_eq!(
        fs::read_to_string(b.root.join(a.relative("notes/source.md"))).unwrap(),
        "recovered"
    );
}
#[test]
fn invalid_topology_is_rejected_without_a_stuck_transaction() {
    let mut a = Fixture::new();
    let (_temp, b) = a.clone_context();
    let mut lib = a.context.library().unwrap();
    lib.classes[0].path = "self-study/missing".into();
    lib.classes[0].semester_id = None;
    lib.next(a.context.device);
    crate::storage::atomic_json(&a.context.root.join("library.json"), &lib, true).unwrap();
    let mut snapshot = engine::snapshot(&b, "B".into()).unwrap();
    let mut state = snapshot.files["library.json"].clone();
    let bytes = fs::read(a.context.root.join("library.json")).unwrap();
    use sha2::{Digest, Sha256};
    state.sha256 = format!("{:x}", Sha256::digest(&bytes));
    state.size = bytes.len() as u64;
    state.logical_time += 100;
    state.clock.insert(a.context.device, state.logical_time);
    state.revision_id = Uuid::new_v4();
    let object = engine::objects(&b).unwrap().join(&state.sha256);
    fs::write(object, bytes).unwrap();
    snapshot.files.insert("library.json".into(), state);
    assert!(engine::apply(&b, &snapshot, &engine::objects(&b).unwrap()).is_err());
    assert!(!b
        .support
        .join("libraries")
        .join(b.library().unwrap().id.to_string())
        .join("pending-sync.json")
        .exists());
    assert!(b.library().unwrap().classes[0]
        .path
        .starts_with("semesters/"));
}
#[test]
fn portable_paths_reject_traversal_windows_reserved_names_and_case_collision() {
    for flags in [0x1000, 0x40000, 0x400000] {
        assert!(library::write::cloud_placeholder_attributes(flags));
    }
    assert!(!library::write::cloud_placeholder_attributes(0x20));
    for path in [
        "../secret",
        "self-study/CON.txt",
        "self-study/a.",
        "self-study/LPT9.txt",
        "self-study/A?.md",
        "/absolute",
    ] {
        assert!(engine::portable_key(path).is_err(), "{path}");
    }
    assert_eq!(
        engine::portable_key("self-study/Café.md").unwrap(),
        engine::portable_key("SELF-STUDY/Cafe\u{301}.MD").unwrap()
    );
    assert!(!crate::sync::lan::local_address("8.8.8.8".parse().unwrap()));
    assert!(crate::sync::lan::local_address(
        "192.168.1.2".parse().unwrap()
    ));
}
#[test]
fn chapter_material_memory_and_graph_keep_local_source_provenance() {
    let mut a = Fixture::new();
    let status = study::save_chapter(
        &a.context,
        &a.root,
        study::records::ChapterInput {
            id: None,
            expected_revision: None,
            title: "Boolean algebra".into(),
            order: 0,
            goal: "Simplify logic expressions".into(),
        },
    )
    .unwrap();
    let chapter = status.chapters[0].id;
    let note = a._temp.path().join("syllabus.txt");
    fs::write(&note,"Chapter 1: Boolean algebra\nChapter 2: Karnaugh maps\nA NAND gate implements negated conjunction.").unwrap();
    let jobs = study::jobs::import(
        &a.context,
        &a.root,
        a.class,
        Some(chapter),
        vec![note],
        "en-US".into(),
        false,
    )
    .unwrap();
    let source = jobs[0].source_id();
    let (chunks, _) =
        study::jobs::extract_material(&a.root, source, "en-US", false, &AtomicBool::new(false))
            .unwrap();
    assert_eq!(chunks.source_id, source);
    {
        fs::create_dir_all(a.root.join("materials/chunks")).unwrap();
        crate::storage::atomic_json(
            &a.root.join(format!("materials/chunks/{source}.json")),
            &chunks,
            true,
        )
    }
    .unwrap();
    let mut material = study::material(&a.root, source).unwrap();
    let expected = material.next(a.context.device);
    material.status = "ready".into();
    material.chunk_count = chunks.chunks.len();
    crate::storage::write_revision(
        &a.root,
        &format!("materials/records/{source}.json"),
        &material,
        Some(expected),
    )
    .unwrap();
    assert_eq!(study::syllabus_proposals(&a.root, source).unwrap().len(), 2);
    let classes = a.classes();
    let hits = study::memory::search(&a.context, &classes, "NAND", Some(chapter), &[]).unwrap();
    assert!(!hits.is_empty());
    assert_eq!(hits[0].source_hash, material.sha256);
    assert_eq!(hits[0].source_id, Some(source));
    assert!(study::memory::search(
        &a.context,
        &classes,
        "not-present",
        Some(Uuid::new_v4()),
        &[]
    )
    .unwrap()
    .is_empty());
    study::memory::save_idea(
        &a.context,
        &a.root,
        study::records::IdeaInput {
            id: None,
            expected_revision: None,
            title: "NAND".into(),
            body: "Negated conjunction".into(),
            citations: vec![hits[0].clone()],
        },
    )
    .unwrap();
    assert_eq!(
        study::status(&a.root).unwrap().propositions[0].citations[0].source_hash,
        material.sha256
    );
}
#[cfg(any(target_os = "macos", target_os = "windows"))]
#[test]
fn native_pdf_extraction_retains_page_and_local_preview_works() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("source.pdf");
    let content = "BT /F1 18 Tf 50 700 Td (Boolean algebra and NAND gates) Tj ET";
    let objects=["<< /Type /Catalog /Pages 2 0 R >>".to_string(),"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources << /Font << /F1 4 0 R >> >> /Contents 5 0 R >>".into(),"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".into(),format!("<< /Length {} >>\nstream\n{}\nendstream",content.len(),content)];
    let mut pdf = "%PDF-1.4\n".to_string();
    let mut offsets = vec![0];
    for (i, object) in objects.iter().enumerate() {
        offsets.push(pdf.len());
        pdf += &format!("{} 0 obj\n{}\nendobj\n", i + 1, object);
    }
    let xref = pdf.len();
    pdf += "xref\n0 6\n0000000000 65535 f \n";
    for offset in offsets.iter().skip(1) {
        pdf += &format!("{offset:010} 00000 n \n");
    }
    pdf += &format!("trailer\n<< /Size 6 /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n");
    fs::write(&path, pdf).unwrap();
    let extracted =
        study::media::extract(&path, "pdf", "en-US", 0, false, &AtomicBool::new(false)).unwrap();
    assert!(extracted.chunks[0].text.contains("NAND"));
    assert_eq!(extracted.chunks[0].page, Some(1));
    let preview =
        study::media::extract(&path, "preview", "en-US", 0, false, &AtomicBool::new(false))
            .unwrap();
    assert!(preview.preview_png.unwrap().len() > 100);
    assert_eq!(
        study::media::extract(
            temp.path(),
            "cloud",
            "en-US",
            0,
            false,
            &AtomicBool::new(false)
        )
        .unwrap()
        .cloud,
        Some(false)
    );
}

#[test]
fn slide_citations_follow_presentation_order_instead_of_zip_filenames() {
    use std::io::Write;
    let a = Fixture::new();
    let deck = a._temp.path().join("ordered.pptx");
    let mut zip = zip::ZipWriter::new(fs::File::create(&deck).unwrap());
    let options = zip::write::SimpleFileOptions::default();
    for (name, text) in [
        (
            "ppt/presentation.xml",
            r#"<p:presentation xmlns:p="p" xmlns:r="r"><p:sldIdLst><p:sldId id="257" r:id="r2"/><p:sldId id="256" r:id="r1"/></p:sldIdLst></p:presentation>"#,
        ),
        (
            "ppt/_rels/presentation.xml.rels",
            r#"<Relationships><Relationship Id="r1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/slide" Target="slides/slide1.xml"/><Relationship Id="r2" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/slide" Target="slides/slide2.xml"/></Relationships>"#,
        ),
        (
            "ppt/slides/slide1.xml",
            "<p:sld><a:t>Second visible slide</a:t></p:sld>",
        ),
        (
            "ppt/slides/slide2.xml",
            "<p:sld><a:t>First visible slide &amp; provenance</a:t></p:sld>",
        ),
    ] {
        zip.start_file(name, options).unwrap();
        zip.write_all(text.as_bytes()).unwrap();
    }
    zip.finish().unwrap();
    let job = study::jobs::import(
        &a.context,
        &a.root,
        a.class,
        None,
        vec![deck],
        "en-US".into(),
        false,
    )
    .unwrap();
    let (chunks, _) = study::jobs::extract_material(
        &a.root,
        job[0].source_id(),
        "en-US",
        false,
        &AtomicBool::new(false),
    )
    .unwrap();
    assert!(chunks.chunks[0]
        .text
        .contains("First visible slide & provenance"));
    assert_eq!(chunks.chunks[0].page, Some(1));
    assert!(chunks.chunks[1].text.contains("Second visible slide"));
    assert_eq!(chunks.chunks[1].page, Some(2));
}
#[test]
fn unsafe_or_tampered_bundles_fail_inspection_without_touching_working_files() {
    use std::io::{Read, Write};
    let mut a = Fixture::new();
    a.write("notes/source.md", "original");
    let classes = a.classes();
    let bundle = a._temp.path().join("valid.ccbundle");
    portability::export(
        &a.context,
        portability::Scope::Library,
        None,
        &classes,
        &bundle,
    )
    .unwrap();
    for malicious in [true, false] {
        let mut input = zip::ZipArchive::new(fs::File::open(&bundle).unwrap()).unwrap();
        let destination = a._temp.path().join(if malicious {
            "unsafe.ccbundle"
        } else {
            "tampered.ccbundle"
        });
        let mut zip = zip::ZipWriter::new(fs::File::create(&destination).unwrap());
        for i in 0..input.len() {
            let mut file = input.by_index(i).unwrap();
            let mut name = file.name().unwrap().into_owned();
            let mut bytes = vec![];
            file.read_to_end(&mut bytes).unwrap();
            if name.ends_with("/notes/source.md") {
                if malicious {
                    name = "../escape.md".into();
                } else {
                    bytes[0] = b'X';
                }
            }
            zip.start_file(name, zip::write::SimpleFileOptions::default())
                .unwrap();
            zip.write_all(&bytes).unwrap();
        }
        zip.finish().unwrap();
        assert!(portability::inspect(&a.context, &destination).is_err());
        assert_eq!(
            fs::read_to_string(a.root.join("notes/source.md")).unwrap(),
            "original"
        );
        assert!(!a._temp.path().join("escape.md").exists());
    }
}
#[test]
fn memory_questions_without_evidence_stop_before_ai_and_long_regular_prompts_remain_usable() {
    let mut a = Fixture::new();
    let mut input = crate::ai::SendInput {
        class_id: a.class,
        session_id: None,
        expected_revision: None,
        request_id: Uuid::new_v4(),
        prompt: "unfindableevidenceword".into(),
        think_out_loud: None,
        mode: crate::ai::RoutingMode::Auto,
        retry_message_id: None,
        chapter_id: None,
        phase: None,
        memory_scope: Some(crate::index::SearchScope::Semester),
        confidence: None,
        attachment_ids: vec![],
        proposition_id: None,
    };
    assert_eq!(
        crate::feature_commands::ground_local(&mut a.vault, &input, true, &[])
            .unwrap_err()
            .code,
        "no_sources"
    );
    input.prompt = "A longer learner prompt. ".repeat(200);
    assert!(crate::feature_commands::ground_local(&mut a.vault, &input, false, &[]).is_ok());
}

#[test]
fn full_library_seed_retains_deletion_clocks_against_old_bridge_batches() {
    let mut a = Fixture::new();
    a.write("notes/removed.md", "old content");
    let old = engine::snapshot(&a.context, "A".into()).unwrap();
    fs::remove_file(a.root.join("notes/removed.md")).unwrap();
    a.vault.bootstrap().unwrap();
    let (_temp, b) = a.clone_context();
    assert!(engine::manifest(&b).unwrap().files[&a.relative("notes/removed.md")].tombstone);
    assert!(!engine::needed(&b, &old).unwrap());
    engine::apply(&b, &old, &engine::objects(&a.context).unwrap()).unwrap();
    assert!(!b.root.join(a.relative("notes/removed.md")).exists());
}
#[test]
fn a_local_edit_during_conflict_review_can_still_be_compared_and_resolved() {
    let mut a = Fixture::new();
    a.write("notes/source.md", "base");
    let (_temp, b) = a.clone_context();
    let relative = a.relative("notes/source.md");
    a.write("notes/source.md", "first A edit");
    fs::write(b.root.join(&relative), "B edit").unwrap();
    let remote = engine::snapshot(&b, "B".into()).unwrap();
    engine::apply(&a.context, &remote, &engine::objects(&b).unwrap()).unwrap();
    a.write("notes/source.md", "a later A edit");
    let conflict = engine::conflicts(&a.context).unwrap().remove(0);
    assert_eq!(
        conflict.local.sha256,
        library::write::hash(&a.root.join("notes/source.md"))
            .unwrap()
            .0
    );
    engine::resolve(&a.context, conflict.id, "local").unwrap();
    assert!(engine::conflicts(&a.context).unwrap().is_empty());
    assert_eq!(
        fs::read_to_string(a.root.join("notes/source.md")).unwrap(),
        "a later A edit"
    );
}

#[test]
fn review_cards_and_resume_place_reach_the_other_computer_through_the_bridge() {
    let mut a = Fixture::new();
    let status = study::memory::save_idea(
        &a.context,
        &a.root,
        study::records::IdeaInput {
            id: None,
            expected_revision: None,
            title: "De Morgan".into(),
            body: "not (a and b) = (not a) or (not b)".into(),
            citations: vec![],
        },
    )
    .unwrap();
    let idea = status.propositions[0].id;
    let (_temp, b) = a.clone_context();
    let mut card: study::review::ReviewCard = serde_json::from_value(serde_json::json!({
        "schemaVersion":1,"propositionId":idea,"chapterId":null,"stability":0.4,"difficulty":7.0,
        "due":"2026-12-14T09:00:00Z","lastReview":"2026-12-13T09:00:00Z","reps":1,"lapses":1,
        "lastRating":"again","lastConfidence":"high","hypercorrectionFlag":true,
        "confidentReviews":1,"confidentCorrect":0,"updatedAt":"2026-12-13T09:00:00Z",
        "writerDeviceId":Uuid::nil()
    }))
    .unwrap();
    let saved = study::review::save(&a.context, &a.root, card.clone()).unwrap();
    assert_eq!(saved.len(), 1);
    assert_eq!(saved[0].writer_device_id, a.context.device);
    // A card for an idea that is not in the class is refused.
    card.proposition_id = Uuid::new_v4();
    assert!(study::review::save(&a.context, &a.root, card).is_err());
    crate::sync::resume::save(
        &a.context,
        "School MacBook",
        crate::sync::resume::ResumeInput {
            semester_id: None,
            class_id: a.class,
            session_id: None,
            chapter_id: None,
            phase: study::records::Phase::Practice,
            workspace_tab: crate::sync::resume::WorkspaceTab::Review,
        },
    )
    .unwrap();
    let snapshot = engine::snapshot(&a.context, "School MacBook".into()).unwrap();
    assert!(snapshot.files.keys().any(|p| p.starts_with("resume/")));
    assert!(snapshot
        .files
        .keys()
        .any(|p| p.contains("/memory/reviews/")));
    let bridge = a._temp.path().join("bridge");
    runtime::bridge_publish(&a.context, &bridge, &snapshot).unwrap();
    for (incoming, objects) in runtime::bridge_batches(&b, &bridge).unwrap() {
        engine::apply(&b, &incoming, &objects).unwrap();
    }
    let class_root = b.root.join(a.relative(""));
    let cards = study::review::read_all(&class_root).unwrap();
    assert!(cards[0].hypercorrection_flag);
    let offered = crate::sync::resume::latest_elsewhere(&b, &[a.class])
        .unwrap()
        .unwrap();
    assert_eq!(offered.device_name, "School MacBook");
    assert_eq!(
        offered.place.workspace_tab,
        crate::sync::resume::WorkspaceTab::Review
    );
}
