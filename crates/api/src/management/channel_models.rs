use axum::extract::{Path, State};
use axum::http::HeaderMap;
use axum::Json;
use serde::{Deserialize, Serialize};
use std::sync::Arc;

use llm_gateway_storage::{bps_to_ratio, ratio_to_bps, ChannelModel};

use crate::error::ApiError;
use crate::extractors::require_admin;
use crate::AppState;

// --- JSON response wrapper with f64 markup_ratio ---

#[derive(Debug, Clone, Serialize)]
pub struct ChannelModelResponse {
    pub id: String,
    pub channel_id: String,
    pub model_id: String,
    pub upstream_model_name: Option<String>,
    pub priority_override: Option<i32>,
    pub pricing_policy_id: Option<String>,
    pub markup_ratio: f64,
    pub enabled: bool,
    /// Request-body overrides applied to every upstream request routed
    /// through this binding.
    pub extra_params: Option<serde_json::Value>,
    pub created_at: String,
    pub updated_at: String,
}

impl From<ChannelModel> for ChannelModelResponse {
    fn from(cm: ChannelModel) -> Self {
        ChannelModelResponse {
            id: cm.id,
            channel_id: cm.channel_id,
            model_id: cm.model_id,
            upstream_model_name: cm.upstream_model_name,
            priority_override: cm.priority_override,
            pricing_policy_id: cm.pricing_policy_id,
            markup_ratio: bps_to_ratio(cm.markup_ratio),
            enabled: cm.enabled,
            extra_params: cm.extra_params,
            created_at: cm.created_at.to_rfc3339(),
            updated_at: cm.updated_at.to_rfc3339(),
        }
    }
}

// --- JSON request structs (f64 markup_ratio for API boundary) ---

#[derive(Debug, Deserialize)]
pub struct CreateChannelModelRequest {
    pub channel_id: Option<String>,
    pub model_id: String,
    pub upstream_model_name: Option<String>,
    pub priority_override: Option<i32>,
    pub pricing_policy_id: Option<String>,
    pub markup_ratio: Option<f64>,
    pub enabled: Option<bool>,
    /// Request-body overrides applied to every upstream request routed
    /// through this binding. Must be a JSON object.
    pub extra_params: Option<serde_json::Value>,
}

#[derive(Debug, Deserialize)]
pub struct UpdateChannelModelRequest {
    pub upstream_model_name: Option<String>,
    pub priority_override: Option<Option<i32>>,
    pub pricing_policy_id: Option<Option<String>>,
    pub markup_ratio: Option<f64>,
    pub enabled: Option<bool>,
    /// Request-body overrides applied to every upstream request routed
    /// through this binding. An absent field keeps the current set, an
    /// explicit `null` clears it, an object replaces it.
    #[serde(default, deserialize_with = "double_option")]
    pub extra_params: Option<Option<serde_json::Value>>,
}

/// Distinguishes an absent field (`None`) from an explicit `null`
/// (`Some(None)`). Plain `Option<Option<T>>` cannot: serde maps both to
/// `None`, so a partial update could not be told apart from a clear.
fn double_option<'de, T, D>(deserializer: D) -> Result<Option<Option<T>>, D::Error>
where
    T: serde::Deserialize<'de>,
    D: serde::Deserializer<'de>,
{
    serde::Deserialize::deserialize(deserializer).map(Some)
}

/// Rejects an override set that is not a JSON object.
pub(crate) fn validate_extra_params(
    extra_params: Option<&serde_json::Value>,
) -> Result<(), ApiError> {
    if let Some(v) = extra_params {
        if !v.is_object() {
            return Err(ApiError::BadRequest(
                "extra_params must be a JSON object".to_string(),
            ));
        }
    }
    Ok(())
}

pub async fn create_channel_model(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(provider_id): Path<String>,
    Json(input): Json<CreateChannelModelRequest>,
) -> Result<Json<ChannelModelResponse>, ApiError> {
    require_admin(&headers, &state.jwt_secret)?;

    validate_extra_params(input.extra_params.as_ref())?;

    // channel_id is required when creating by provider
    let channel_id = input.channel_id.as_ref()
        .ok_or(ApiError::BadRequest("channel_id is required".to_string()))?;

    // Verify channel belongs to provider
    let channel = state.storage.get_channel(channel_id).await
        .map_err(|e| ApiError::Internal(e.to_string()))?
        .ok_or(ApiError::NotFound("Channel not found".to_string()))?;

    if channel.provider_id != provider_id {
        return Err(ApiError::BadRequest("Channel does not belong to provider".to_string()));
    }

    // Verify model exists
    let _model = state.storage.get_model_by_id(&input.model_id).await
        .map_err(|e| ApiError::Internal(e.to_string()))?
        .ok_or(ApiError::NotFound("Model not found".to_string()))?;

    let now = chrono::Utc::now();
    let cm = ChannelModel {
        id: uuid::Uuid::new_v4().to_string(),
        channel_id: channel_id.clone(),
        model_id: input.model_id,
        upstream_model_name: input.upstream_model_name,
        priority_override: input.priority_override,
        pricing_policy_id: input.pricing_policy_id,
        markup_ratio: ratio_to_bps(input.markup_ratio.unwrap_or(1.0)),
        enabled: input.enabled.unwrap_or(true),
        extra_params: input.extra_params,
        created_at: now,
        updated_at: now,
    };

    let created = state.storage.create_channel_model(&cm).await
        .map_err(|e| ApiError::Internal(e.to_string()))?;

    // Apply the new binding on the next request, not on the next refresh.
    state.registry.reload().await;

    Ok(Json(ChannelModelResponse::from(created)))
}

