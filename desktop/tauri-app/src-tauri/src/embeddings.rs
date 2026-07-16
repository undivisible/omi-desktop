use std::path::Path;

use fastembed::{EmbeddingModel, TextEmbedding, TextInitOptions};
use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;

use crate::memory::MemoryDb;
use crate::scan::workspace_documents;

const DOCUMENT_LIMIT: usize = 200;
const DOCUMENT_BYTES: usize = 12 * 1024;

#[derive(Clone)]
pub struct WorkspaceDocument {
    pub path: String,
    pub content: String,
}

#[derive(Serialize)]
pub struct SemanticIndexResult {
    pub indexed: usize,
    pub embedded: usize,
    pub fallback: bool,
    pub mode: String,
    pub status: String,
}

#[derive(Serialize)]
pub struct SemanticSearchHit {
    pub path: String,
    pub snippet: String,
    pub score: f32,
}

pub fn workspace_context(memory: &MemoryDb, query: &str, limit: usize) -> String {
    let Ok(conn) = memory.conn() else {
        return String::new();
    };
    let hits = if is_self_query(query) {
        let Ok(mut statement) = conn.prepare("SELECT path, content FROM workspace_files") else {
            return String::new();
        };
        let Ok(rows) = statement.query_map([], |row| {
            Ok(SemanticSearchHit {
                path: row.get(0)?,
                snippet: row.get::<_, String>(1)?.chars().take(900).collect(),
                score: 0.0,
            })
        }) else {
            return String::new();
        };
        let mut hits = rows
            .filter_map(Result::ok)
            .filter(|hit| document_is_indexable(Path::new(&hit.path)))
            .collect::<Vec<_>>();
        hits.sort_by_key(|hit| workspace_file_priority(&hit.path));
        hits
    } else {
        lexical_search(&conn, query).unwrap_or_default()
    };
    hits.into_iter()
        .take(limit)
        .map(|hit| format!("Workspace file: {}\n{}", hit.path, hit.snippet))
        .collect::<Vec<_>>()
        .join("\n\n")
}

fn is_self_query(query: &str) -> bool {
    let query = query.to_lowercase();
    query.contains("about me") || query.contains("know about me") || query.contains("who am i")
}

fn workspace_file_priority(path: &str) -> usize {
    let path = path.to_lowercase();
    ["about", "profile", "bio", "goal", "idea", "note", "readme"]
        .iter()
        .position(|term| path.contains(term))
        .unwrap_or(7)
}

pub async fn index_workspace(
    memory: &MemoryDb,
    roots: Option<&[String]>,
    provider: &str,
    api_key: Option<&str>,
    endpoint: Option<&str>,
    model: Option<&str>,
) -> Result<SemanticIndexResult, String> {
    let documents = workspace_documents(roots, DOCUMENT_LIMIT, DOCUMENT_BYTES);
    let texts: Vec<String> = documents
        .iter()
        .map(|document| document.content.clone())
        .collect();
    let cloud = if let Some(api_key) = api_key.filter(|key| !key.trim().is_empty()) {
        embed(provider, api_key, endpoint, model, texts.clone())
            .await
            .ok()
            .filter(|vectors| vectors.len() == documents.len())
    } else {
        None
    };
    match cloud {
        Some(vectors) => {
            let mut conn = memory.conn()?;
            write_index(
                &mut conn,
                &documents,
                Some(&vectors),
                Some(&cloud_profile(provider, endpoint, model)),
            )?;
            Ok(SemanticIndexResult {
                indexed: documents.len(),
                embedded: vectors.len(),
                fallback: false,
                mode: "cloud".into(),
                status: format!("Embedded {} files with {provider}", vectors.len()),
            })
        }
        None => match embed_local(texts).await {
            Ok(vectors) if vectors.len() == documents.len() => {
                let mut conn = memory.conn()?;
                write_index(
                    &mut conn,
                    &documents,
                    Some(&vectors),
                    Some(&local_profile()),
                )?;
                Ok(SemanticIndexResult {
                    indexed: documents.len(),
                    embedded: vectors.len(),
                    fallback: false,
                    mode: "local".into(),
                    status: format!("Embedded {} files locally", vectors.len()),
                })
            }
            Ok(_) | Err(_) => {
                let mut conn = memory.conn()?;
                write_index(&mut conn, &documents, None, None)?;
                Ok(SemanticIndexResult {
                    indexed: documents.len(),
                    embedded: 0,
                    fallback: true,
                    mode: "keyword".into(),
                    status: format!("Indexed {} files for keyword search", documents.len()),
                })
            }
        },
    }
}

