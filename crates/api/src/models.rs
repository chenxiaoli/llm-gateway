use axum::extract::State;
use axum::http::HeaderMap;
use axum::Json;
use serde_json::{json, Value};
use std::collections::HashSet;
use std::sync::Arc;

use llm_gateway_auth::hash_api_key;
use llm_gateway_storage::ModelWithProvider;

use crate::error::ApiError;
use crate::extractors::extract_bearer_token;
use crate::AppState;

/// Models that have no channel of their own but are served by another model
/// in the same fallback group. They are valid request targets — the proxy
/// falls back to the group — so clients must be able to see them.
fn fallback_alias_models(
    config: &llm_gateway_storage::ModelFallbackConfig,
    servable: &HashSet<String>,
) -> Vec<String> {
    let mut aliases: Vec<String> = Vec::new();
    for group in &config.config {
        // A group only serves models if at least one of its members has a
        // channel — otherwise requesting any of them fails.
        let group_has_channel = group
            .models
            .iter()
            .any(|m| servable.contains(&m.to_lowercase()));
        if !group_has_channel {
            continue;
        }
        for name in &group.models {
            if servable.contains(&name.to_lowercase()) {
                continue;
            }
            if !aliases.iter().any(|m| m.eq_ignore_ascii_case(name)) {
                aliases.push(name.clone());
            }
        }
    }
    aliases
}

/// GET /v1/models — list models available via enabled channels
pub async fn list_models(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
) -> Result<Json<Value>, ApiError> {
    // Auth check - any valid key can list models
    let raw_token = extract_bearer_token(&headers)?;
    let token_hash = hash_api_key(&raw_token);
    let api_key = state
        .storage
        .get_key_by_hash(&token_hash)
        .await
        .map_err(|e| ApiError::Internal(e.to_string()))?
        .ok_or(ApiError::Unauthorized)?;

    // Get all models with their providers
    let models = state
        .storage
        .list_models()
        .await
        .map_err(|e| ApiError::Internal(e.to_string()))?;

    // Filter to only models that have at least one enabled ChannelModel
    let mut result: Vec<ModelWithProvider> = Vec::new();
    for m in models {
        // Check if model has any channel models
        let channel_models = state
            .storage
            .get_channel_models_for_model(&m.model.id)
            .await
            .map_err(|e| ApiError::Internal(e.to_string()))?;

        if channel_models.iter().any(|cm| cm.enabled) {
            result.push(m);
        }
    }

    // Fallback aliases: models with no channel of their own that are served by
    // another model in the same fallback group.
    let servable: HashSet<String> = result
        .iter()
        .map(|m| m.model.name.to_lowercase())
        .collect();
    let mut alias_models: Vec<String> = Vec::new();
    if let Some(fallback_id) = api_key.model_fallback_id.as_ref() {
        if let Ok(Some(config)) = state.storage.get_model_fallback(fallback_id).await {
            alias_models = fallback_alias_models(&config, &servable);
        }
    }

    // Convert to OpenAI format
    let mut openai_models: Vec<Value> = result
        .iter()
        .map(|m| {
            json!({
                "id": m.model.name,
                "object": "model",
                "created": m.model.created_at.timestamp(),
                "owned_by": "gateway",
            })
        })
        .collect();

    let now = chrono::Utc::now().timestamp();
    openai_models.extend(alias_models.into_iter().map(|name| {
        json!({
            "id": name,
            "object": "model",
            "created": now,
            "owned_by": "gateway",
        })
    }));

    Ok(Json(json!({
        "object": "list",
        "data": openai_models,
    })))
}

#[cfg(test)]
mod tests {
    use super::*;
    use llm_gateway_storage::{ModelFallbackConfig, ModelFallbackGroup};

    fn config(groups: Vec<ModelFallbackGroup>) -> ModelFallbackConfig {
        ModelFallbackConfig {
            id: "fb-1".into(),
            name: "fallback".into(),
            config: groups,
            created_by: None,
            created_at: chrono::Utc::now(),
        }
    }

    fn group(models: &[&str]) -> ModelFallbackGroup {
        ModelFallbackGroup {
            models: models.iter().map(|m| m.to_string()).collect(),
            priorities: (1..=models.len() as i32).collect(),
        }
    }

    fn servable(names: &[&str]) -> HashSet<String> {
        names.iter().map(|n| n.to_lowercase()).collect()
    }

    #[test]
    fn alias_model_without_channel_is_listed_when_group_has_channel() {
        let cfg = config(vec![group(&["glm-5.1", "minimax-m3.1-flash"])]);
        let aliases = fallback_alias_models(&cfg, &servable(&["minimax-m3.1-flash"]));
        assert_eq!(aliases, vec!["glm-5.1".to_string()]);
    }

    #[test]
    fn servable_models_are_not_repeated_as_aliases() {
        let cfg = config(vec![group(&["glm-5.1", "minimax-m3.1-flash"])]);
        let aliases = fallback_alias_models(&cfg, &servable(&["glm-5.1", "minimax-m3.1-flash"]));
        assert!(aliases.is_empty());
    }

    #[test]
    fn group_without_any_channel_yields_no_aliases() {
        let cfg = config(vec![group(&["glm-5.1", "minimax-m3.1-flash"])]);
        let aliases = fallback_alias_models(&cfg, &servable(&["gpt-4o"]));
        assert!(aliases.is_empty());
    }

    #[test]
    fn alias_is_matched_case_insensitively() {
        let cfg = config(vec![group(&["GLM-5.1", "MiniMax-M3.1-Flash"])]);
        let aliases = fallback_alias_models(&cfg, &servable(&["minimax-m3.1-flash"]));
        assert_eq!(aliases, vec!["GLM-5.1".to_string()]);
    }

    #[test]
    fn model_in_two_groups_is_listed_once() {
        let cfg = config(vec![
            group(&["glm-5.1", "minimax-m3.1-flash"]),
            group(&["glm-5.1", "other-model"]),
        ]);
        let aliases = fallback_alias_models(&cfg, &servable(&["minimax-m3.1-flash", "other-model"]));
        assert_eq!(aliases, vec!["glm-5.1".to_string()]);
    }
}