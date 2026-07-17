use std::collections::HashSet;

use rusqlite::params;
use serde::Serialize;

use crate::backend_bridge::{self, ChatMsg, ChatRequest};
use crate::embeddings;

use super::{MemoryDb, MemoryEdge, MemoryNode};

#[derive(Serialize, Clone, Debug)]
pub struct MemorySource {
    pub id: String,
    pub title: String,
    pub source_type: String,
    pub source: String,
    pub body: String,
    pub score: f32,
}

#[derive(Serialize, Clone, Debug)]
pub struct AskMemoryResult {
    pub answer: String,
    pub sources: Vec<MemorySource>,
    pub model: String,
}

const MAX_SOURCE_CHARS: usize = 900;
const MAX_ANSWER_CONTEXT_CHARS: usize = 10_000;

fn fts_terms(query: &str) -> String {
    query
        .split_whitespace()
        .filter(|term| term.chars().any(|c| c.is_alphanumeric()))
        .map(|term| format!("\"{}\"", term.replace('"', "")))
        .collect::<Vec<_>>()
        .join(" AND ")
}

fn truncate(text: &str, limit: usize) -> String {
    if text.len() <= limit {
        text.to_string()
    } else {
        text.chars().take(limit).collect::<String>()
    }
}

impl MemoryDb {
    pub fn search_memory_sources(
        &self,
        query: &str,
        limit: usize,
    ) -> Result<Vec<MemorySource>, String> {
        let mut seen: HashSet<String> = HashSet::new();
        let mut sources: Vec<MemorySource> = Vec::new();

        let gbrain_hits = self.search_memories(query, limit * 2).unwrap_or_default();
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        for (slug, title, score) in gbrain_hits {
            if seen.contains(&slug) {
                continue;
            }
            let page = conn
                .query_row(
                    "SELECT page_type, source, body FROM pages WHERE tenant_id = 'default' AND slug = ?1 AND deleted = 0",
                    params![&slug],
                    |row| {
                        Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?, row.get::<_, String>(2)?))
                    },
                )
                .unwrap_or_else(|_| ("memory".to_string(), String::new(), String::new()));
            let source_type = if page.1 == "gmail" || slug.starts_with("gmail-") {
                "email"
            } else if slug.starts_with("project-item-") {
                "project"
            } else {
                page.0.as_str()
            };
            let body = if !page.2.trim().is_empty() {
                page.2
            } else {
                title.clone()
            };
            seen.insert(slug.clone());
            sources.push(MemorySource {
                id: slug,
                title,
                source_type: source_type.to_string(),
                source: page.1,
                body: truncate(&body, MAX_SOURCE_CHARS),
                score,
            });
        }
        drop(conn);

        let note_hits = self.search_notes(query, limit).unwrap_or_default();
        for hit in note_hits {
            let note = hit.note;
            if seen.contains(&note.path) {
                continue;
            }
            seen.insert(note.path.clone());
            sources.push(MemorySource {
                id: note.path,
                title: note.title,
                source_type: "note".to_string(),
                source: note.source,
                body: truncate(&note.summary, MAX_SOURCE_CHARS),
                score: hit.score,
            });
        }

        let conv_hits = self
            .search_conversations(query, None, limit)
            .unwrap_or_default();
        for conv in conv_hits {
            if seen.contains(&conv.id) {
                continue;
            }
            seen.insert(conv.id.clone());
            let body = conv.snippet.unwrap_or_else(|| conv.title.clone());
            sources.push(MemorySource {
                id: conv.id,
                title: conv.title,
                source_type: "conversation".to_string(),
                source: conv.source,
                body: truncate(&body, MAX_SOURCE_CHARS),
                score: conv.score.unwrap_or(0.0),
            });
        }

        let file_text = embeddings::workspace_context(self, query, limit);
        if !file_text.is_empty() {
            let mut current_id: Option<String> = None;
            for line in file_text.lines() {
                if let Some(path) = line.strip_prefix("Workspace file: ") {
                    current_id = Some(path.trim().to_string());
                } else if let Some(id) = current_id.as_ref() {
                    if !line.trim().is_empty() && !seen.contains(id) {
                        seen.insert(id.clone());
                        sources.push(MemorySource {
                            id: id.clone(),
                            title: std::path::Path::new(id)
                                .file_name()
                                .and_then(|n| n.to_str())
                                .unwrap_or(id)
                                .to_string(),
                            source_type: "file".to_string(),
                            source: "workspace".to_string(),
                            body: truncate(line, MAX_SOURCE_CHARS),
                            score: 0.0,
                        });
                    }
                    current_id = None;
                }
            }
        }

        sources.sort_by(|left, right| {
            right
                .score
                .partial_cmp(&left.score)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        sources.truncate(limit.max(1));
        Ok(sources)
    }

    pub fn local_emails(&self, query: &str, limit: usize) -> Result<Vec<MemorySource>, String> {
        let like = format!("%{}%", query.replace('%', "\\%").replace('_', "\\_"));
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let mut stmt = conn
            .prepare(
                "SELECT slug, title, body, source FROM pages
                 WHERE tenant_id = 'default' AND deleted = 0
                   AND (source = 'gmail' OR page_type = 'email')
                   AND (title LIKE ?1 ESCAPE '\\' OR body LIKE ?1 ESCAPE '\\')
                 ORDER BY updated_at DESC
                 LIMIT ?2",
            )
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map(params![&like, limit as i64], |row| {
                Ok(MemorySource {
                    id: row.get(0)?,
                    title: row.get(1)?,
                    source_type: "email".to_string(),
                    source: row.get::<_, String>(3)?,
                    body: truncate(&row.get::<_, String>(2)?, MAX_SOURCE_CHARS),
                    score: 1.0,
                })
            })
            .map_err(|e| e.to_string())?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?;
        Ok(rows)
    }

    pub fn workspace_file_sources(
        &self,
        query: &str,
        limit: usize,
    ) -> Result<Vec<MemorySource>, String> {
        let terms = fts_terms(query);
        if terms.is_empty() {
            return Ok(Vec::new());
        }
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let mut stmt = conn
            .prepare(
                "SELECT path, snippet(workspace_files_fts, 1, '', '', '…', 20), bm25(workspace_files_fts)
                 FROM workspace_files_fts
                 WHERE workspace_files_fts MATCH ?1
                 ORDER BY bm25(workspace_files_fts)
                 LIMIT ?2",
            )
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map(params![&terms, limit as i64], |row| {
                let path: String = row.get(0)?;
                let snippet: String = row.get(1)?;
                let score: f32 = -row.get::<_, f64>(2)? as f32;
                Ok(MemorySource {
                    id: path.clone(),
                    title: std::path::Path::new(&path)
                        .file_name()
                        .and_then(|n| n.to_str())
                        .unwrap_or(&path)
                        .to_string(),
                    source_type: "file".to_string(),
                    source: "workspace".to_string(),
                    body: truncate(&snippet, MAX_SOURCE_CHARS),
                    score,
                })
            })
            .map_err(|e| e.to_string())?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?;
        Ok(rows)
    }

    pub fn research_graph(
        &self,
        query: &str,
        limit: usize,
    ) -> Result<(Vec<MemoryNode>, Vec<MemoryEdge>), String> {
        let sources = self.search_memory_sources(query, limit.max(1))?;
        let mut node_ids: HashSet<String> = HashSet::new();
        let mut nodes: Vec<MemoryNode> = Vec::new();
        for source in sources {
            node_ids.insert(source.id.clone());
            nodes.push(MemoryNode {
                id: source.id,
                label: source.title,
                node_type: source.source_type,
                created_at: String::new(),
            });
        }

        for anchor in ["user", "omi"] {
            if node_ids.insert(anchor.to_string()) {
                let (label, node_type) = if anchor == "user" {
                    ("User Profile", "user")
                } else {
                    ("Omi Assistant", "agent")
                };
                nodes.push(MemoryNode {
                    id: anchor.to_string(),
                    label: label.to_string(),
                    node_type: node_type.to_string(),
                    created_at: String::new(),
                });
            }
        }

        let ids: Vec<&str> = node_ids.iter().map(|id| id.as_str()).collect();
        let relevant_edges = self.list_edges_for_nodes(&ids)?;
        let mut edges: Vec<MemoryEdge> = Vec::new();
        let mut edge_set: HashSet<(String, String, String)> = HashSet::new();
        for edge in relevant_edges {
            if node_ids.contains(&edge.source) && node_ids.contains(&edge.target) {
                let key = (edge.source.clone(), edge.target.clone(), edge.label.clone());
                if !edge_set.contains(&key) {
                    edge_set.insert(key);
                    edges.push(edge);
                }
            }
        }

        for node in &nodes {
            if node.id == "user" || node.id == "omi" {
                continue;
            }
            let relation = match node.node_type.as_str() {
                "note" => "wrote_note",
                "file" => "indexed_file",
                "email" => "received_email",
                "conversation" => "had_conversation",
                "project" => "related_project",
                _ => "related",
            };
            let key = ("user".to_string(), node.id.clone(), relation.to_string());
            if !edge_set.contains(&key) {
                edge_set.insert(key);
                edges.push(MemoryEdge {
                    source: "user".to_string(),
                    target: node.id.clone(),
                    label: relation.to_string(),
                    confidence: 1.0,
                    created_at: String::new(),
                    origin: String::from("research"),
                });
            }
        }

        Ok((nodes, edges))
    }
}