pub async fn search_workspace(
    memory: &MemoryDb,
    query: &str,
    provider: &str,
    api_key: Option<&str>,
    endpoint: Option<&str>,
    model: Option<&str>,
) -> Result<Vec<SemanticSearchHit>, String> {
    let query = query.trim();
    if query.is_empty() {
        return Ok(Vec::new());
    }
    if let Some(api_key) = api_key.filter(|key| !key.trim().is_empty()) {
        if let Ok(mut vectors) = embed(provider, api_key, endpoint, model, vec![query.into()]).await
        {
            if let Some(vector) = vectors.pop() {
                let conn = memory.conn()?;
                let hits =
                    vector_search(&conn, &vector, &cloud_profile(provider, endpoint, model))?;
                if !hits.is_empty() {
                    return Ok(hits);
                }
            }
        }
    }
    if let Ok(mut vectors) = embed_local(vec![query.into()]).await {
        if let Some(vector) = vectors.pop() {
            let conn = memory.conn()?;
            let hits = vector_search(&conn, &vector, &local_profile())?;
            if !hits.is_empty() {
                return Ok(hits);
            }
        }
    }
    let conn = memory.conn()?;
    lexical_search(&conn, query)
}

async fn embed_local(texts: Vec<String>) -> Result<Vec<Vec<f32>>, String> {
    tokio::task::spawn_blocking(move || {
        let cpu_count = std::thread::available_parallelism()
            .map(|count| count.get())
            .unwrap_or(1);
        let options = TextInitOptions::new(local_model_for_cpus(cpu_count))
            .with_intra_threads(cpu_count.clamp(1, 4))
            .with_show_download_progress(false);
        let mut model = TextEmbedding::try_new(options).map_err(|error| error.to_string())?;
        model
            .embed(texts, Some(32))
            .map_err(|error| error.to_string())
    })
    .await
    .map_err(|error| error.to_string())?
}

fn local_model_for_cpus(cpu_count: usize) -> EmbeddingModel {
    if cpu_count <= 4 {
        EmbeddingModel::AllMiniLML6V2Q
    } else {
        EmbeddingModel::AllMiniLML6V2
    }
}

