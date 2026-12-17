use super::*;
use serde_json::{json, Value};
use std::{
    io::{Read, Write},
    net::TcpListener,
    sync::atomic::{AtomicBool, Ordering},
    thread,
};

#[tokio::test]
async fn grounded_programming_material_uses_only_coding_and_saves_citations_and_phase() {
    let fixture = Fixture::new();
    let support = tempfile::tempdir().unwrap();
    let root = tempfile::tempdir().unwrap();
    let service = configured(support.path(), &fixture, Provider::Gemini).await;
    let context = context(root.path());
    let mut request = input(context.2.id, "Explain the attached exercise");
    request.phase = Some(crate::study::records::Phase::Practice);
    let citation=crate::study::records::Citation{id:Uuid::new_v4(),class_id:context.2.id,source_id:None,relative_path:"notes/exercise.md".into(),title:"Exercise".into(),source_hash:"a".repeat(64),page:Some(3),start_seconds:None,end_seconds:None,excerpt:"```python\ndef factorial(n):\n    return n * factorial(n - 1)\n```\nDebug this recursion.".into(),label:"S1".into()};
    let answer = send_grounded(
        service,
        context,
        request,
        channel(Arc::new(Mutex::new(vec![]))),
        vec![citation.clone()],
    )
    .await
    .unwrap();
    assert_eq!(answer.schema_version, 2);
    assert_eq!(answer.phase, crate::study::records::Phase::Practice);
    assert_eq!(
        answer.citation_map[&answer.messages.last().unwrap().id][0].source_hash,
        citation.source_hash
    );
    assert_eq!(
        answer
            .messages
            .last()
            .unwrap()
            .attribution
            .as_ref()
            .unwrap()
            .tier,
        Tier::Coding
    );
    let generations = fixture.generations();
    assert_eq!(generations.len(), 1);
    assert!(serde_json::to_string(&generations[0])
        .unwrap()
        .contains("LOCAL SOURCES"));
}

#[tokio::test]
async fn archived_class_refuses_a_stale_chat_context_before_generation() {
    use crate::{library::records::SemesterStatus, vault::VaultService};
    let env = tempfile::tempdir().unwrap();
    let parent = env.path().join("learner");
    fs::create_dir(&parent).unwrap();
    let mut vault =
        VaultService::new(env.path().join("vault-support"), env.path().join("cache")).unwrap();
    let selection = vault.choose_root(&parent).unwrap();
    vault
        .finish_onboarding(&selection.handle, crate::storage::tests::input())
        .unwrap();
    let data = vault
        .create_class(
            crate::records::ClassInput {
                title: "Archived logic".into(),
                course_code: String::new(),
                description: String::new(),
                accent: crate::records::Accent::Indigo,
            },
            None,
        )
        .unwrap();
    let id = data.active_class_id.unwrap();
    let context = vault.chat_context(id).unwrap();
    let semester = &data.semesters[0].record;
    vault
        .semester_set_status(semester.id, SemesterStatus::Archived, semester.revision_id)
        .unwrap();
    let fixture = Fixture::new();
    let service = configured(&env.path().join("ai-support"), &fixture, Provider::Gemini).await;
    let result = send(
        service,
        context,
        input(id, "Explain a truth table"),
        channel(Arc::new(Mutex::new(vec![]))),
    )
    .await;
    assert_eq!(result.unwrap_err().code, "archived_semester");
    assert!(fixture.generations().is_empty());
}

#[tokio::test]
async fn app_update_maintenance_prevents_paid_dispatch_and_unlocks_after_failure() {
    let fixture = Fixture::new();
    let support = tempfile::tempdir().unwrap();
    let root = tempfile::tempdir().unwrap();
    let service = configured(support.path(), &fixture, Provider::Gemini).await;
    let context = context(root.path());
    let class = context.2.id;
    lock(&service).unwrap().begin_maintenance().unwrap();
    assert_eq!(
        send(
            service.clone(),
            context.clone(),
            input(class, "Explain momentum"),
            channel(Arc::new(Mutex::new(vec![])))
        )
        .await
        .unwrap_err()
        .code,
        "update_busy"
    );
    assert!(fixture.generations().is_empty());
    lock(&service).unwrap().end_maintenance();
    let answer = send(
        service,
        context,
        input(class, "Explain momentum"),
        channel(Arc::new(Mutex::new(vec![]))),
    )
    .await
    .unwrap();
    assert_eq!(
        answer.messages.last().unwrap().status,
        MessageStatus::Complete
    );
}