pub async fn create_channel_model_by_channel(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(channel_id): Path<String>,
    Json(input): Json<CreateChannelModelRequest>,
) -> Result<Json<ChannelModelResponse>, ApiError> {
    require_admin(&headers, &state.jwt_secret)?;

    validate_extra_params(input.extra_params.as_ref())?;

    // Verify channel exists
    let _channel = state.storage.get_channel(&channel_id).await
        .map_err(|e| ApiError::Internal(e.to_string()))?
        .ok_or(ApiError::NotFound("Channel not found".to_string()))?;

    // Verify model exists by ID
    let _model = state.storage.get_model_by_id(&input.model_id).await
        .map_err(|e| ApiError::Internal(e.to_string()))?
        .ok_or(ApiError::NotFound("Model not found".to_string()))?;

    let now = chrono::Utc::now();
    let cm = ChannelModel {
        id: uuid::Uuid::new_v4().to_string(),
        channel_id: channel_id.clone(),
        model_id: input.model_id,
        upstream_model_name: input.upstream_model_name,
        priority_override: input.priority_override,
        pricing_policy_id: input.pricing_policy_id,
        markup_ratio: ratio_to_bps(input.markup_ratio.unwrap_or(1.0)),
        enabled: input.enabled.unwrap_or(true),
        extra_params: input.extra_params,
        created_at: now,
        updated_at: now,
    };

    let created = state.storage.create_channel_model(&cm).await
        .map_err(|e| ApiError::Internal(e.to_string()))?;

    // Apply the new binding on the next request, not on the next refresh.
    state.registry.reload().await;

    Ok(Json(ChannelModelResponse::from(created)))
}

pub async fn list_channel_models(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(provider_id): Path<String>,
) -> Result<Json<Vec<ChannelModelResponse>>, ApiError> {
    require_admin(&headers, &state.jwt_secret)?;

    // Get channels for provider, then channel_models for those channels
    let channels = state.storage.list_channels_by_provider(&provider_id).await
        .map_err(|e| ApiError::Internal(e.to_string()))?;

    let channel_ids: Vec<String> = channels.iter().map(|c| c.id.clone()).collect();

    // Get all channel_models for these channels
    let mut all_models = Vec::new();
    for channel_id in channel_ids {
        let cms = state.storage.list_channel_models_by_channel(&channel_id).await
            .map_err(|e| ApiError::Internal(e.to_string()))?;
        all_models.extend(cms);
    }

    Ok(Json(all_models.into_iter().map(ChannelModelResponse::from).collect()))
}

pub async fn get_channel_model(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Result<Json<ChannelModelResponse>, ApiError> {
    require_admin(&headers, &state.jwt_secret)?;

    let cm = state.storage.get_channel_model(&id).await
        .map_err(|e| ApiError::Internal(e.to_string()))?
        .ok_or(ApiError::NotFound("ChannelModel not found".to_string()))?;

    Ok(Json(ChannelModelResponse::from(cm)))
}

pub async fn update_channel_model(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(input): Json<UpdateChannelModelRequest>,
) -> Result<Json<ChannelModelResponse>, ApiError> {
    require_admin(&headers, &state.jwt_secret)?;

    // An absent field keeps the current set, an explicit `null` clears it.
    validate_extra_params(input.extra_params.as_ref().and_then(|v| v.as_ref()))?;

    let mut cm = state.storage.get_channel_model(&id).await
        .map_err(|e| ApiError::Internal(e.to_string()))?
        .ok_or(ApiError::NotFound("ChannelModel not found".to_string()))?;

    if let Some(upstream) = input.upstream_model_name {
        cm.upstream_model_name = Some(upstream);
    }
    if let Some(priority) = input.priority_override {
        cm.priority_override = priority;
    }
    if let Some(pricing_policy_id) = input.pricing_policy_id {
        cm.pricing_policy_id = pricing_policy_id;
    }
    if let Some(markup_ratio) = input.markup_ratio {
        cm.markup_ratio = ratio_to_bps(markup_ratio);
    }
    if let Some(enabled) = input.enabled {
        cm.enabled = enabled;
    }
    if let Some(extra_params) = input.extra_params {
        cm.extra_params = extra_params;
    }
    cm.updated_at = chrono::Utc::now();

    let updated = state.storage.update_channel_model(&cm).await
        .map_err(|e| ApiError::Internal(e.to_string()))?;

    // Apply the change on the next request, not on the next refresh.
    state.registry.reload().await;

    Ok(Json(ChannelModelResponse::from(updated)))
}

pub async fn delete_channel_model(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Result<axum::http::StatusCode, ApiError> {
    require_admin(&headers, &state.jwt_secret)?;

    state.storage.delete_channel_model(&id).await
        .map_err(|e| ApiError::Internal(e.to_string()))?;

    // Apply the change on the next request, not on the next refresh.
    state.registry.reload().await;

    Ok(axum::http::StatusCode::NO_CONTENT)
}

pub async fn list_channel_models_by_channel(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(channel_id): Path<String>,
) -> Result<Json<Vec<ChannelModelResponse>>, ApiError> {
    require_admin(&headers, &state.jwt_secret)?;

    let models = state.storage.list_channel_models_by_channel(&channel_id).await
        .map_err(|e| ApiError::Internal(e.to_string()))?;

    Ok(Json(models.into_iter().map(ChannelModelResponse::from).collect()))
}