fn write_index(
    conn: &mut Connection,
    documents: &[WorkspaceDocument],
    vectors: Option<&[Vec<f32>]>,
    profile: Option<&str>,
) -> Result<(), String> {
    let transaction = conn.transaction().map_err(|error| error.to_string())?;
    transaction.execute_batch(
        "CREATE TABLE IF NOT EXISTS workspace_files (
            path TEXT PRIMARY KEY,
            content TEXT NOT NULL,
            embedding TEXT,
            updated_at TEXT NOT NULL DEFAULT (datetime('now'))
        );
        CREATE VIRTUAL TABLE IF NOT EXISTS workspace_files_fts USING fts5(path, content, tokenize='porter unicode61');
        CREATE TABLE IF NOT EXISTS workspace_index_profile (id INTEGER PRIMARY KEY CHECK(id = 1), profile TEXT NOT NULL, dimension INTEGER NOT NULL);
        DELETE FROM workspace_files;
        DELETE FROM workspace_files_fts;
        DELETE FROM workspace_index_profile;",
    )
    .map_err(|error| error.to_string())?;
    {
        let mut insert = transaction
            .prepare("INSERT INTO workspace_files (path, content) VALUES (?1, ?2)")
            .map_err(|error| error.to_string())?;
        let mut fts = transaction
            .prepare("INSERT INTO workspace_files_fts (path, content) VALUES (?1, ?2)")
            .map_err(|error| error.to_string())?;
        for document in documents {
            insert
                .execute(params![document.path, document.content])
                .map_err(|error| error.to_string())?;
            fts.execute(params![document.path, document.content])
                .map_err(|error| error.to_string())?;
        }
    }
    if let (Some(vectors), Some(profile)) = (vectors, profile) {
        {
            let mut update = transaction
                .prepare("UPDATE workspace_files SET embedding = ?1, updated_at = datetime('now') WHERE path = ?2")
                .map_err(|error| error.to_string())?;
            for (document, vector) in documents.iter().zip(vectors) {
                update
                    .execute(params![
                        serde_json::to_string(vector).unwrap_or_default(),
                        document.path
                    ])
                    .map_err(|error| error.to_string())?;
            }
        }
        transaction
            .execute(
                "INSERT INTO workspace_index_profile (id, profile, dimension) VALUES (1, ?1, ?2)",
                params![profile, vectors.first().map_or(0, Vec::len)],
            )
            .map_err(|error| error.to_string())?;
    }
    transaction.commit().map_err(|error| error.to_string())
}

fn lexical_search(conn: &Connection, query: &str) -> Result<Vec<SemanticSearchHit>, String> {
    let terms = query
        .split_whitespace()
        .filter(|term| term.chars().any(char::is_alphanumeric))
        .map(|term| format!("\"{}\"", term.replace('"', "")))
        .collect::<Vec<_>>()
        .join(" AND ");
    if terms.is_empty() {
        return Ok(Vec::new());
    }
    let mut statement = conn
        .prepare("SELECT path, snippet(workspace_files_fts, 1, '', '', '…', 20), bm25(workspace_files_fts) FROM workspace_files_fts WHERE workspace_files_fts MATCH ?1 ORDER BY bm25(workspace_files_fts) LIMIT 8")
        .map_err(|error| error.to_string())?;
    let rows = statement
        .query_map([terms], |row| {
            Ok(SemanticSearchHit {
                path: row.get(0)?,
                snippet: row.get(1)?,
                score: -row.get::<_, f32>(2)?,
            })
        })
        .map_err(|error| error.to_string())?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| error.to_string())?;
    Ok(rows)
}

fn vector_search(
    conn: &Connection,
    query: &[f32],
    profile: &str,
) -> Result<Vec<SemanticSearchHit>, String> {
    let stored_profile = conn
        .query_row(
            "SELECT profile FROM workspace_index_profile WHERE id = 1",
            [],
            |row| row.get::<_, String>(0),
        )
        .optional()
        .map_err(|error| error.to_string())?;
    if stored_profile.as_deref() != Some(profile) {
        return Ok(Vec::new());
    }
    let mut statement = conn
        .prepare("SELECT path, content, embedding FROM workspace_files WHERE embedding IS NOT NULL")
        .map_err(|error| error.to_string())?;
    let mut hits = statement
        .query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
            ))
        })
        .map_err(|error| error.to_string())?
        .filter_map(Result::ok)
        .filter_map(|(path, content, vector)| {
            serde_json::from_str::<Vec<f32>>(&vector)
                .ok()
                .and_then(|vector| cosine(query, &vector).map(|score| (path, content, score)))
        })
        .map(|(path, content, score)| SemanticSearchHit {
            path,
            snippet: content.chars().take(280).collect(),
            score,
        })
        .collect::<Vec<_>>();
    hits.sort_by(|left, right| right.score.total_cmp(&left.score));
    hits.truncate(8);
    Ok(hits)
}