#[test]
fn published_ai_schemas_match_records_and_reject_future_versions() {
    let root = tempfile::tempdir().unwrap();
    let session = sessions::prepare(
        root.path(),
        Uuid::new_v4(),
        &input(Uuid::new_v4(), "Explain momentum"),
    )
    .unwrap();
    let catalog: Catalog =
        serde_json::from_str(include_str!("../../../model-catalog.json")).unwrap();
    catalog.validate().unwrap();
    let config = AiConfig::default();
    for (name, schema, record) in [
        (
            "model-catalog",
            serde_json::to_value(schemars::schema_for!(Catalog)).unwrap(),
            serde_json::to_value(catalog).unwrap(),
        ),
        (
            "ai-settings",
            serde_json::to_value(schemars::schema_for!(AiConfig)).unwrap(),
            serde_json::to_value(&config).unwrap(),
        ),
        (
            "model-settings",
            serde_json::to_value(schemars::schema_for!(ModelSettings)).unwrap(),
            serde_json::to_value(config.models).unwrap(),
        ),
        (
            "session",
            serde_json::to_value(schemars::schema_for!(Session)).unwrap(),
            serde_json::to_value(session).unwrap(),
        ),
    ] {
        let path =
            Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../schemas/{name}.schema.json"));
        let published: Value = serde_json::from_slice(
            &fs::read(path).expect("Run cargo run --example export_schemas"),
        )
        .unwrap();
        assert_eq!(published, schema, "Published {name} schema drifted");
        assert!(
            jsonschema::is_valid(&published, &record),
            "Invalid {name} serialization"
        );
        if record.get("schemaVersion").is_some() {
            let mut invalid = record.clone();
            invalid["schemaVersion"] = json!(99);
            assert!(!jsonschema::is_valid(&published, &invalid));
        }
    }
}

