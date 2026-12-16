//! Official Copilot SDK in Empty mode: no host tools, ambient configuration,
//! agent delegation, memory, or cross-model recovery are enabled.
use super::{
    provider::{Completion, Generation},
    routing::enforce,
    types::*,
    AiService,
};
use crate::{
    error::{AppError, Result},
    storage::{atomic_json, read_json},
};
use copilot_sdk::{
    Client, ClientMode, ClientOptions, CreateSessionOptions, RuntimeConnection,
    SpawnedProcessOptions, SystemMessageConfig,
};
use std::time::Duration;
use tokio_util::sync::CancellationToken;

fn failure() -> AppError {
    AppError::new("copilot_unavailable","Copilot could not complete this request with the selected model. Check your authorization, subscription, and model access. No fallback model was used.")
}
fn require_included_allowance(value: &serde_json::Value) -> Result<()> {
    let buckets = value["quotaSnapshots"].as_object().ok_or_else(|| {
        AppError::new(
            "plan_quota_unknown",
            "Copilot could not verify your included allowance. No request was sent.",
        )
    })?;
    let relevant = ["premium_interactions", "chat", "ai_credits"]
        .iter()
        .filter_map(|key| buckets.get(*key))
        .collect::<Vec<_>>();
    if relevant.is_empty() {
        return Err(AppError::new(
            "plan_quota_unknown",
            "Copilot could not verify your included allowance. No request was sent.",
        ));
    }
    for quota in relevant {
        if quota["overageAllowedWithExhaustedQuota"].as_bool() != Some(false) {
            return Err(AppError::new("plan_overage_enabled", "Turn off additional paid Copilot usage in GitHub billing settings before chatting. Plan-only mode did not send this request."));
        }
        let unlimited = quota["isUnlimitedEntitlement"].as_bool() == Some(true);
        let remaining = quota["remainingPercentage"].as_f64();
        if !unlimited
            && (quota["entitlementRequests"].as_i64().is_none_or(|v| v <= 0)
                || remaining.is_none_or(|v| !v.is_finite() || v <= 0.0 || v > 100.0))
        {
            return Err(AppError::new("plan_allowance_limit", "Your included Copilot allowance is unavailable or exhausted. Wait for its reset; no paid overage or fallback was requested."));
        }
    }
    Ok(())
}
fn options(key: &str, root: &std::path::Path) -> ClientOptions {
    ClientOptions::new(ClientMode::Empty)
        .with_runtime(RuntimeConnection::SpawnedStdio(
            SpawnedProcessOptions::default()
                .with_working_directory(root)
                .with_owned(|owned| owned.with_base_directory(root)),
        ))
        .with_github(|g| g.with_token(key).with_use_logged_in_user(false))
}
pub async fn catalog(key: &str) -> Result<Vec<Model>> {
    let root = tempfile::tempdir()?;
    let client = tokio::time::timeout(
        Duration::from_secs(45),
        Client::start(options(key, root.path())),
    )
    .await
    .map_err(|_| failure())?
    .map_err(|_| failure())?;
    let result = tokio::time::timeout(Duration::from_secs(30), client.list_models())
        .await
        .map_err(|_| failure())
        .and_then(|v| v.map_err(|_| failure()));
    client.force_stop();
    let mut result = result?
        .into_iter()
        .filter(|m| !m.id.to_ascii_lowercase().starts_with("auto"))
        .filter(|m| serde_json::to_value(&m.policy).is_ok_and(|v| v["state"] != "disabled"))
        .take(300)
        .map(|m| Model {
            id: format!("copilot:{}", m.id),
            provider: Provider::Copilot,
            api_id: m.id,
            name: m.name,
            recommended_tiers: vec![Tier::Coding],
            strengths: vec!["Copilot subscription".into()],
            vision: m
                .capabilities
                .supports
                .as_ref()
                .is_some_and(|s| s.vision == Some(true)),
            efforts: m
                .supported_reasoning_efforts
                .unwrap_or_default()
                .into_iter()
                .filter(|v| ["low", "medium", "high", "xhigh"].contains(&v.as_str()))
                .collect(),
            pricing: None,
            documentation_url:
                "https://docs.github.com/en/copilot/reference/ai-models/supported-models".into(),
        })
        .collect::<Vec<_>>();
    result.sort_by(|a, b| a.name.cmp(&b.name));
    Catalog {
        schema_version: 1,
        catalog_version: "copilot-account".into(),
        models: result.clone(),
    }
    .validate()?;
    Ok(result)
}
pub async fn models(key: &str) -> Result<Vec<String>> {
    Ok(catalog(key).await?.into_iter().map(|m| m.api_id).collect())
}
pub fn restore_catalog(service: &mut AiService) {
    if let Ok(catalog) = read_json::<Catalog>(&service.support.join("copilot-models.json")) {
        if catalog.validate().is_ok()
            && catalog
                .models
                .iter()
                .all(|m| m.provider == Provider::Copilot)
        {
            service
                .catalog
                .models
                .retain(|m| m.provider != Provider::Copilot);
            service.catalog.models.extend(catalog.models);
        }
    }
}
pub fn save_catalog(service: &mut AiService, models: Vec<Model>) -> Result<()> {
    let catalog = Catalog {
        schema_version: 1,
        catalog_version: "copilot-account".into(),
        models,
    };
    catalog.validate()?;
    atomic_json(&service.support.join("copilot-models.json"), &catalog, true)?;
    service
        .catalog
        .models
        .retain(|m| m.provider != Provider::Copilot);
    service.catalog.models.extend(catalog.models);
    Ok(())
}
fn session_options(g: &Generation<'_>, root: &std::path::Path) -> CreateSessionOptions {
    let mut options = CreateSessionOptions::default()
        .with_model(&g.model.api_id)
        .with_working_directory(root)
        .with_config_directory(root)
        .with_system_message(
            SystemMessageConfig::new()
                .with_mode("replace")
                .with_content(g.system),
        )
        .with_events(|e| e.with_streaming(true))
        .with_policy(|p| p.with_allowed_models([g.model.api_id.clone()]))
        .with_tools(|t| t.with_available_tools(Vec::<String>::new()))
        .with_permissions(|p| p.deny_all_permissions());
    options.enable_config_discovery = Some(false);
    if let Some(effort) = g.effort {
        options.inference.reasoning_effort = Some(effort.into());
    }
    options
}
fn consume(
    event_type: &str,
    data: &serde_json::Value,
    out: &mut Completion,
    model: &str,
) -> Result<Option<String>> {
    match event_type {
        "assistant.message_delta" => {
            let text = data["deltaContent"].as_str().ok_or_else(failure)?;
            if out.text.len() + text.len() > 120_000 {
                return Err(AppError::new(
                    "response_limit",
                    "The response reached the text limit. Received text is saved.",
                ));
            }
            out.text.push_str(text);
            Ok(Some(text.into()))
        }
        "assistant.message" if out.text.is_empty() => {
            let text = data["content"].as_str().unwrap_or("");
            out.text.push_str(text);
            Ok(Some(text.into()))
        }
        "assistant.usage" => {
            if data["model"].as_str().is_some_and(|v| v != model) {
                return Err(failure());
            }
            out.usage.input_tokens = data["inputTokens"].as_u64();
            out.usage.output_tokens = data["outputTokens"].as_u64();
            out.usage.cached_input_tokens = data["cacheReadTokens"].as_u64().unwrap_or(0);
            out.usage.cache_write_tokens = data["cacheWriteTokens"].as_u64().unwrap_or(0);
            Ok(None)
        }
        "session.idle" => {
            out.terminal = true;
            Ok(None)
        }
        "session.model_change" if data["newModel"].as_str().is_some_and(|v| v != model) => {
            Err(failure())
        }
        "session.error" | "tool.execution_start" | "subagent.started" => Err(failure()),
        _ => Ok(None),
    }
}
pub async fn generate(
    key: &str,
    g: &Generation<'_>,
    cancel: &CancellationToken,
    mut delta: impl FnMut(&str) -> Result<()>,
) -> (Completion, Result<()>) {
    let mut out = Completion::default();
    let result=async{
        enforce(g.purpose,g.tier)?;
        if g.messages.iter().any(|m|!m.images.is_empty()){
            return Err(AppError::new("image_unsupported","Image input is not available through GitHub Copilot in this app. Assign a ChatGPT-plan Vision model to send images. No other model was called."));
        }
        let root=tempfile::tempdir()?;
        let client=tokio::select!{_=cancel.cancelled()=>return Err(AppError::new("canceled","Generation stopped.")),result=tokio::time::timeout(Duration::from_secs(45),Client::start(options(key,root.path())))=>result.map_err(|_|failure())?.map_err(|_|failure())?};
        let turn=async{
            let rpc=client.rpc();
            let account=rpc.account();
            let quota=tokio::select!{
                _=cancel.cancelled()=>return Err(AppError::new("canceled","Generation stopped.")),
                quota=tokio::time::timeout(Duration::from_secs(20),account.get_quota())=>quota.map_err(|_|failure())?.map_err(|_|failure())?
            };
            require_included_allowance(&serde_json::to_value(quota).map_err(|_|failure())?)?;
            let session=client.create_session(session_options(g,root.path())).await.map_err(|_|failure())?;
            let mut events=session.subscribe();
            let prompt=g.messages.iter().map(|m|format!("{}:\n{}",m.role,m.text)).collect::<Vec<_>>().join("\n\n");
            session.send(prompt).await.map_err(|_|failure())?;
            loop{
                let event=tokio::select!{_=cancel.cancelled()=>{let _=session.abort().await;return Err(AppError::new("canceled","Generation stopped. Received text is saved."));},event=tokio::time::timeout(Duration::from_secs(90),events.recv())=>event.map_err(|_|failure())?.map_err(|_|failure())?};
                if let Some(text)=consume(&event.event_type,&event.data,&mut out,&g.model.api_id)?{delta(&text)?;}
                if out.terminal{break;}
            }
            let _=session.disconnect().await;
            if out.text.trim().is_empty(){return Err(failure());}Ok(())
        };
        let result=tokio::time::timeout(Duration::from_secs(600),turn).await.map_err(|_|failure()).and_then(|v|v);
        client.force_stop();result
    }.await;
    (out, result)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[tokio::test]
    async fn isolated_runtime_starts_without_any_real_account_credentials() {
        let root = tempfile::tempdir().unwrap();
        let client = tokio::time::timeout(
            Duration::from_secs(45),
            Client::start(options("fixture-invalid-token", root.path())),
        )
        .await
        .expect("runtime startup deadline")
        .expect("isolated runtime starts before authentication");
        client.force_stop();
    }
    #[test]
    fn refuses_copilot_overages_exhausted_allowances_and_unknown_quota() {
        let included = json!({"quotaSnapshots":{"premium_interactions":{"overageAllowedWithExhaustedQuota":false,"isUnlimitedEntitlement":false,"entitlementRequests":300,"remainingPercentage":10.0}}});
        assert!(require_included_allowance(&included).is_ok());
        let mut paid = included.clone();
        paid["quotaSnapshots"]["premium_interactions"]["overageAllowedWithExhaustedQuota"] =
            json!(true);
        assert!(require_included_allowance(&paid).is_err());
        let mut exhausted = included.clone();
        exhausted["quotaSnapshots"]["premium_interactions"]["remainingPercentage"] = json!(0);
        assert!(require_included_allowance(&exhausted).is_err());
        assert!(require_included_allowance(&json!({"quotaSnapshots":{}})).is_err());
        assert!(require_included_allowance(
            &json!({"quotaSnapshots":{"chat":{"remainingPercentage":100}}})
        )
        .is_err());
    }
    #[test]
    fn sdk_configuration_disables_ambient_auth_tools_and_model_fallback() {
        let root = tempfile::tempdir().unwrap();
        let client = options("fixture-token", root.path());
        assert!(matches!(client.mode, ClientMode::Empty));
        assert_eq!(client.github.use_logged_in_user, Some(false));
        match &client.runtime {
            Some(RuntimeConnection::SpawnedStdio(process)) => {
                assert_eq!(process.owned.base_directory.as_deref(), Some(root.path()))
            }
            _ => panic!("The runtime must remain an isolated child process"),
        }
        let model = Model {
            id: "copilot:selected".into(),
            provider: Provider::Copilot,
            api_id: "selected".into(),
            name: "Selected model".into(),
            recommended_tiers: vec![Tier::Coding],
            strengths: vec![],
            vision: false,
            efforts: vec![],
            pricing: None,
            documentation_url: "https://docs.github.com/en/copilot".into(),
        };
        let generation = Generation {
            model: &model,
            tier: Tier::Coding,
            purpose: super::super::routing::Purpose::CodingTutor,
            effort: None,
            system: "Tutoring only.",
            messages: &[],
            classifier: false,
            schema: None,
            auth_method: AuthMethod::Copilot,
            quota_project: None,
        };
        let session = session_options(&generation, root.path());
        assert_eq!(
            session.policy.allowed_models,
            Some(vec!["selected".to_string()])
        );
        assert_eq!(session.tools.available_tools, Some(vec![]));
        assert_eq!(session.enable_config_discovery, Some(false));
        assert_eq!(session.working_directory.as_deref(), Some(root.path()));
    }
    #[test]
    fn ignores_private_reasoning_and_rejects_model_changes_or_tools() {
        let mut out = Completion::default();
        assert!(consume(
            "assistant.reasoning_delta",
            &json!({"deltaContent":"private"}),
            &mut out,
            "selected"
        )
        .unwrap()
        .is_none());
        assert!(out.text.is_empty());
        assert_eq!(
            consume(
                "assistant.message_delta",
                &json!({"deltaContent":"A useful reply"}),
                &mut out,
                "selected"
            )
            .unwrap(),
            Some("A useful reply".into())
        );
        assert!(consume(
            "assistant.usage",
            &json!({"model":"other","inputTokens":100}),
            &mut out,
            "selected"
        )
        .is_err());
        assert!(consume("tool.execution_start", &json!({}), &mut out, "selected").is_err());
    }
}
