//! Tauri commands: a thin layer over the [`app_core::Manager`] traits.
//!
//! Arguments arrive camelCased from JavaScript (`invoke("entity_get_field",
//! { id, path })`); errors are `{ kind, message, details }` objects.

use app_core::{
    AudioClip, Entity, GenerateOptions, ListQuery, ModelStatus, Page, SearchHit, Transcript,
};
use futures::StreamExt;
use serde::Serialize;
use serde_json::Value;
use tauri::ipc::Channel;
use tauri::State;

use crate::AppState;

type Result<T> = std::result::Result<T, app_core::Error>;

// ----- schemas -----------------------------------------------------------

#[tauri::command]
pub async fn schema_put(state: State<'_, AppState>, name: String, schema: Value) -> Result<()> {
    state.0.db().put_schema(&name, schema).await
}

#[tauri::command]
pub async fn schema_get(state: State<'_, AppState>, name: String) -> Result<Option<Value>> {
    state.0.db().get_schema(&name).await
}

#[tauri::command]
pub async fn schema_delete(state: State<'_, AppState>, name: String) -> Result<bool> {
    state.0.db().delete_schema(&name).await
}

#[tauri::command]
pub async fn schema_list(state: State<'_, AppState>) -> Result<Vec<String>> {
    state.0.db().list_schemas().await
}

// ----- entities ----------------------------------------------------------

/// Create an entity; with no `id`, one is generated.
#[tauri::command]
pub async fn entity_create(
    state: State<'_, AppState>,
    id: Option<String>,
    schema: Option<String>,
    contents: Value,
) -> Result<Entity> {
    let db = state.0.db();
    match id {
        Some(id) => db.create_with_id(&id, schema.as_deref(), contents).await,
        None => db.create(schema.as_deref(), contents).await,
    }
}

#[tauri::command]
pub async fn entity_get(state: State<'_, AppState>, id: String) -> Result<Option<Entity>> {
    state.0.db().get(&id).await
}

#[tauri::command]
pub async fn entity_set(state: State<'_, AppState>, id: String, contents: Value) -> Result<Entity> {
    state.0.db().set_contents(&id, contents).await
}

#[tauri::command]
pub async fn entity_get_field(
    state: State<'_, AppState>,
    id: String,
    path: String,
) -> Result<Option<Value>> {
    state.0.db().get_field(&id, &path).await
}

#[tauri::command]
pub async fn entity_set_field(
    state: State<'_, AppState>,
    id: String,
    path: String,
    value: Value,
) -> Result<Entity> {
    state.0.db().set_field(&id, &path, value).await
}

#[tauri::command]
pub async fn entity_remove_field(
    state: State<'_, AppState>,
    id: String,
    path: String,
) -> Result<Entity> {
    state.0.db().remove_field(&id, &path).await
}

#[tauri::command]
pub async fn entity_merge_upsert(
    state: State<'_, AppState>,
    id: String,
    schema: Option<String>,
    patch: Value,
) -> Result<Entity> {
    state.0.db().merge_upsert(&id, schema.as_deref(), patch).await
}

#[tauri::command]
pub async fn entity_exists(state: State<'_, AppState>, id: String) -> Result<bool> {
    state.0.db().exists(&id).await
}

#[tauri::command]
pub async fn entity_delete(state: State<'_, AppState>, id: String) -> Result<bool> {
    state.0.db().delete(&id).await
}

#[tauri::command]
pub async fn entity_verify(state: State<'_, AppState>, id: String) -> Result<()> {
    state.0.db().verify(&id).await
}

#[tauri::command]
pub async fn entity_list(
    state: State<'_, AppState>,
    query: Option<ListQuery>,
) -> Result<Page<Entity>> {
    state.0.db().list(&query.unwrap_or_default()).await
}

#[tauri::command]
pub async fn entity_search(
    state: State<'_, AppState>,
    text: String,
    query: Option<ListQuery>,
) -> Result<Page<SearchHit>> {
    state.0.db().search(&text, &query.unwrap_or_default()).await
}

// ----- llm ---------------------------------------------------------------

#[tauri::command]
pub async fn llm_status(state: State<'_, AppState>) -> Result<ModelStatus> {
    Ok(state.0.llm().status().await)
}

#[tauri::command]
pub async fn llm_prompt(
    state: State<'_, AppState>,
    prompt: String,
    options: Option<GenerateOptions>,
) -> Result<String> {
    state
        .0
        .llm()
        .prompt(&prompt, options.unwrap_or_default())
        .await
}

#[derive(Serialize)]
#[serde(tag = "event", content = "data", rename_all = "snake_case")]
pub enum StreamEvent {
    Token(String),
    Error(app_core::Error),
    Done,
}

/// Stream a response to `on_event` as `{event: "token", data}` messages,
/// ending with `{event: "done"}` or `{event: "error", data}`.
#[tauri::command]
pub async fn llm_prompt_stream(
    state: State<'_, AppState>,
    prompt: String,
    options: Option<GenerateOptions>,
    on_event: Channel<StreamEvent>,
) -> Result<()> {
    let mut stream = state
        .0
        .llm()
        .prompt_stream(&prompt, options.unwrap_or_default())
        .await?;
    while let Some(piece) = stream.next().await {
        let event = match piece {
            Ok(token) => StreamEvent::Token(token),
            Err(e) => StreamEvent::Error(e),
        };
        let failed = matches!(event, StreamEvent::Error(_));
        if on_event.send(event).is_err() {
            return Ok(()); // the webview went away; dropping the stream stops generation
        }
        if failed {
            return Ok(());
        }
    }
    let _ = on_event.send(StreamEvent::Done);
    Ok(())
}

// ----- transcription -----------------------------------------------------

#[tauri::command]
pub async fn transcription_status(state: State<'_, AppState>) -> Result<ModelStatus> {
    Ok(state.0.transcription().status().await)
}

/// Transcribe mono float samples (for example from the Web Audio API).
#[tauri::command]
pub async fn transcribe(
    state: State<'_, AppState>,
    samples: Vec<f32>,
    sample_rate: u32,
) -> Result<Transcript> {
    state
        .0
        .transcription()
        .transcribe(AudioClip::new(samples, sample_rate))
        .await
}

/// Transcribe the bytes of a WAV file.
#[tauri::command]
pub async fn transcribe_wav(state: State<'_, AppState>, wav: Vec<u8>) -> Result<Transcript> {
    state.0.transcription().transcribe_wav(wav).await
}