struct Fixture {
    base: String,
    requests: Arc<Mutex<Vec<(String, Value)>>>,
    stop: Arc<AtomicBool>,
}
impl Fixture {
    fn new() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let requests = Arc::new(Mutex::new(vec![]));
        let stop = Arc::new(AtomicBool::new(false));
        let out = requests.clone();
        let done = stop.clone();
        thread::spawn(move || {
            while !done.load(Ordering::Relaxed) {
                match listener.accept() {
                    Ok((mut socket, _)) => {
                        // BSD/macOS can inherit the listener's nonblocking flag. Request
                        // headers and body may arrive separately, so use blocking reads
                        // on the worker socket instead of treating WouldBlock as EOF.
                        socket.set_nonblocking(false).unwrap();
                        let out = out.clone();
                        thread::spawn(move || {
                            socket
                                .set_read_timeout(Some(Duration::from_secs(3)))
                                .unwrap();
                            let mut bytes = vec![];
                            let mut buffer = [0u8; 8192];
                            let header_end = loop {
                                let n = socket.read(&mut buffer).unwrap_or(0);
                                if n == 0 {
                                    return;
                                }
                                bytes.extend_from_slice(&buffer[..n]);
                                if let Some(index) = bytes.windows(4).position(|w| w == b"\r\n\r\n")
                                {
                                    break index + 4;
                                }
                            };
                            let headers = String::from_utf8_lossy(&bytes[..header_end]);
                            let path = headers
                                .lines()
                                .next()
                                .unwrap()
                                .split_whitespace()
                                .nth(1)
                                .unwrap()
                                .to_string();
                            let length = headers
                                .lines()
                                .find_map(|line| {
                                    line.to_ascii_lowercase()
                                        .strip_prefix("content-length:")
                                        .and_then(|v| v.trim().parse::<usize>().ok())
                                })
                                .unwrap_or(0);
                            while bytes.len() < header_end + length {
                                let n = socket.read(&mut buffer).unwrap_or(0);
                                if n == 0 {
                                    return;
                                }
                                bytes.extend_from_slice(&buffer[..n]);
                            }
                            let body: Value =
                                serde_json::from_slice(&bytes[header_end..]).unwrap_or(Value::Null);
                            out.lock().unwrap().push((path.clone(), body.clone()));
                            let provider = if path.starts_with("/anthropic/") {
                                Provider::Anthropic
                            } else if path.starts_with("/gemini/") {
                                Provider::Gemini
                            } else {
                                Provider::Openai
                            };
                            let catalog: Catalog =
                                serde_json::from_str(include_str!("../../../model-catalog.json"))
                                    .unwrap();
                            let (status, kind, response) = if path.contains("/models")
                                && !path.contains(":")
                                && body.is_null()
                            {
                                let models =
                                    catalog.models.iter().filter(|m| m.provider == provider);
                                let value = if provider == Provider::Gemini {
                                    json!({"models":models.map(|m|json!({"name":format!("models/{}",m.api_id),"supportedGenerationMethods":["generateContent"]})).collect::<Vec<_>>()})
                                } else {
                                    json!({"data":models.map(|m|json!({"id":m.api_id})).collect::<Vec<_>>(),"has_more":false})
                                };
                                ("200 OK", "application/json", value.to_string())
                            } else if body.to_string().contains("__http_error__") {
                                (
                                    "429 Too Many Requests",
                                    "application/json",
                                    json!({"error":{"message":"should-not-leak-secret"}})
                                        .to_string(),
                                )
                            } else if body["stream"] == false || path.ends_with(":generateContent")
                            {
                                let text = body.to_string();
                                let answer = if text.contains("__bad_classifier__") {
                                    json!({"tier":"vision","reason":"invalid"}).to_string()
                                } else if text.contains("Task: recall_check") {
                                    json!({"suggestedRating":"hard","feedback":"Close, but impulse equals the change in momentum, not energy.","missingPoint":"J = Δp"}).to_string()
                                } else if text.contains("Task: query_expand") {
                                    json!({"terms":["impulse","momentum","collision"]}).to_string()
                                } else if text.contains("Task: session_summary") {
                                    json!({"summary":"Earlier the learner covered kinematics and confused impulse with energy; that was corrected."}).to_string()
                                } else if text.contains("Task: trajectory_plan") {
                                    json!({"title":"Mechanics masterclass","milestones":[
                                        {"title":"Motion intuition","stage":"primer","focus":"Position, velocity, acceleration"},
                                        {"title":"Momentum and impulse","stage":"core","focus":"J = Δp"},
                                        {"title":"Collisions edge cases","stage":"mastery","focus":"Inelastic limits"}]}).to_string()
                                } else if text.contains("Task: chain_suggest") {
                                    json!({"chains":[]}).to_string()
                                } else {
                                    json!({"tier":"coding","reason":"Code-level explanation is needed."}).to_string()
                                };
                                let value = match provider {
                                    Provider::Copilot => {
                                        unreachable!("Copilot uses its SDK fixture tests")
                                    }
                                    Provider::Openai => {
                                        json!({"status":"completed","output":[{"content":[{"type":"output_text","text":answer}]}],"usage":{"input_tokens":10,"output_tokens":5}})
                                    }
                                    Provider::Anthropic => {
                                        json!({"content":[{"type":"text","text":answer}],"usage":{"input_tokens":10,"output_tokens":5}})
                                    }
                                    Provider::Gemini => {
                                        json!({"candidates":[{"content":{"parts":[{"text":answer}]},"finishReason":"STOP"}],"usageMetadata":{"promptTokenCount":10,"candidatesTokenCount":5}})
                                    }
                                };
                                ("200 OK", "application/json", value.to_string())
                            } else {
                                let text = if body
                                    .to_string()
                                    .contains("Current learning phase: Plan")
                                {
                                    "Learning trajectory: primer, core mechanics, and mastery stages for every requested area. ".repeat(6)
                                } else {
                                    "An actual HTTP stream from the isolated fixture. λ".to_string()
                                };
                                let text = text.as_str();
                                let event = |value: Value| format!("data: {}\n\n", value);
                                let broken = body.to_string().contains("__broken_stream__");
                                let response = match provider {
                                    Provider::Copilot => {
                                        unreachable!("Copilot uses its SDK fixture tests")
                                    }
                                    Provider::Openai => format!(
                                        "{}{}",
                                        event(
                                            json!({"type":"response.output_text.delta","delta":text})
                                        ),
                                        if broken {
                                            String::new()
                                        } else {
                                            event(
                                                json!({"type":"response.completed","response":{"usage":{"input_tokens":100,"output_tokens":20,"input_tokens_details":{"cached_tokens":10}}}}),
                                            )
                                        }
                                    ),
                                    Provider::Anthropic => format!(
                                        "{}{}{}{}",
                                        event(
                                            json!({"type":"message_start","message":{"usage":{"input_tokens":100,"output_tokens":1}}})
                                        ),
                                        event(
                                            json!({"type":"content_block_delta","delta":{"type":"text_delta","text":text}})
                                        ),
                                        event(
                                            json!({"type":"message_delta","usage":{"output_tokens":20}})
                                        ),
                                        event(json!({"type":"message_stop"}))
                                    ),
                                    Provider::Gemini => event(
                                        json!({"candidates":[{"content":{"parts":[{"text":text}]},"finishReason":"STOP"}],"usageMetadata":{"promptTokenCount":100,"candidatesTokenCount":15,"thoughtsTokenCount":5,"cachedContentTokenCount":10}}),
                                    ),
                                };
                                ("200 OK", "text/event-stream", response)
                            };
                            let header=format!("HTTP/1.1 {status}\r\nContent-Type: {kind}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",response.len());
                            let _ = socket.write_all(header.as_bytes());
                            if body.to_string().contains("__slow_reply__") {
                                for chunk in response.as_bytes().chunks(20) {
                                    if socket.write_all(chunk).is_err() {
                                        break;
                                    }
                                    thread::sleep(Duration::from_millis(80));
                                }
                            } else {
                                let _ = socket.write_all(response.as_bytes());
                            }
                        });
                    }
                    Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                        thread::sleep(Duration::from_millis(2))
                    }
                    Err(_) => break,
                }
            }
        });
        Self {
            base,
            requests,
            stop,
        }
    }
    fn generations(&self) -> Vec<Value> {
        self.requests
            .lock()
            .unwrap()
            .iter()
            .filter(|(_, body)| !body.is_null())
            .map(|(_, body)| body.clone())
            .collect()
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}
fn channel(events: Arc<Mutex<Vec<Value>>>) -> Channel<ChatEvent> {
    Channel::new(move |body| {
        events
            .lock()
            .unwrap()
            .push(body.deserialize::<Value>().unwrap());
        Ok(())
    })
}
fn context(root: &Path) -> NativeContext {
    let device = Uuid::new_v4();
    let profile = Profile::new(crate::storage::tests::input(), device).unwrap();
    let class = ClassRecord::new(
        crate::records::ClassInput {
            title: "Computer Science".into(),
            course_code: "CS 201".into(),
            description: "Synthetic tests only".into(),
            accent: crate::records::Accent::Indigo,
        },
        device,
    )
    .unwrap();
    (root.into(), profile, class, device)
}
fn input(class: Uuid, prompt: &str) -> SendInput {
    SendInput {
        class_id: class,
        session_id: None,
        expected_revision: None,
        request_id: Uuid::new_v4(),
        prompt: prompt.into(),
        think_out_loud: None,
        mode: RoutingMode::Auto,
        retry_message_id: None,
        chapter_id: None,
        phase: None,
        memory_scope: None,
        confidence: None,
        attachment_ids: vec![],
        proposition_id: None,
    }
}
async fn configured(support: &Path, fixture: &Fixture, provider: Provider) -> SharedAi {
    let service = Arc::new(Mutex::new(
        AiService::new(support.into(), Some(fixture.base.clone())).unwrap(),
    ));
    let status = connect(
        service.clone(),
        ConnectInput {
            provider,
            label: "Test connection".into(),
            api_key: "fixture-test-secret".into(),
        },
    )
    .await
    .unwrap();
    let id = status.connections[0].id;
    let ids = match provider {
        Provider::Copilot => unreachable!("This fixture covers direct API protocols"),
        Provider::Openai => [
            "gpt-6.2-sol",
            "gpt-6-luna",
            "gpt-6.1-terra",
            "gpt-6.2-astra",
        ],
        Provider::Anthropic => [
            "claude-opus-5-5",
            "claude-haiku-5-5",
            "claude-sonnet-5-5",
            "claude-sonnet-5-5",
        ],
        Provider::Gemini => [
            "gemini-4-carbon",
            "gemini-4-hydrogen",
            "gemini-4-neon",
            "gemini-4-neon",
        ],
    };
    let binding = |api: &str| {
        Some(Binding {
            connection_id: id,
            model_id: format!("{}:{api}", provider.id()),
            reasoning_effort: Some("low".into()),
        })
    };
    let models = ModelSettings {
        strong: binding(ids[0]),
        cheap: binding(ids[1]),
        vision: binding(ids[2]),
        coding: binding(ids[3]),
    };
    let ready = lock(&service)
        .unwrap()
        .save_models(models, status.revision_id)
        .unwrap();
    assert!(ready.ready);
    service
}

