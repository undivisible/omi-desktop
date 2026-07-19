//! Memory/conversation/insight export service.
//! Export to JSON, Markdown, CSV formats. Saved to user-chosen path.

use std::fs;
use std::path::{Path, PathBuf};

use crate::memory::MemoryDb;

fn timestamp() -> String {
    chrono::Utc::now().format("%Y%m%d-%H%M%S").to_string()
}

fn desktop_path() -> PathBuf {
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    let desktop = home.join("Desktop");
    if desktop.is_dir() {
        desktop
    } else {
        home.clone()
    }
}

fn home_dir() -> PathBuf {
    std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
}

fn allowed_export_roots() -> Vec<PathBuf> {
    let home = home_dir();
    vec![
        home.clone(),
        home.join("Desktop"),
        home.join("Documents"),
        home.join("Downloads"),
    ]
}

fn contains_parent_dir(path: &Path) -> bool {
    path.components()
        .any(|c| c == std::path::Component::ParentDir)
}

fn is_within_allowed_root(path: &Path) -> bool {
    allowed_export_roots()
        .iter()
        .any(|root| path.starts_with(root))
}

fn path_has_symlink(path: &Path) -> bool {
    let mut current = PathBuf::new();
    for component in path.components() {
        current.push(component);
        if let Ok(meta) = std::fs::symlink_metadata(&current) {
            if meta.file_type().is_symlink() {
                return true;
            }
        }
    }
    false
}

fn export_path(destination: Option<&str>, file_name: String) -> Result<PathBuf, String> {
    let path = match destination.map(str::trim) {
        Some("") => return Err("An export destination is required".into()),
        Some(path) => reqwest::Url::parse(path)
            .ok()
            .filter(|url| url.scheme() == "file")
            .map(|url| {
                url.to_file_path()
                    .map_err(|_| "Invalid file export destination".to_string())
            })
            .transpose()?
            .unwrap_or_else(|| PathBuf::from(path)),
        None => desktop_path().join(file_name),
    };
    if contains_parent_dir(&path) {
        return Err("Export destination cannot contain '..' components".into());
    }
    if !path.is_absolute() {
        return Err("Export destination must be an absolute path".into());
    }
    if !is_within_allowed_root(&path) {
        return Err(
            "Export destination must be inside the home, Desktop, Documents, or Downloads directory".into(),
        );
    }
    if path_has_symlink(&path) {
        return Err("Export destination cannot contain symbolic links".into());
    }
    Ok(path)
}

/// Export all conversations to JSON. Returns file path and byte size.
pub fn export_conversations_json(
    memory: &MemoryDb,
    ids: Option<Vec<String>>,
    destination: Option<&str>,
) -> Result<(String, u64), String> {
    let convos = memory.list_conversations(9999).map_err(|e| e.to_string())?;
    let mut export = serde_json::json!({
        "exported_at": chrono::Utc::now().to_rfc3339(),
        "version": 1,
        "conversations": [],
    });

    let mut items = Vec::new();
    for c in convos {
        if let Some(ref filter_ids) = ids {
            if !filter_ids.contains(&c.id) {
                continue;
            }
        }
        let segments = memory.get_conversation_segments(&c.id).unwrap_or_default();
        let segs: Vec<serde_json::Value> = segments
            .iter()
            .map(|s| {
                serde_json::json!({
                    "speaker": s.speaker_index,
                    "text": s.text,
                    "start_secs": s.start_secs,
                    "end_secs": s.end_secs,
                    "is_user": s.is_user,
                })
            })
            .collect();

        items.push(serde_json::json!({
            "id": c.id,
            "title": c.title,
            "started_at": c.started_at,
            "ended_at": c.ended_at,
            "duration_secs": c.duration_secs,
            "speaker_count": c.speaker_count,
            "status": c.status,
            "source": c.source,
            "segments": segs,
        }));
    }
    export["conversations"] = serde_json::Value::Array(items);

    let json = serde_json::to_string_pretty(&export).map_err(|e| e.to_string())?;
    let path = export_path(
        destination,
        format!("omi-export-conversations-{}.json", timestamp()),
    )?;
    fs::write(&path, &json).map_err(|e| e.to_string())?;
    let size = json.len() as u64;
    Ok((path.display().to_string(), size))
}

/// Export all conversations to Markdown. Returns file path and size.
pub fn export_conversations_markdown(
    memory: &MemoryDb,
    destination: Option<&str>,
) -> Result<(String, u64), String> {
    let convos = memory.list_conversations(9999).map_err(|e| e.to_string())?;
    let mut md = String::new();
    md.push_str(&format!(
        "# Omi Conversations Export\n\nExported: {}\n\n---\n\n",
        chrono::Utc::now().to_rfc3339()
    ));

    for c in &convos {
        md.push_str(&format!("## {}\n\n", c.title));
        md.push_str(&format!("- **Date:** {}\n", c.started_at));
        md.push_str(&format!("- **Duration:** {}s\n", c.duration_secs));
        md.push_str(&format!("- **Speakers:** {}\n", c.speaker_count));
        md.push_str(&format!("- **Source:** {}\n\n", c.source));

        let segments = memory.get_conversation_segments(&c.id).unwrap_or_default();
        for s in &segments {
            let speaker = s
                .speaker_label
                .clone()
                .unwrap_or_else(|| format!("Speaker {}", s.speaker_index));
            let time = format!("[{:.1}s]", s.start_secs);
            md.push_str(&format!("**{}** {}: {}\n\n", time, speaker, s.text));
        }
        md.push_str("---\n\n");
    }

    let path = export_path(
        destination,
        format!("omi-export-conversations-{}.md", timestamp()),
    )?;
    fs::write(&path, &md).map_err(|e| e.to_string())?;
    let size = md.len() as u64;
    Ok((path.display().to_string(), size))
}

