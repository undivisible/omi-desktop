use super::Conversation;
use rusqlite::{params, Connection};
use serde_json::{json, Map, Value};

const TITLE_TTL_MS: i64 = 120_000;

pub fn initialize(conn: &Connection) -> Result<(), String> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS conversation_sync_titles (
            conversation_id TEXT PRIMARY KEY,
            title TEXT NOT NULL,
            recorded_at_ms INTEGER NOT NULL
        );",
    )
    .map_err(|error| error.to_string())
}

pub fn record_title(
    conn: &Connection,
    conversation_id: &str,
    title: &str,
    recorded_at_ms: i64,
) -> Result<(), String> {
    conn.execute(
        "INSERT INTO conversation_sync_titles (conversation_id, title, recorded_at_ms)
         VALUES (?1, ?2, ?3)
         ON CONFLICT(conversation_id) DO UPDATE SET title = excluded.title, recorded_at_ms = excluded.recorded_at_ms",
        params![conversation_id, title, recorded_at_ms],
    )
    .map_err(|error| error.to_string())?;
    Ok(())
}

pub fn reconcile(
    conn: &Connection,
    server: &[Conversation],
    local: &[Conversation],
    now_ms: i64,
) -> Result<Vec<Conversation>, String> {
    let mut titles = std::collections::HashMap::new();
    let mut stmt = conn
        .prepare("SELECT conversation_id, title, recorded_at_ms FROM conversation_sync_titles")
        .map_err(|error| error.to_string())?;
    let rows = stmt
        .query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, i64>(2)?,
            ))
        })
        .map_err(|error| error.to_string())?;
    for row in rows {
        let (id, title, recorded_at_ms) = row.map_err(|error| error.to_string())?;
        if now_ms.saturating_sub(recorded_at_ms) > TITLE_TTL_MS {
            conn.execute(
                "DELETE FROM conversation_sync_titles WHERE conversation_id = ?1",
                params![id],
            )
            .map_err(|error| error.to_string())?;
        } else {
            titles.insert(id, title);
        }
    }

    let server_ids: std::collections::HashSet<_> = server
        .iter()
        .map(|conversation| conversation.id.as_str())
        .collect();
    let mut merged = Vec::with_capacity(server.len() + local.len());
    for conversation in server {
        let mut conversation = conversation.clone();
        if let Some(title) = titles.remove(&conversation.id) {
            if title == conversation.title {
                conn.execute(
                    "DELETE FROM conversation_sync_titles WHERE conversation_id = ?1",
                    params![conversation.id],
                )
                .map_err(|error| error.to_string())?;
            } else {
                conversation.title = title;
            }
        }
        merged.push(conversation);
    }
    merged.extend(
        local
            .iter()
            .filter(|conversation| {
                !server_ids.contains(conversation.id.as_str()) && conversation.status == "recording"
            })
            .cloned(),
    );
    Ok(merged)
}

fn backend_conversation(value: &Value) -> Option<Conversation> {
    let object = value.as_object()?;
    let id = object.get("id")?.as_str()?.to_string();
    let title = object
        .get("structured")?
        .as_object()?
        .get("title")?
        .as_str()?
        .to_string();
    let started_at = object
        .get("started_at")
        .or_else(|| object.get("created_at"))
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string();
    let ended_at = object
        .get("finished_at")
        .and_then(Value::as_str)
        .map(str::to_string);
    let status = object
        .get("status")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string();
    let source = object
        .get("source")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string();

    Some(Conversation {
        id,
        title,
        started_at,
        ended_at,
        duration_secs: 0,
        speaker_count: 0,
        status,
        source,
    })
}

pub fn recognizes_backend_response(response: &Value) -> bool {
    response.as_array().is_some_and(|server| {
        server
            .iter()
            .all(|value| backend_conversation(value).is_some())
    })
}

fn local_backend_conversation(conversation: &Conversation) -> Value {
    json!({
        "id": conversation.id,
        "created_at": conversation.started_at,
        "started_at": conversation.started_at,
        "finished_at": conversation.ended_at,
        "source": conversation.source,
        "structured": { "title": conversation.title },
        "status": conversation.status,
    })
}