#[tokio::test]
async fn all_three_protocols_stream_and_persist_without_secret_files() {
    for provider in [Provider::Openai, Provider::Anthropic, Provider::Gemini] {
        let fixture = Fixture::new();
        let support = tempfile::tempdir().unwrap();
        let root = tempfile::tempdir().unwrap();
        let service = configured(support.path(), &fixture, provider).await;
        let context = context(root.path());
        let class = context.2.id;
        let events = Arc::new(Mutex::new(vec![]));
        let result = send(
            service.clone(),
            context,
            input(class, "Explain conservation of momentum"),
            channel(events.clone()),
        )
        .await
        .unwrap();
        let answer = result.messages.last().unwrap();
        assert_eq!(
            answer.status,
            MessageStatus::Complete,
            "{provider:?}: {:?}",
            answer.error
        );
        assert_eq!(answer.attribution.as_ref().unwrap().tier, Tier::Strong);
        assert!(answer.content.contains('λ'));
        assert_eq!(answer.usage.as_ref().unwrap().output_tokens, Some(20));
        assert_eq!(
            lock(&service)
                .unwrap()
                .spend(class, None)
                .unwrap()
                .operation_count,
            1
        );
        let persisted = sessions::load(root.path(), result.id, class).unwrap();
        assert_eq!(persisted.messages.last().unwrap().content, answer.content);
        let event = events.lock().unwrap();
        assert!(event.iter().any(|e| e["type"] == "delta"));
        assert!(event.iter().any(|e| e["type"] == "finished"));
        let settings = fs::read_to_string(support.path().join("ai-settings.json")).unwrap();
        assert!(!settings.contains("fixture-test-secret"));
        assert!(!serde_json::to_string(&result)
            .unwrap()
            .contains("fixture-test-secret"));
    }
}
#[tokio::test]
async fn coding_is_exclusive_classification_is_narrow_and_duplicates_are_not_dispatched() {
    let fixture = Fixture::new();
    let support = tempfile::tempdir().unwrap();
    let root = tempfile::tempdir().unwrap();
    let service = configured(support.path(), &fixture, Provider::Openai).await;
    let context = context(root.path());
    let class = context.2.id;
    let request = input(class, "Debug this Python code");
    let request_id = request.request_id;
    let answer = send(
        service.clone(),
        context.clone(),
        request,
        channel(Arc::new(Mutex::new(vec![]))),
    )
    .await
    .unwrap();
    assert_eq!(
        answer
            .messages
            .last()
            .unwrap()
            .attribution
            .as_ref()
            .unwrap()
            .tier,
        Tier::Coding
    );
    assert_eq!(fixture.generations()[0]["model"], "gpt-6.2-astra");
    let mut duplicate = input(class, "Debug this Python code");
    duplicate.request_id = request_id;
    assert_eq!(
        send(
            service.clone(),
            context.clone(),
            duplicate,
            channel(Arc::new(Mutex::new(vec![])))
        )
        .await
        .unwrap_err()
        .code,
        "duplicate_request"
    );
    assert_eq!(fixture.generations().len(), 1);
    let ambiguous = send(
        service.clone(),
        context,
        input(class, "Explain recursion"),
        channel(Arc::new(Mutex::new(vec![]))),
    )
    .await
    .unwrap();
    assert_eq!(
        ambiguous
            .messages
            .last()
            .unwrap()
            .attribution
            .as_ref()
            .unwrap()
            .tier,
        Tier::Coding
    );
    let calls = fixture.generations();
    assert_eq!(calls.len(), 3);
    assert_eq!(calls[1]["model"], "gpt-6-luna");
    assert_eq!(calls[1]["stream"], false);
    assert_eq!(calls[2]["model"], "gpt-6.2-astra");
    assert_eq!(
        lock(&service)
            .unwrap()
            .spend(class, Some(ambiguous.id))
            .unwrap()
            .operation_count,
        2
    );
}
#[tokio::test]
async fn invalid_intent_and_provider_failures_preserve_text_without_fallback() {
    let fixture = Fixture::new();
    let support = tempfile::tempdir().unwrap();
    let root = tempfile::tempdir().unwrap();
    let service = configured(support.path(), &fixture, Provider::Openai).await;
    let context = context(root.path());
    let class = context.2.id;
    let result = send(
        service.clone(),
        context.clone(),
        input(class, "Explain recursion __bad_classifier__"),
        channel(Arc::new(Mutex::new(vec![]))),
    )
    .await
    .unwrap();
    assert_eq!(
        result.messages.last().unwrap().error_code.as_deref(),
        Some("intent_required")
    );
    assert_eq!(fixture.generations().len(), 1);
    let result = send(
        service.clone(),
        context.clone(),
        input(class, "Debug this Python code __http_error__"),
        channel(Arc::new(Mutex::new(vec![]))),
    )
    .await
    .unwrap();
    let last = result.messages.last().unwrap();
    assert_eq!(last.status, MessageStatus::Failed);
    assert_eq!(last.attribution.as_ref().unwrap().tier, Tier::Coding);
    assert_eq!(last.error_code.as_deref(), Some("provider_limit"));
    assert!(!last
        .error
        .as_ref()
        .unwrap()
        .contains("should-not-leak-secret"));
    assert_eq!(fixture.generations().len(), 2);
    let result = send(
        service,
        context,
        input(class, "Explain momentum __broken_stream__"),
        channel(Arc::new(Mutex::new(vec![]))),
    )
    .await
    .unwrap();
    assert_eq!(
        result.messages.last().unwrap().status,
        MessageStatus::Failed
    );
    assert!(!result.messages.last().unwrap().content.is_empty());
}
#[tokio::test]
async fn cancellation_and_setup_gate_prevent_extra_requests() {
    let fixture = Fixture::new();
    let support = tempfile::tempdir().unwrap();
    let root = tempfile::tempdir().unwrap();
    let service = configured(support.path(), &fixture, Provider::Openai).await;
    let context = context(root.path());
    let class = context.2.id;
    let request = input(class, "Explain momentum __slow_reply__");
    let id = request.request_id;
    let copied = service.clone();
    let task = tokio::spawn(async move {
        tokio::time::sleep(Duration::from_millis(120)).await;
        lock(&copied).unwrap().cancel(id).unwrap();
    });
    let result = send(
        service.clone(),
        context.clone(),
        request,
        channel(Arc::new(Mutex::new(vec![]))),
    )
    .await
    .unwrap();
    task.await.unwrap();
    assert_eq!(
        result.messages.last().unwrap().status,
        MessageStatus::Canceled
    );
    assert_eq!(
        lock(&service)
            .unwrap()
            .spend(class, None)
            .unwrap()
            .unknown_cost_operations,
        1
    );
    assert!(lock(&service).unwrap().active.is_none());
    let before = fixture.generations().len();
    let status = lock(&service).unwrap().status();
    let mut incomplete = status.models.clone();
    incomplete.coding = None;
    assert!(lock(&service)
        .unwrap()
        .save_models(incomplete, status.revision_id)
        .is_err());
    lock(&service)
        .unwrap()
        .disconnect(status.connections[0].id)
        .unwrap();
    assert!(!lock(&service).unwrap().status().ready);
    assert_eq!(
        send(
            service,
            context,
            input(class, "Explain momentum"),
            channel(Arc::new(Mutex::new(vec![])))
        )
        .await
        .unwrap_err()
        .code,
        "setup_required"
    );
    assert_eq!(fixture.generations().len(), before);
}

