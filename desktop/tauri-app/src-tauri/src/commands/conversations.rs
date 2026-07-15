use crate::{
    memory::{Conversation, ConversationSegment, MemoryDb, MemoryEdge, MemoryNode},
    AppState,
};

#[tauri::command]
pub async fn get_chat_threads(
    state: tauri::State<'_, AppState>,
) -> Result<Vec<crate::memory::ChatThread>, String> {
    let memory = state.memory.clone();
    tauri::async_runtime::spawn_blocking(move || memory.list_chat_threads())
        .await
        .map_err(|error| error.to_string())?
}

#[tauri::command]
pub fn create_chat_thread(
    state: tauri::State<'_, AppState>,
    id: String,
    title: String,
) -> Result<(), String> {
    state.memory.create_chat_thread(&id, &title)
}

#[tauri::command]
pub fn rename_chat_thread(
    state: tauri::State<'_, AppState>,
    id: String,
    title: String,
) -> Result<(), String> {
    state.memory.rename_chat_thread(&id, &title)
}

#[tauri::command]
pub fn archive_chat_thread(state: tauri::State<'_, AppState>, id: String) -> Result<(), String> {
    state.memory.archive_chat_thread(&id)
}

#[tauri::command]
pub fn delete_chat_thread(state: tauri::State<'_, AppState>, id: String) -> Result<(), String> {
    state.memory.delete_chat_thread(&id)
}

// --- Chat Drafts ---
#[tauri::command]
pub fn save_chat_draft(
    state: tauri::State<'_, AppState>,
    thread_id: String,
    text: String,
) -> Result<(), String> {
    state.memory.save_draft(&thread_id, &text)
}

#[tauri::command]
pub fn load_chat_draft(
    state: tauri::State<'_, AppState>,
    thread_id: String,
) -> Result<Option<String>, String> {
    state.memory.load_draft(&thread_id)
}

#[tauri::command]
pub fn list_chat_drafts(
    state: tauri::State<'_, AppState>,
) -> Result<Vec<(String, String, String)>, String> {
    state.memory.list_drafts()
}

#[tauri::command]
pub fn delete_chat_draft(
    state: tauri::State<'_, AppState>,
    thread_id: String,
) -> Result<(), String> {
    state.memory.delete_draft(&thread_id)
}

#[tauri::command]
pub async fn get_memory_graph(
    state: tauri::State<'_, AppState>,
) -> Result<(Vec<MemoryNode>, Vec<MemoryEdge>), String> {
    let memory = state.memory.clone();
    tauri::async_runtime::spawn_blocking(move || memory.graph())
        .await
        .map_err(|error| error.to_string())?
}

#[tauri::command]
pub fn get_memory_path() -> String {
    MemoryDb::path_display()
}

#[tauri::command]
pub fn list_conversations(
    state: tauri::State<'_, AppState>,
    limit: Option<usize>,
) -> Vec<Conversation> {
    state
        .memory
        .list_conversations(limit.unwrap_or(50))
        .unwrap_or_default()
}

#[tauri::command]
pub async fn search_conversations(
    state: tauri::State<'_, AppState>,
    query: String,
    started_on: Option<String>,
    limit: Option<usize>,
) -> Result<Vec<Conversation>, String> {
    let memory = state.memory.clone();
    tauri::async_runtime::spawn_blocking(move || {
        memory.search_conversations(&query, started_on.as_deref(), limit.unwrap_or(50))
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
pub fn get_conversation(state: tauri::State<'_, AppState>, id: String) -> Option<Conversation> {
    state.memory.get_conversation(&id).ok().flatten()
}

#[tauri::command]
pub fn get_conversation_segments(
    state: tauri::State<'_, AppState>,
    id: String,
) -> Vec<ConversationSegment> {
    state
        .memory
        .get_conversation_segments(&id)
        .unwrap_or_default()
}

#[tauri::command]
pub async fn finalize_conversation(
    state: tauri::State<'_, AppState>,
    app: tauri::AppHandle,
    id: String,
    title: String,
) -> Result<(), String> {
    state.memory.finalize_conversation(&id, &title)?;

    // Background knowledge graph extraction from the conversation transcript
    let segments = state
        .memory
        .get_conversation_segments(&id)
        .unwrap_or_default();
    if !segments.is_empty() {
        let memory = state.inner().memory.clone();
        let (provider, api_key, endpoint, model) = crate::current_llm_config(&app);
        if !provider.is_empty() && !api_key.is_empty() {
            tauri::async_runtime::spawn(async move {
                let _ = memory
                    .extract_from_conversation(
                        &segments,
                        &provider,
                        &api_key,
                        endpoint.as_deref(),
                        &model,
                    )
                    .await;
            });
        }
    }
    Ok(())
}

#[tauri::command]
pub fn delete_conversation(state: tauri::State<'_, AppState>, id: String) -> Result<(), String> {
    state.memory.delete_conversation(&id)
}

#[tauri::command]
pub fn update_conversation_segment(
    state: tauri::State<'_, AppState>,
    conversation_id: String,
    segment_id: u64,
    text: String,
) -> Result<(), String> {
    state
        .memory
        .update_conversation_segment(&conversation_id, segment_id, &text)
}

#[tauri::command]
pub fn rename_conversation_speaker(
    state: tauri::State<'_, AppState>,
    conversation_id: String,
    speaker_index: usize,
    label: String,
) -> Result<(), String> {
    state
        .memory
        .rename_conversation_speaker(&conversation_id, speaker_index, &label)
}

#[tauri::command]
pub fn start_new_conversation(
    state: tauri::State<'_, AppState>,
    source: Option<String>,
) -> Result<Conversation, String> {
    let id = format!(
        "conv-{}",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0)
    );
    let now = chrono::Utc::now().to_rfc3339();
    let title = "New conversation";
    let src = source.unwrap_or_else(|| "capture".to_string());
    state.memory.insert_conversation(&id, title, &now, &src)?;
    Ok(Conversation {
        id,
        title: title.to_string(),
        started_at: now,
        ended_at: None,
        duration_secs: 0,
        speaker_count: 1,
        status: "recording".into(),
        source: src,
    })
}