pub fn reconcile_backend_response(
    conn: &Connection,
    response: Value,
    local: &[Conversation],
    now_ms: i64,
) -> Result<Value, String> {
    if !recognizes_backend_response(&response) {
        return Ok(response);
    }
    let Some(server) = response.as_array() else {
        return Ok(response);
    };
    let server_conversations = server
        .iter()
        .filter_map(backend_conversation)
        .collect::<Vec<_>>();
    let reconciled = reconcile(conn, &server_conversations, local, now_ms)?;
    let mut server_by_id = server
        .iter()
        .filter_map(|value| {
            value
                .get("id")
                .and_then(Value::as_str)
                .map(|id| (id, value))
        })
        .collect::<std::collections::HashMap<_, _>>();
    let values = reconciled
        .iter()
        .map(|conversation| {
            let Some(server) = server_by_id.remove(conversation.id.as_str()) else {
                return local_backend_conversation(conversation);
            };
            let mut value = server.clone();
            let Some(object) = value.as_object_mut() else {
                return server.clone();
            };
            let structured = object
                .entry("structured")
                .or_insert_with(|| Value::Object(Map::new()));
            let Some(structured) = structured.as_object_mut() else {
                return server.clone();
            };
            structured.insert(
                "title".to_string(),
                Value::String(conversation.title.clone()),
            );
            value
        })
        .collect();
    Ok(Value::Array(values))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn conversation(id: &str, title: &str, status: &str) -> Conversation {
        Conversation {
            id: id.into(),
            title: title.into(),
            started_at: "2026-01-01T00:00:00Z".into(),
            ended_at: None,
            duration_secs: 0,
            speaker_count: 1,
            status: status.into(),
            source: "capture".into(),
        }
    }

    #[test]
    fn preserves_pending_title_until_server_catches_up() {
        let conn = Connection::open_in_memory().unwrap();
        initialize(&conn).unwrap();
        record_title(&conn, "c1", "Local", 1_000).unwrap();
        let merged = reconcile(
            &conn,
            &[conversation("c1", "Server", "finalized")],
            &[],
            2_000,
        )
        .unwrap();
        assert_eq!(merged[0].title, "Local");
        let merged = reconcile(
            &conn,
            &[conversation("c1", "Local", "finalized")],
            &[],
            2_001,
        )
        .unwrap();
        assert_eq!(merged[0].title, "Local");
        let count: i64 = conn
            .query_row("SELECT COUNT(*) FROM conversation_sync_titles", [], |row| {
                row.get(0)
            })
            .unwrap();
        assert_eq!(count, 0);
    }

    #[test]
    fn expires_stale_title_and_keeps_only_active_local_rows() {
        let conn = Connection::open_in_memory().unwrap();
        initialize(&conn).unwrap();
        record_title(&conn, "c1", "Local", 1_000).unwrap();
        let local = [
            conversation("live", "Live", "recording"),
            conversation("stale", "Stale", "finalized"),
        ];
        let merged = reconcile(
            &conn,
            &[conversation("c1", "Server", "finalized")],
            &local,
            121_001,
        )
        .unwrap();
        assert_eq!(
            merged
                .iter()
                .map(|conversation| conversation.id.as_str())
                .collect::<Vec<_>>(),
            ["c1", "live"]
        );
        assert_eq!(merged[0].title, "Server");
    }

    #[test]
    fn reconciles_recognized_backend_rows_without_dropping_fields() {
        let conn = Connection::open_in_memory().unwrap();
        initialize(&conn).unwrap();
        record_title(&conn, "c1", "Local", 1_000).unwrap();
        let response = json!([{
            "id": "c1",
            "created_at": "2026-01-01T00:00:00Z",
            "source": "omi",
            "status": "completed",
            "structured": { "title": "Server", "overview": "Preserved" },
            "external_data": { "provider": "calendar" },
        }]);

        let reconciled = reconcile_backend_response(&conn, response, &[], 2_000).unwrap();

        assert_eq!(reconciled[0]["structured"]["title"], "Local");
        assert_eq!(reconciled[0]["structured"]["overview"], "Preserved");
        assert_eq!(reconciled[0]["external_data"]["provider"], "calendar");
    }

    #[test]
    fn leaves_unrecognized_backend_responses_unchanged() {
        let conn = Connection::open_in_memory().unwrap();
        initialize(&conn).unwrap();
        let response = json!({ "conversations": [{ "id": "c1" }] });

        let reconciled = reconcile_backend_response(&conn, response.clone(), &[], 2_000).unwrap();

        assert_eq!(reconciled, response);
    }

    #[test]
    fn recognizes_only_backend_conversation_arrays() {
        assert!(recognizes_backend_response(&json!([])));
        assert!(!recognizes_backend_response(
            &json!({ "conversations": [] })
        ));
    }

    #[test]
    fn appends_missing_local_recording_as_backend_compatible_row() {
        let conn = Connection::open_in_memory().unwrap();
        initialize(&conn).unwrap();
        let local = [conversation("live", "Live", "recording")];

        let reconciled = reconcile_backend_response(&conn, json!([]), &local, 2_000).unwrap();

        assert_eq!(reconciled[0]["id"], "live");
        assert_eq!(reconciled[0]["structured"]["title"], "Live");
    }
}