#[test]
fn every_prompt_requires_latex_math() {
    use crate::study::records::Phase;
    for phase in [Phase::Measure, Phase::Plan, Phase::Teach, Phase::Practice] {
        assert!(super::phase_guidance(phase).contains("LaTeX"));
    }
}

#[test]
fn phase_guidance_encodes_the_evidence_based_learning_loop() {
    use crate::study::records::Phase;
    let measure = super::phase_guidance(Phase::Measure);
    assert!(
        measure.contains("pre-test")
            && measure.contains("confidence")
            && measure.contains("hypercorrection")
    );
    let plan = super::phase_guidance(Phase::Plan);
    assert!(
        plan.contains("Learning Trajectory")
            && plan.contains("Primer")
            && plan.contains("Core Mechanics")
            && plan.contains("Mastery / Edge Cases")
            && plan.contains("Never ask the learner to narrow")
            && plan.contains("interleaved retrieval")
    );
    let teach = super::phase_guidance(Phase::Teach);
    assert!(
        teach.contains("dual coding") && teach.contains("Mermaid") && teach.contains("why or how")
    );
    let practice = super::phase_guidance(Phase::Practice);
    assert!(practice.contains("interleaved transfer") && practice.contains("do not reveal"));
    for phase in [Phase::Measure, Phase::Plan, Phase::Teach, Phase::Practice] {
        assert!(super::phase_guidance(phase).starts_with("\nCurrent learning phase:"));
    }
}