fn cloud_profile(provider: &str, endpoint: Option<&str>, model: Option<&str>) -> String {
    format!(
        "cloud:{provider}:{}:{}",
        endpoint.unwrap_or_default(),
        model.unwrap_or_default()
    )
}

fn local_profile() -> String {
    format!(
        "local:{:?}",
        local_model_for_cpus(
            std::thread::available_parallelism()
                .map(|count| count.get())
                .unwrap_or(1)
        )
    )
}

fn cosine(left: &[f32], right: &[f32]) -> Option<f32> {
    if left.len() != right.len() || left.is_empty() {
        return None;
    }
    let (dot, left_len, right_len) = left
        .iter()
        .zip(right)
        .fold((0.0, 0.0, 0.0), |(dot, left_len, right_len), (a, b)| {
            (dot + a * b, left_len + a * a, right_len + b * b)
        });
    (left_len > 0.0 && right_len > 0.0).then(|| dot / (left_len.sqrt() * right_len.sqrt()))
}

async fn embed(
    provider: &str,
    api_key: &str,
    endpoint: Option<&str>,
    model: Option<&str>,
    texts: Vec<String>,
) -> Result<Vec<Vec<f32>>, String> {
    if texts.is_empty() {
        return Ok(Vec::new());
    }
    let (url, body, gemini) = embedding_request(provider, endpoint, model, texts)?;
    let request = reqwest::Client::new()
        .post(url)
        .timeout(std::time::Duration::from_secs(30));
    let response = if gemini {
        request.header("x-goog-api-key", api_key)
    } else {
        request.bearer_auth(api_key)
    }
    .json(&body)
    .send()
    .await
    .map_err(|error| error.to_string())?;
    if !response.status().is_success() {
        return Err(format!("embedding provider returned {}", response.status()));
    }
    embedding_vectors(
        &response
            .json::<serde_json::Value>()
            .await
            .map_err(|error| error.to_string())?,
        gemini,
    )
}

fn embedding_request(
    provider: &str,
    endpoint: Option<&str>,
    model: Option<&str>,
    texts: Vec<String>,
) -> Result<(String, serde_json::Value, bool), String> {
    let gemini = provider == "gemini"
        || endpoint.is_some_and(|value| value.contains("generativelanguage.googleapis.com"));
    let model = model
        .filter(|value| !value.trim().is_empty())
        .unwrap_or(if gemini {
            "gemini-embedding-2-preview"
        } else {
            "text-embedding-3-small"
        });
    let base = endpoint
        .filter(|value| !value.trim().is_empty())
        .unwrap_or(if gemini {
            "https://generativelanguage.googleapis.com/v1beta"
        } else {
            "https://api.openai.com/v1"
        });
    if !(base.starts_with("https://") || base.starts_with("http://")) {
        return Err("Provider endpoint must start with http:// or https://".into());
    }
    if gemini {
        return Ok((
            format!(
                "{}/models/{}:batchEmbedContents",
                base.trim_end_matches('/'),
                model.trim_start_matches("models/")
            ),
            serde_json::json!({ "requests": texts.into_iter().map(|text| serde_json::json!({ "model": format!("models/{}", model.trim_start_matches("models/")), "content": { "parts": [{ "text": text }] }, "taskType": "RETRIEVAL_DOCUMENT" })).collect::<Vec<_>>() }),
            true,
        ));
    }
    Ok((
        format!("{}/embeddings", base.trim_end_matches('/')),
        serde_json::json!({ "model": model, "input": texts }),
        false,
    ))
}

fn embedding_vectors(value: &serde_json::Value, gemini: bool) -> Result<Vec<Vec<f32>>, String> {
    let rows = if gemini {
        value["embeddings"].as_array()
    } else {
        value["data"].as_array()
    }
    .ok_or_else(|| "embedding response did not include vectors".to_string())?;
    rows.iter()
        .map(|row| {
            let vector = if gemini {
                row["values"].as_array()
            } else {
                row["embedding"].as_array()
            }
            .ok_or_else(|| "embedding vector missing values".to_string())?;
            vector
                .iter()
                .map(|value| {
                    value
                        .as_f64()
                        .map(|value| value as f32)
                        .ok_or_else(|| "embedding vector is invalid".to_string())
                })
                .collect()
        })
        .collect()
}