/// Export memory graph nodes to JSON. Returns file path and size.
pub fn export_memory_graph_json(
    memory: &MemoryDb,
    destination: Option<&str>,
) -> Result<(String, u64), String> {
    let (nodes, edges) = memory.graph().map_err(|e| e.to_string())?;
    let stats = memory.brain_stats().unwrap_or((0, 0, 0));

    let export = serde_json::json!({
        "exported_at": chrono::Utc::now().to_rfc3339(),
        "version": 1,
        "stats": {
            "nodes": nodes.len(),
            "edges": edges.len(),
            "tags": stats.2,
        },
        "nodes": nodes.iter().map(|n| serde_json::json!({
            "id": n.id,
            "label": n.label,
            "type": n.node_type,
        })).collect::<Vec<_>>(),
        "edges": edges.iter().map(|e| serde_json::json!({
            "source": e.source,
            "target": e.target,
            "label": e.label,
        })).collect::<Vec<_>>(),
    });

    let json = serde_json::to_string_pretty(&export).map_err(|e| e.to_string())?;
    let path = export_path(
        destination,
        format!("omi-export-memory-graph-{}.json", timestamp()),
    )?;
    fs::write(&path, &json).map_err(|e| e.to_string())?;
    let size = json.len() as u64;
    Ok((path.display().to_string(), size))
}

/// Unified export view for json/md/csv formats. Returns (path, size_bytes).
pub fn export_view(format: &str, memory: &MemoryDb) -> Result<(String, u64), String> {
    match format {
        "json" => export_conversations_json(memory, None, None),
        "markdown" => export_conversations_markdown(memory, None),
        "csv" => export_insights_csv(memory, None),
        _ => Err(format!("Unknown export format: {}", format)),
    }
}

/// Export insights to CSV. Returns file path and size.
pub fn export_insights_csv(
    memory: &MemoryDb,
    destination: Option<&str>,
) -> Result<(String, u64), String> {
    let insights = memory
        .list_insights(true, 9999)
        .map_err(|e| e.to_string())?;

    let mut csv = String::from(
        "id,text,headline,category,source_app,confidence,created_at,is_read,is_dismissed\n",
    );
    for i in &insights {
        let text = i.insight_text.replace('"', "\"\"");
        let headline = i.headline.as_deref().unwrap_or("").replace('"', "\"\"");
        csv.push_str(&format!(
            "\"{}\",\"{}\",\"{}\",\"{}\",\"{}\",{},\"{}\",{},{}\n",
            i.id,
            text,
            headline,
            i.category,
            i.source_app,
            i.confidence,
            i.created_at,
            i.is_read as u8,
            i.is_dismissed as u8,
        ));
    }

    let path = export_path(
        destination,
        format!("omi-export-insights-{}.csv", timestamp()),
    )?;
    fs::write(&path, &csv).map_err(|e| e.to_string())?;
    let size = csv.len() as u64;
    Ok((path.display().to_string(), size))
}

#[cfg(test)]
mod tests {
    use super::export_path;

    fn test_home() -> std::path::PathBuf {
        std::env::var_os("HOME")
            .or_else(|| std::env::var_os("USERPROFILE"))
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|| std::path::PathBuf::from("/Users/test"))
    }

    #[test]
    fn uses_the_selected_absolute_export_path() {
        let home = test_home();
        let dest = home.join("Documents/omi.json");
        assert_eq!(
            export_path(Some(dest.to_str().unwrap()), "fallback.json".into()).unwrap(),
            dest
        );
    }

    #[test]
    fn rejects_relative_export_paths() {
        assert_eq!(
            export_path(Some("omi.json"), "fallback.json".into()).unwrap_err(),
            "Export destination must be an absolute path"
        );
    }

    #[test]
    fn rejects_paths_outside_allowed_roots() {
        assert_eq!(
            export_path(Some("/tmp/omi.json"), "fallback.json".into()).unwrap_err(),
            "Export destination must be inside the home, Desktop, Documents, or Downloads directory"
        );
    }

    #[test]
    fn rejects_parent_dir_components() {
        let home = test_home();
        let dest = home.join("Documents/../secret.json");
        assert_eq!(
            export_path(Some(dest.to_str().unwrap()), "fallback.json".into()).unwrap_err(),
            "Export destination cannot contain '..' components"
        );
    }

    #[test]
    fn accepts_file_uri_export_paths() {
        let home = test_home();
        let dest = home.join("Desktop/omi export.json");
        let uri = format!("file://{}", dest.to_str().unwrap().replace(' ', "%20"));
        assert_eq!(
            export_path(Some(&uri), "fallback.json".into()).unwrap(),
            dest
        );
    }

    #[cfg(unix)]
    #[test]
    fn rejects_symlinked_export_paths() {
        use std::os::unix::fs::symlink;
        let home = test_home();
        let temp = tempfile::tempdir_in(&home).expect("temp dir in home");
        let link = temp.path().join("escape");
        symlink("/tmp", &link).expect("create symlink");
        let dest = link.join("omi.json");
        assert_eq!(
            export_path(Some(dest.to_str().unwrap()), "fallback.json".into()).unwrap_err(),
            "Export destination cannot contain symbolic links"
        );
    }
}