#[tokio::test]
async fn study_assistant_uses_only_cheap_with_a_strict_schema_and_records_usage() {
    for provider in [Provider::Openai, Provider::Anthropic, Provider::Gemini] {
        let fixture = Fixture::new();
        let support = tempfile::tempdir().unwrap();
        let service = configured(support.path(), &fixture, provider).await;
        let class = Uuid::new_v4();
        let value = assist::structured(
            &service,
            class,
            None,
            assist::Task::RecallCheck,
            json!({"learnerAttempt":"Impulse is energy"}),
            Duration::from_secs(10),
        )
        .await
        .unwrap();
        let check = assist::recall_result(value).unwrap();
        assert_eq!(check.suggested_rating, crate::study::review::Rating::Hard);
        let body = fixture.generations().pop().unwrap();
        let cheap = match provider {
            Provider::Openai => "gpt-6-luna",
            Provider::Anthropic => "claude-haiku-5-5",
            _ => "gemini",
        };
        let text = body.to_string();
        assert!(
            text.contains(cheap) || provider == Provider::Gemini,
            "{text}"
        );
        assert!(text.contains("suggestedRating"), "schema sent: {text}");
        let spend = lock(&service).unwrap().spend(class, None).unwrap();
        assert_eq!(spend.operation_count, 1);
        let terms = assist::expand_query(&service, Some(class), "What is impulse?").await;
        assert_eq!(terms, vec!["impulse", "momentum", "collision"]);
    }
}

