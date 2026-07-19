use crate::{
    memory::{
        CalendarEvent, Conversation, ConversationSegment, MemoryDb, MemoryEdge, MemoryNode, Note,
        NoteOverwriteProposal, NoteSearchHit, NoteTreeNode,
    },
    AppState,
};

const MAX_PROJECT_TITLE_LEN: usize = 512;
const MAX_PROJECT_CONTENT_LEN: usize = 1_000_000;

fn validate_project_title(title: &str) -> Result<(), String> {
    let title = title.trim();
    if title.is_empty() {
        return Err("project title cannot be empty".to_string());
    }
    if title.len() > MAX_PROJECT_TITLE_LEN {
        return Err(format!(
            "project title exceeds {MAX_PROJECT_TITLE_LEN} characters"
        ));
    }
    if title.contains("..") || title.chars().any(std::path::is_separator) {
        return Err("project title cannot contain '..' or path separators".to_string());
    }
    Ok(())
}

fn validate_project_content(content: &str) -> Result<(), String> {
    if content.len() > MAX_PROJECT_CONTENT_LEN {
        return Err(format!(
            "project content exceeds {MAX_PROJECT_CONTENT_LEN} bytes"
        ));
    }
    Ok(())
}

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
    is_companion: Option<bool>,
) -> Result<(), String> {
    state
        .memory
        .create_chat_thread(&id, &title, is_companion.unwrap_or(false))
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

#[tauri::command]
pub fn set_chat_thread_pinned(
    state: tauri::State<'_, AppState>,
    id: String,
    pinned: bool,
) -> Result<(), String> {
    state.memory.set_chat_thread_pinned(&id, pinned)
}

#[tauri::command]
pub fn set_chat_thread_personality(
    state: tauri::State<'_, AppState>,
    id: String,
    personality: String,
) -> Result<(), String> {
    state.memory.set_chat_thread_personality(&id, &personality)
}

#[tauri::command]
pub fn list_projects(
    state: tauri::State<'_, AppState>,
) -> Result<Vec<crate::memory::Project>, String> {
    state.memory.list_projects()
}

#[tauri::command]
pub fn create_project(
    state: tauri::State<'_, AppState>,
    id: String,
    name: String,
    instructions: Option<String>,
) -> Result<(), String> {
    state
        .memory
        .create_project(&id, &name, instructions.as_deref().unwrap_or_default())
}

#[tauri::command]
pub fn set_project_instructions(
    state: tauri::State<'_, AppState>,
    id: String,
    instructions: String,
) -> Result<(), String> {
    let project = state
        .memory
        .list_projects()?
        .into_iter()
        .find(|project| project.id == id)
        .ok_or_else(|| "project not found".to_string())?;
    state
        .memory
        .update_project(&id, &project.name, &instructions)
}

#[tauri::command]
pub fn set_project_item_context_mode(
    state: tauri::State<'_, AppState>,
    id: String,
    context_mode: String,
) -> Result<(), String> {
    state
        .memory
        .set_project_item_context_mode(&id, &context_mode)
}

#[tauri::command]
pub fn link_project_chat(
    state: tauri::State<'_, AppState>,
    project_id: String,
    thread_id: String,
) -> Result<(), String> {
    state
        .memory
        .link_project_chat_thread(&project_id, &thread_id)
}

#[tauri::command]
pub fn add_project_files(
    state: tauri::State<'_, AppState>,
    project_id: String,
    files: Vec<serde_json::Value>,
) -> Result<(), String> {
    for (index, file) in files.into_iter().enumerate() {
        let title = file
            .get("name")
            .or_else(|| file.get("title"))
            .and_then(|value| value.as_str())
            .ok_or_else(|| "project file name is required".to_string())?;
        let content = file
            .get("content")
            .and_then(|value| value.as_str())
            .ok_or_else(|| "project file content is required".to_string())?;
        validate_project_title(title)?;
        validate_project_content(content)?;
        let id = file
            .get("id")
            .and_then(|value| value.as_str())
            .map(str::to_owned)
            .unwrap_or_else(|| format!("{project_id}-file-{index}"));
        state
            .memory
            .add_project_item(&id, &project_id, title, content, "file")?;
    }
    Ok(())
}

#[tauri::command]
pub fn add_project_sources(
    state: tauri::State<'_, AppState>,
    project_id: String,
    sources: Vec<serde_json::Value>,
) -> Result<(), String> {
    for (index, source) in sources.into_iter().enumerate() {
        let id = source
            .get("id")
            .and_then(|value| value.as_str())
            .map(str::to_owned)
            .unwrap_or_else(|| format!("{project_id}-source-{index}"));
        let source_type = source
            .get("type")
            .and_then(|value| value.as_str())
            .unwrap_or("note");
        if source_type == "conversation" {
            let conversation_id = source
                .get("conversationId")
                .or_else(|| source.get("sourceId"))
                .and_then(|value| value.as_str())
                .ok_or_else(|| "conversation source id is required".to_string())?;
            state
                .memory
                .add_project_conversation_item(&id, &project_id, conversation_id)?;
        } else {
            let title = source
                .get("name")
                .or_else(|| source.get("title"))
                .and_then(|value| value.as_str())
                .ok_or_else(|| "project source name is required".to_string())?;
            let content = source
                .get("content")
                .and_then(|value| value.as_str())
                .ok_or_else(|| "project source content is required".to_string())?;
            validate_project_title(title)?;
            validate_project_content(content)?;
            state
                .memory
                .add_project_item(&id, &project_id, title, content, source_type)?;
        }
    }
    Ok(())
}

#[tauri::command]
pub fn list_notes_tree(state: tauri::State<'_, AppState>) -> Result<Vec<NoteTreeNode>, String> {
    state.memory.list_notes_tree()
}

#[tauri::command]
pub fn get_note(state: tauri::State<'_, AppState>, path: String) -> Result<Note, String> {
    state.memory.get_note(&path)
}

#[tauri::command]
pub fn create_note(
    state: tauri::State<'_, AppState>,
    path: String,
    title: String,
    body: String,
    summary: Option<String>,
    source: Option<String>,
) -> Result<Note, String> {
    state.memory.create_note(
        &path,
        &title,
        &body,
        summary.as_deref(),
        source.as_deref().unwrap_or("manual"),
    )
}

#[tauri::command]
pub fn rename_note(
    state: tauri::State<'_, AppState>,
    path: String,
    title: String,
) -> Result<Note, String> {
    state.memory.rename_note(&path, &title)
}

#[tauri::command]
pub fn propose_note_overwrite(
    state: tauri::State<'_, AppState>,
    path: String,
    body: String,
    summary: Option<String>,
) -> Result<NoteOverwriteProposal, String> {
    state
        .memory
        .propose_note_overwrite(&path, &body, summary.as_deref())
}

#[tauri::command]
pub fn apply_note_overwrite(
    state: tauri::State<'_, AppState>,
    path: String,
    expected_old_body: String,
    body: String,
    summary: Option<String>,
) -> Result<Note, String> {
    state
        .memory
        .apply_note_overwrite(&path, &expected_old_body, &body, summary.as_deref())
}

#[tauri::command]
pub fn search_notes(
    state: tauri::State<'_, AppState>,
    query: String,
    limit: Option<usize>,
) -> Result<Vec<NoteSearchHit>, String> {
    state.memory.search_notes(&query, limit.unwrap_or(20))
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
        let (provider, api_key, endpoint, model) = crate::current_llm_config(&app, "memory");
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
pub async fn confirm_finalize_meeting(
    state: tauri::State<'_, AppState>,
    app: tauri::AppHandle,
    conversation_id: String,
) -> Result<String, String> {
    let conv = state
        .memory
        .get_conversation(&conversation_id)?
        .ok_or_else(|| "conversation not found".to_string())?;
    if conv.source != "meeting" {
        return Err("confirm_finalize_meeting is only valid for meeting conversations".to_string());
    }
    if conv.status == "processing" {
        state
            .memory
            .set_meeting_conversation_finalized(&conversation_id)?;
    }
    state
        .memory
        .finalize_conversation(&conversation_id, &conv.title)?;
    let note = state.memory.export_meeting_conversation(&conversation_id)?;

    // Background knowledge graph extraction from the conversation transcript
    let segments = state
        .memory
        .get_conversation_segments(&conversation_id)
        .unwrap_or_default();
    if !segments.is_empty() {
        let memory = state.memory.clone();
        let (provider, api_key, endpoint, model) = crate::current_llm_config(&app, "memory");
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
    Ok(note.path)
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
        snippet: None,
        score: None,
    })
}

#[tauri::command]
pub async fn summarize_note(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    path: String,
) -> Result<String, String> {
    let note = state.memory.get_note(&path)?;
    let body = if note.body.len() > 24_000 {
        format!("{}\n\n[Note truncated]", &note.body[..24_000])
    } else {
        note.body
    };
    let (provider, api_key, endpoint, model) = crate::current_llm_config(&app, "notes");
    if provider.is_empty() || api_key.is_empty() {
        return Err("No LLM provider configured. Set an API key in settings.".into());
    }
    let prompt = format!(
        "Summarize the following note in 2-3 clear sentences. Keep the original meaning and tone.\n\n{}\n\nSummary:",
        body
    );
    let request = crate::backend_bridge::ChatRequest {
        messages: vec![crate::backend_bridge::ChatMsg {
            role: "user".to_string(),
            text: prompt,
        }],
        model,
        api_key,
        endpoint,
        xai_oauth: false,
        xai_session: String::new(),
    };
    let response = crate::backend_bridge::chat_completion(request).await?;
    Ok(response.content.trim().to_string())
}

#[tauri::command]
pub async fn extract_note_tasks(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    path: String,
) -> Result<Vec<String>, String> {
    let note = state.memory.get_note(&path)?;
    let body = if note.body.len() > 24_000 {
        format!("{}\n\n[Note truncated]", &note.body[..24_000])
    } else {
        note.body
    };
    let (provider, api_key, endpoint, model) = crate::current_llm_config(&app, "notes");
    if provider.is_empty() || api_key.is_empty() {
        return Err("No LLM provider configured. Set an API key in settings.".into());
    }
    let prompt = format!(
        "Extract concrete, actionable tasks from the following note. Respond with a JSON array of short task title strings and nothing else.\n\n{}\n\nTasks:",
        body
    );
    let request = crate::backend_bridge::ChatRequest {
        messages: vec![crate::backend_bridge::ChatMsg {
            role: "user".to_string(),
            text: prompt,
        }],
        model,
        api_key,
        endpoint,
        xai_oauth: false,
        xai_session: String::new(),
    };
    let response = crate::backend_bridge::chat_completion(request).await?;
    let text = response.content.trim();
    let cleaned = text
        .strip_prefix("```json")
        .or_else(|| text.strip_prefix("```"))
        .and_then(|s| s.strip_suffix("```"))
        .unwrap_or(text)
        .trim();
    serde_json::from_str::<Vec<String>>(cleaned)
        .or_else(|_| {
            // Fallback: treat each non-empty line as a task.
            Ok::<_, serde_json::Error>(
                cleaned
                    .lines()
                    .map(str::trim)
                    .filter(|line| !line.is_empty() && !line.starts_with('['))
                    .map(|line| {
                        line.trim_start_matches('-')
                            .trim_start_matches('*')
                            .trim_start_matches('"')
                            .trim_end_matches('"')
                            .trim()
                            .to_string()
                    })
                    .collect(),
            )
        })
        .map_err(|error| format!("Could not parse tasks: {error}"))
}

#[tauri::command]
pub fn move_note(
    state: tauri::State<'_, AppState>,
    old_path: String,
    new_path: String,
) -> Result<Note, String> {
    state.memory.move_note(&old_path, &new_path)
}

#[tauri::command]
pub fn list_calendar_events(
    state: tauri::State<'_, AppState>,
    days_back: Option<i64>,
    days_forward: Option<i64>,
) -> Result<Vec<CalendarEvent>, String> {
    state
        .memory
        .list_calendar_events(days_back.unwrap_or(365), days_forward.unwrap_or(30))
}

#[tauri::command]
pub fn create_note_from_calendar_event(
    state: tauri::State<'_, AppState>,
    slug: String,
) -> Result<Note, String> {
    state.memory.create_note_from_calendar_event(&slug)
}