pub async fn ask_memory(
    memory: &MemoryDb,
    query: &str,
    model: &str,
    api_key: &str,
    endpoint: Option<&str>,
) -> Result<AskMemoryResult, String> {
    let query = query.trim();
    if query.is_empty() {
        return Err("Query is empty".to_string());
    }

    let sources = memory.search_memory_sources(query, 12)?;
    let mut context = String::from(
        "You are a helpful assistant with access to the user's local memory. \
         Use the provided sources to answer the question. \
         Cite sources using [source: id]. If no source matches, say so.\n\n",
    );
    for source in &sources {
        context.push_str(&format!(
            "[source: {}] {} ({} from {}):\n{}\n\n",
            source.id, source.title, source.source_type, source.source, source.body
        ));
    }
    if context.len() > MAX_ANSWER_CONTEXT_CHARS {
        context = truncate(&context, MAX_ANSWER_CONTEXT_CHARS);
    }

    let request = ChatRequest {
        messages: vec![
            ChatMsg {
                role: "system".to_string(),
                text: context,
            },
            ChatMsg {
                role: "user".to_string(),
                text: query.to_string(),
            },
        ],
        model: model.to_string(),
        api_key: api_key.to_string(),
        endpoint: endpoint.map(str::to_string),
        xai_oauth: false,
        xai_session: "memory-ask".to_string(),
    };

    let response = backend_bridge::chat_completion(request).await?;
    Ok(AskMemoryResult {
        answer: response.content,
        sources,
        model: response.model,
    })
}