#[tokio::test]
async fn image_turns_route_to_vision_with_inline_image_parts() {
    for provider in [Provider::Openai, Provider::Anthropic, Provider::Gemini] {
        let fixture = Fixture::new();
        let support = tempfile::tempdir().unwrap();
        let root = tempfile::tempdir().unwrap();
        let service = configured(support.path(), &fixture, provider).await;
        let context = context(root.path());
        let mut png = b"\x89PNG\r\n\x1a\n".to_vec();
        png.extend_from_slice(&[7; 40]);
        let image = attachments::save(root.path(), context.3, &png).unwrap();
        let mut request = input(
            context.2.id,
            "What does this diagram show? Debug this Python code",
        );
        request.attachment_ids = vec![image.id];
        request.confidence = Some(crate::study::review::Confidence::Medium);
        let answer = send(
            service,
            context,
            request,
            channel(Arc::new(Mutex::new(vec![]))),
        )
        .await
        .unwrap();
        let reply = answer.messages.last().unwrap();
        assert_eq!(reply.status, MessageStatus::Complete, "{:?}", reply.error);
        assert_eq!(reply.attribution.as_ref().unwrap().tier, Tier::Vision);
        assert_eq!(answer.messages[0].attachments, vec![image.clone()]);
        assert_eq!(
            answer.intent, None,
            "an image turn must not make Vision sticky"
        );
        let body = fixture.generations().pop().unwrap().to_string();
        let marker = match provider {
            Provider::Openai => "input_image",
            Provider::Anthropic => "\"type\":\"image\"",
            _ => "inlineData",
        };
        assert!(body.contains(marker), "{provider:?}: {body}");
        assert!(body.contains("My confidence: medium"));
    }
}

fn old_message(role: MessageRole, content: &str) -> ChatMessage {
    serde_json::from_value(json!({
        "id": Uuid::new_v4(), "role": role, "content": content, "thinkOutLoud": null,
        "createdAt": chrono::Utc::now(), "requestId": Uuid::new_v4(), "status": "complete",
        "attribution": null, "error": null, "errorCode": null, "operationIds": [],
        "usage": null, "estimatedUsd": null}))
    .unwrap()
}

#[tokio::test]
async fn plan_turns_save_a_trajectory_and_long_sessions_use_a_rolling_summary() {
    let fixture = Fixture::new();
    let support = tempfile::tempdir().unwrap();
    let root = tempfile::tempdir().unwrap();
    let service = configured(support.path(), &fixture, Provider::Openai).await;
    let context = context(root.path());
    let class = context.2.id;
    let mut request = input(
        class,
        "Plan a deep masterclass on all of mechanics: kinematics, momentum, energy, rotation.",
    );
    request.phase = Some(crate::study::records::Phase::Plan);
    let planned = send(
        service.clone(),
        context.clone(),
        request,
        channel(Arc::new(Mutex::new(vec![]))),
    )
    .await
    .unwrap();
    let reply = planned.messages.last().unwrap();
    assert_eq!(reply.status, MessageStatus::Complete, "{:?}", reply.error);
    let trajectory = planned.trajectory.clone().expect("trajectory saved");
    assert_eq!(trajectory.milestones.len(), 3);
    assert_eq!(trajectory.current().unwrap().title, "Motion intuition");
    assert!(fixture
        .generations()
        .iter()
        .any(|b| b.to_string().contains("Task: trajectory_plan")
            && b.to_string().contains("gpt-6-luna")));

    // Grow the session far past the recent window, then ask again.
    let mut long = planned.clone();
    let mut history = vec![];
    for i in 0..40 {
        history.push(old_message(
            MessageRole::User,
            &format!("Old question {i} {}", "q".repeat(2500)),
        ));
        history.push(old_message(
            MessageRole::Assistant,
            &format!("Old answer {i} {}", "a".repeat(2500)),
        ));
    }
    history.append(&mut long.messages);
    long.messages = history;
    let expected = long.revision_id;
    sessions::save(root.path(), &mut long, Some(expected)).unwrap();
    let mut follow = input(class, "Now explain impulse in collisions.");
    follow.session_id = Some(long.id);
    follow.expected_revision = Some(long.revision_id);
    let answered = send(
        service.clone(),
        context.clone(),
        follow,
        channel(Arc::new(Mutex::new(vec![]))),
    )
    .await
    .unwrap();
    let reply = answered.messages.last().unwrap();
    assert_eq!(reply.status, MessageStatus::Complete, "{:?}", reply.error);
    let summary = answered.summary.as_ref().expect("rolling summary saved");
    assert!(summary.text.contains("kinematics"));
    let stats = reply.context.as_ref().unwrap();
    assert!(stats.summarized_turns > 0 && stats.recent_turns > 0);
    assert!(stats.approx_tokens as usize <= context::TOKEN_BUDGET);
    assert_eq!(stats.trajectory_milestones, 3);
    let main = fixture
        .generations()
        .into_iter()
        .rev()
        .find(|b| b["stream"] != false)
        .unwrap()
        .to_string();
    assert!(main.contains("EARLIER IN THIS SESSION"));
    assert!(main.contains("LEARNING STATE"));
    assert!(
        !main.contains("Old question 0 "),
        "the oldest turn left the recent window"
    );
    assert!(main.contains("Now explain impulse in collisions."));
    // A follow-up Plan reply refreshes the trajectory but keeps each milestone's identity.
    let ids = |t: &Option<Trajectory>| {
        t.as_ref()
            .unwrap()
            .milestones
            .iter()
            .map(|m| m.id)
            .collect::<Vec<_>>()
    };
    assert_eq!(ids(&answered.trajectory), ids(&planned.trajectory));
    // Marking a milestone covered is revision-checked.
    let milestone = trajectory.milestones[0].id;
    let marked = set_milestone(
        root.path(),
        class,
        answered.id,
        answered.revision_id,
        milestone,
        true,
    )
    .unwrap();
    assert!(marked.trajectory.unwrap().milestones[0].covered);
    assert_eq!(
        set_milestone(
            root.path(),
            class,
            answered.id,
            answered.revision_id,
            milestone,
            false
        )
        .unwrap_err()
        .code,
        "revision_conflict"
    );
}