pub fn document_is_indexable(path: &Path) -> bool {
    let filename = path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("")
        .to_lowercase();
    ![
        "secret",
        "token",
        "credential",
        "recovery",
        "private_key",
        "apikey",
        "api-key",
    ]
    .iter()
    .any(|term| filename.contains(term))
        && matches!(
            path.extension()
                .and_then(|extension| extension.to_str())
                .map(str::to_lowercase)
                .as_deref(),
            Some("md" | "markdown" | "txt" | "org" | "rst" | "pdf")
        )
}

pub fn read_indexable_content(path: &Path) -> Result<String, String> {
    match path.extension().and_then(|extension| extension.to_str()) {
        Some("pdf") => pdf_extract::extract_text(path).map_err(|error| error.to_string()),
        _ => std::fs::read_to_string(path).map_err(|error| error.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::{
        cosine, document_is_indexable, embedding_request, embedding_vectors, lexical_search,
        local_model_for_cpus, vector_search, write_index, WorkspaceDocument,
    };
    use serde_json::json;
    use std::path::Path;

    #[test]
    fn builds_gemini_embedding_requests_from_the_selected_provider() {
        let (url, body, gemini) =
            embedding_request("gemini", None, None, vec!["hello".into()]).unwrap();
        assert!(gemini);
        assert!(url.ends_with("gemini-embedding-2-preview:batchEmbedContents"));
        assert_eq!(body["requests"][0]["content"]["parts"][0]["text"], "hello");
    }

    #[test]
    fn reads_openai_compatible_embedding_vectors() {
        assert_eq!(
            embedding_vectors(&json!({ "data": [{ "embedding": [0.5, 0.25] }] }), false).unwrap(),
            vec![vec![0.5, 0.25]]
        );
    }

    #[test]
    fn excludes_sensitive_documents_from_the_workspace_index() {
        assert!(document_is_indexable(Path::new("profile.md")));
        assert!(!document_is_indexable(Path::new("recovery-key.txt")));
    }

    #[test]
    fn ignores_vectors_with_different_dimensions() {
        assert_eq!(cosine(&[1.0], &[1.0, 0.0]), None);
    }

    #[test]
    fn indexes_and_searches_files_locally_without_vectors() {
        let mut conn = rusqlite::Connection::open_in_memory().unwrap();
        write_index(
            &mut conn,
            &[WorkspaceDocument {
                path: "/work/plan.md".into(),
                content: "Ship the workspace semantic index".into(),
            }],
            None,
            None,
        )
        .unwrap();
        let hits = lexical_search(&conn, "semantic index").unwrap();
        assert_eq!(hits[0].path, "/work/plan.md");
    }

    #[test]
    fn ignores_vectors_from_a_different_embedding_profile() {
        let mut conn = rusqlite::Connection::open_in_memory().unwrap();
        write_index(
            &mut conn,
            &[WorkspaceDocument {
                path: "/work/plan.md".into(),
                content: "Ship the workspace semantic index".into(),
            }],
            Some(&[vec![1.0, 0.0]]),
            Some("local:test"),
        )
        .unwrap();
        assert!(vector_search(&conn, &[1.0, 0.0], "cloud:test")
            .unwrap()
            .is_empty());
    }

    #[test]
    fn uses_a_smaller_local_model_on_low_core_devices() {
        assert_eq!(
            local_model_for_cpus(4),
            fastembed::EmbeddingModel::AllMiniLML6V2Q
        );
        assert_eq!(
            local_model_for_cpus(8),
            fastembed::EmbeddingModel::AllMiniLML6V2
        );
    }
}