#[test]
fn older_session_and_idea_files_still_load_unchanged() {
    let id = Uuid::new_v4();
    let class = Uuid::new_v4();
    // v1: before chapters, phases, confidence, images, trajectories, or summaries.
    let v1 = json!({"schemaVersion":1,"id":id,"revisionId":Uuid::new_v4(),"parentRevisionIds":[],
        "createdAt":"2026-01-01T00:00:00Z","updatedAt":"2026-01-01T00:00:00Z","writerDeviceId":Uuid::new_v4(),
        "classId":class,"title":"Old","intent":null,"messages":[
            {"id":Uuid::new_v4(),"role":"user","content":"Hi","thinkOutLoud":null,"createdAt":"2026-01-01T00:00:00Z",
             "requestId":Uuid::new_v4(),"status":"complete","attribution":null,"error":null,"errorCode":null,
             "operationIds":[],"usage":null,"estimatedUsd":null}]});
    let session: Session = serde_json::from_value(v1.clone()).unwrap();
    session.validate().unwrap();
    assert!(session.trajectory.is_none() && session.summary.is_none());
    assert!(session.messages[0].context.is_none());
    // Re-saving adds no new keys for features the session never used.
    let saved = serde_json::to_value(&session).unwrap();
    for key in ["trajectory", "summary", "citationMap"] {
        assert!(saved.get(key).is_none(), "{key}");
    }
    assert!(saved["messages"][0].get("context").is_none());
    // v2 with the 0.10 fields.
    let mut v2 = v1;
    v2["schemaVersion"] = json!(2);
    v2["phase"] = json!("practice");
    v2["messages"][0]["confidence"] = json!("high");
    let session: Session = serde_json::from_value(v2).unwrap();
    session.validate().unwrap();
    // Unknown future fields are still refused rather than silently dropped.
    let mut future = serde_json::to_value(&session).unwrap();
    future["newThing"] = json!(1);
    assert!(serde_json::from_value::<Session>(future).is_err());

    let idea = json!({"schemaVersion":1,"id":Uuid::new_v4(),"revisionId":Uuid::new_v4(),"parentRevisionIds":[],
        "writerDeviceId":Uuid::new_v4(),"createdAt":"2026-01-01T00:00:00Z","updatedAt":"2026-01-01T00:00:00Z",
        "title":"Momentum","body":"p = mv","citations":[]});
    let value: crate::study::records::Proposition = serde_json::from_value(idea.clone()).unwrap();
    crate::records::RevisionRecord::validate(&value).unwrap();
    assert!(value.prerequisites.is_empty() && value.mastery_tier.is_none());
    assert_eq!(
        serde_json::to_value(&value).unwrap(),
        idea,
        "round-trips byte-for-byte"
    );
    let mut own = value.clone();
    own.prerequisites = vec![own.id];
    assert!(crate::records::RevisionRecord::validate(&own).is_err());
}
