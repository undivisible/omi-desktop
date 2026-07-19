//! LLM-based knowledge graph extraction from conversation text.
//! Ports upstream Omi's `extract_knowledge_from_memory()` pattern to Rust:
//! sends conversation text to the configured LLM with a structured prompt,
//! parses JSON entities + relationships, and upserts into gbrain.

use super::*;
use crate::backend_bridge::{self, ChatMsg, ChatRequest};
use crate::memory::structs::slugify;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExtractedEntity {
    pub label: String,
    #[serde(alias = "node_type")]
    pub entity_type: String,
    pub aliases: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExtractedRelationship {
    #[serde(alias = "source_label")]
    pub source: String,
    #[serde(alias = "target_label")]
    pub target: String,
    pub label: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExtractionResult {
    #[serde(alias = "nodes")]
    pub entities: Vec<ExtractedEntity>,
    #[serde(alias = "edges")]
    pub relationships: Vec<ExtractedRelationship>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExtractionReport {
    pub entities_added: usize,
    pub relationships_added: usize,
    pub skipped: usize,
}

const EXTRACTION_PROMPT: &str = r#"You are a knowledge graph extractor. Analyze the conversation and extract entities and relationships.

Return ONLY valid JSON in this exact format:
{"nodes":[{"label":"Entity Name","node_type":"person|place|organization|thing|concept","aliases":["alt name"]}],"edges":[{"source_label":"Entity A","target_label":"Entity B","label":"works_at|knows|uses|built_with|part_of|member_of|speaks|prefers|related_to|created|manages"}]}

Rules:
- Extract only concrete, factual entities mentioned in the conversation.
- Use entity_type from: person, place, organization, thing, concept.
- Use person for people, place for locations, organization for companies and groups, thing for concrete objects and named tools, and concept for abstract ideas, events, and initiatives.
- Use relationship labels that are active verbs or prepositions: works_at, knows, uses, built_with, part_of, member_of, speaks, prefers, created, manages, related_to.
- Source and target in relationships must match entity labels exactly.
- Reuse an existing entity label exactly when it identifies the same thing, and connect new facts to existing entities when the conversation supports it.
- Skip generic entities (the user, the assistant, today, now).
- If no entities are found, return {"nodes":[],"edges":[]}.
- Keep it concise: maximum 8 entities and 12 relationships per extraction."#;

const MAX_CONVERSATION_CHARS: usize = 4000;
const MAX_EXTRACTION_JSON_LEN: usize = 100_000;
const MAX_EXTRACTION_ENTITIES: usize = 32;
const MAX_EXTRACTION_RELATIONSHIPS: usize = 48;

fn validate_extraction_schema(result: &ExtractionResult) -> bool {
    if result.entities.len() > MAX_EXTRACTION_ENTITIES
        || result.relationships.len() > MAX_EXTRACTION_RELATIONSHIPS
    {
        return false;
    }
    result.entities.iter().all(|e| {
        !e.label.trim().is_empty()
            && !e.entity_type.trim().is_empty()
            && e.label.len() <= 256
            && e.entity_type.len() <= 64
    }) && result.relationships.iter().all(|r| {
        !r.source.trim().is_empty()
            && !r.target.trim().is_empty()
            && !r.label.trim().is_empty()
            && r.source.len() <= 256
            && r.target.len() <= 256
            && r.label.len() <= 128
    })
}

fn map_entity_type(raw: &str) -> &'static str {
    match raw.trim().to_lowercase().as_str() {
        "person" | "agent" | "user" => "person",
        "place" | "location" => "place",
        "organization" | "org" | "company" => "organization",
        "thing" | "document" | "file" | "technology" | "tech" | "tool" | "framework" => "thing",
        "project" | "memory" | "feature" | "email" | "task" | "conversation" | "concept" => {
            "concept"
        }
        _ => "concept",
    }
}

impl MemoryDb {
    /// Extract entities and relationships from conversation text using an LLM
    /// and upsert them into the gbrain knowledge graph.
    pub async fn extract_knowledge_from_text(
        &self,
        text: &str,
        _provider: &str,
        api_key: &str,
        endpoint: Option<&str>,
        model: &str,
    ) -> Result<ExtractionReport, String> {
        let trimmed = text.trim();
        if trimmed.is_empty() || trimmed.len() < 20 {
            return Ok(ExtractionReport {
                entities_added: 0,
                relationships_added: 0,
                skipped: 1,
            });
        }

        let conversation = if trimmed.len() > MAX_CONVERSATION_CHARS {
            &trimmed[..MAX_CONVERSATION_CHARS]
        } else {
            trimmed
        };

        let existing_labels = self.recent_node_labels(40).unwrap_or_default();

        let existing_ctx = if existing_labels.is_empty() {
            String::from("No existing entities.")
        } else {
            format!(
                "Existing entities in the graph: {}",
                existing_labels.join(", ")
            )
        };

        let user_msg = format!(
            "{EXTRACTION_PROMPT}\n\nExisting context: {existing_ctx}\n\nConversation:\n{conversation}"
        );

        let messages = vec![ChatMsg {
            role: "user".into(),
            text: user_msg,
        }];

        let req = ChatRequest {
            messages,
            model: model.to_string(),
            api_key: api_key.to_string(),
            endpoint: endpoint.map(str::to_string),
            xai_oauth: false,
            xai_session: String::new(),
        };

        let response = backend_bridge::chat_completion(req)
            .await
            .map_err(|e| format!("extraction LLM call failed: {e}"))?;

        let extraction = parse_extraction_response(&response.content).unwrap_or(ExtractionResult {
            entities: vec![],
            relationships: vec![],
        });

        Ok(self.apply_extraction(extraction))
    }

    /// Apply an extraction result to the gbrain graph, upserting nodes and edges.
    pub fn apply_extraction(&self, extraction: ExtractionResult) -> ExtractionReport {
        let mut entities_added = 0usize;
        let mut relationships_added = 0usize;

        let existing_nodes = self
            .list_nodes(None, None)
            .unwrap_or_default()
            .into_iter()
            .map(|node| (node.label.to_lowercase(), (node.id, node.node_type)))
            .collect::<std::collections::HashMap<_, _>>();
        let label_to_slug: std::collections::HashMap<String, String> = extraction
            .entities
            .iter()
            .map(|e| {
                let label = e.label.to_lowercase();
                let slug = existing_nodes
                    .get(&label)
                    .map(|(id, _)| id.clone())
                    .unwrap_or_else(|| slugify(&e.label));
                (label, slug)
            })
            .collect();
        let mut slug_to_type: std::collections::HashMap<String, String> = existing_nodes
            .values()
            .map(|(id, node_type)| (id.clone(), node_type.clone()))
            .collect();

        for entity in &extraction.entities {
            let slug = label_to_slug
                .get(&entity.label.to_lowercase())
                .cloned()
                .unwrap_or_else(|| slugify(&entity.label));
            if slug.is_empty() || slug == "user" || slug == "omi" {
                continue;
            }
            let node_type = slug_to_type
                .entry(slug.clone())
                .or_insert_with(|| map_entity_type(&entity.entity_type).to_string())
                .clone();
            let node = MemoryNode {
                id: slug.clone(),
                label: entity.label.clone(),
                node_type,
                created_at: String::new(),
            };
            if self.upsert_node(&node).is_ok() {
                entities_added += 1;
            }
            // Link entity to user
            let _ = self.upsert_edge(&MemoryEdge {
                source: "user".into(),
                target: slug,
                label: "mentions".into(),
                confidence: 1.0,
                created_at: String::new(),
                origin: String::from("extraction"),
            });
        }

        for rel in &extraction.relationships {
            let source_slug = label_to_slug
                .get(&rel.source.to_lowercase())
                .cloned()
                .or_else(|| {
                    existing_nodes
                        .get(&rel.source.to_lowercase())
                        .map(|(id, _)| id.clone())
                })
                .unwrap_or_else(|| slugify(&rel.source));
            let target_slug = label_to_slug
                .get(&rel.target.to_lowercase())
                .cloned()
                .or_else(|| {
                    existing_nodes
                        .get(&rel.target.to_lowercase())
                        .map(|(id, _)| id.clone())
                })
                .unwrap_or_else(|| slugify(&rel.target));

            if source_slug.is_empty() || target_slug.is_empty() {
                continue;
            }
            // Ensure both nodes exist
            let source_type = slug_to_type
                .get(&source_slug)
                .cloned()
                .unwrap_or_else(|| "concept".to_string());
            let target_type = slug_to_type
                .get(&target_slug)
                .cloned()
                .unwrap_or_else(|| "concept".to_string());
            let _ = self.upsert_node(&MemoryNode {
                id: source_slug.clone(),
                label: rel.source.clone(),
                node_type: source_type,
                created_at: String::new(),
            });
            let _ = self.upsert_node(&MemoryNode {
                id: target_slug.clone(),
                label: rel.target.clone(),
                node_type: target_type,
                created_at: String::new(),
            });

            if self
                .upsert_edge(&MemoryEdge {
                    source: source_slug,
                    target: target_slug,
                    label: rel.label.clone(),
                    confidence: 1.0,
                    created_at: String::new(),
                    origin: String::from("extraction"),
                })
                .is_ok()
            {
                relationships_added += 1;
            }
        }

        ExtractionReport {
            entities_added,
            relationships_added,
            skipped: 0,
        }
    }

    /// Extract knowledge from a completed chat exchange.
    /// Called after the assistant response is persisted.
    pub async fn extract_from_chat_exchange(
        &self,
        user_message: &str,
        assistant_response: &str,
        provider: &str,
        api_key: &str,
        endpoint: Option<&str>,
        model: &str,
    ) -> Result<ExtractionReport, String> {
        let combined = format!("User: {user_message}\nAssistant: {assistant_response}");
        self.extract_knowledge_from_text(&combined, provider, api_key, endpoint, model)
            .await
    }

    /// Extract knowledge from a finalized conversation transcript.
    pub async fn extract_from_conversation(
        &self,
        segments: &[ConversationSegment],
        provider: &str,
        api_key: &str,
        endpoint: Option<&str>,
        model: &str,
    ) -> Result<ExtractionReport, String> {
        let transcript: String = segments
            .iter()
            .map(|seg| {
                let speaker = seg.speaker_label.as_deref().unwrap_or(if seg.is_user {
                    "User"
                } else {
                    "Speaker"
                });
                format!("{speaker}: {}", seg.text)
            })
            .collect::<Vec<_>>()
            .join("\n");
        self.extract_knowledge_from_text(&transcript, provider, api_key, endpoint, model)
            .await
    }
}

fn parse_extraction_response(content: &str) -> Option<ExtractionResult> {
    let trimmed = content.trim();
    if trimmed.len() > MAX_EXTRACTION_JSON_LEN {
        return None;
    }

    // Try to find JSON in the response (LLMs sometimes wrap in markdown)
    let json_str = extract_json_block(trimmed)?;
    let parsed: ExtractionResult = serde_json::from_str(&json_str).ok()?;
    if !validate_extraction_schema(&parsed) {
        return None;
    }
    if parsed.entities.is_empty() && parsed.relationships.is_empty() {
        return None;
    }
    Some(parsed)
}

fn extract_json_block(text: &str) -> Option<String> {
    if text.len() > MAX_EXTRACTION_JSON_LEN {
        return None;
    }
    // Direct JSON parse
    if let Ok(parsed) = serde_json::from_str::<ExtractionResult>(text) {
        if validate_extraction_schema(&parsed) {
            return Some(text.to_string());
        }
    }
    // Find first { and last }
    let start = text.find('{')?;
    let end = text.rfind('}')?;
    if end > start {
        let candidate = &text[start..=end];
        if candidate.len() <= MAX_EXTRACTION_JSON_LEN {
            if let Ok(parsed) = serde_json::from_str::<ExtractionResult>(candidate) {
                if validate_extraction_schema(&parsed) {
                    return Some(candidate.to_string());
                }
            }
        }
    }
    // Try ```json block
    if let Some(code_start) = text.find("```json") {
        let after = &text[code_start + 7..];
        if let Some(code_end) = after.find("```") {
            let candidate = after[..code_end].trim();
            if candidate.len() <= MAX_EXTRACTION_JSON_LEN {
                if let Ok(parsed) = serde_json::from_str::<ExtractionResult>(candidate) {
                    if validate_extraction_schema(&parsed) {
                        return Some(candidate.to_string());
                    }
                }
            }
        }
    }
    // Try ``` block
    if let Some(code_start) = text.find("```") {
        let after = &text[code_start + 3..];
        if let Some(code_end) = after.find("```") {
            let candidate = after[..code_end].trim();
            if candidate.len() <= MAX_EXTRACTION_JSON_LEN {
                if let Ok(parsed) = serde_json::from_str::<ExtractionResult>(candidate) {
                    if validate_extraction_schema(&parsed) {
                        return Some(candidate.to_string());
                    }
                }
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_extraction_response_handles_plain_json() {
        let json = r#"{"entities":[{"label":"Acme Corp","entity_type":"organization","aliases":["Acme"]}],"relationships":[{"source":"Acme Corp","target":"John","label":"employs"}]}"#;
        let result = parse_extraction_response(json).unwrap();
        assert_eq!(result.entities.len(), 1);
        assert_eq!(result.entities[0].label, "Acme Corp");
        assert_eq!(result.relationships.len(), 1);
    }

    #[test]
    fn parse_extraction_response_handles_markdown_wrapped_json() {
        let content = "Here are the entities:\n```json\n{\"entities\":[{\"label\":\"Jane\",\"entity_type\":\"person\",\"aliases\":[]}],\"relationships\":[]}\n```\nDone.";
        let result = parse_extraction_response(content).unwrap();
        assert_eq!(result.entities.len(), 1);
        assert_eq!(result.entities[0].label, "Jane");
    }

    #[test]
    fn parse_extraction_response_handles_upstream_graph_schema() {
        let json = r#"{"nodes":[{"label":"Paris","node_type":"place","aliases":["City of Paris"]}],"edges":[{"source_label":"Ada","target_label":"Paris","label":"lives_in"}]}"#;
        let result = parse_extraction_response(json).unwrap();
        assert_eq!(result.entities[0].entity_type, "place");
        assert_eq!(result.relationships[0].source, "Ada");
        assert_eq!(result.relationships[0].target, "Paris");
    }

    #[test]
    fn parse_extraction_response_returns_none_for_empty_extraction() {
        let json = r#"{"entities":[],"relationships":[]}"#;
        assert!(parse_extraction_response(json).is_none());
    }

    #[test]
    fn parse_extraction_response_returns_none_for_invalid_json() {
        assert!(parse_extraction_response("not json at all").is_none());
        assert!(parse_extraction_response("").is_none());
    }

    #[test]
    fn apply_extraction_upserts_nodes_and_edges() {
        let dir = tempfile::TempDir::new().unwrap();
        let db = MemoryDb::open_at(dir.path().join("memory.db")).unwrap();
        let extraction = ExtractionResult {
            entities: vec![
                ExtractedEntity {
                    label: "Acme Corp".into(),
                    entity_type: "organization".into(),
                    aliases: vec!["Acme".into()],
                },
                ExtractedEntity {
                    label: "Jane Doe".into(),
                    entity_type: "person".into(),
                    aliases: vec![],
                },
            ],
            relationships: vec![ExtractedRelationship {
                source: "Jane Doe".into(),
                target: "Acme Corp".into(),
                label: "works_at".into(),
            }],
        };
        let report = db.apply_extraction(extraction);
        assert_eq!(report.entities_added, 2);
        assert_eq!(report.relationships_added, 1);

        let (nodes, edges) = db.graph().unwrap();
        assert!(nodes.iter().any(|n| n.label == "Acme Corp"));
        assert!(nodes.iter().any(|n| n.label == "Jane Doe"));
        let acme = nodes.iter().find(|n| n.label == "Acme Corp").unwrap();
        let jane = nodes.iter().find(|n| n.label == "Jane Doe").unwrap();
        assert_eq!(acme.node_type, "organization");
        assert_eq!(jane.node_type, "person");
        assert!(edges.iter().any(|e| {
            e.label == "works_at"
                && nodes
                    .iter()
                    .find(|n| n.id == e.source)
                    .is_some_and(|n| n.label == "Jane Doe")
                && nodes
                    .iter()
                    .find(|n| n.id == e.target)
                    .is_some_and(|n| n.label == "Acme Corp")
        }));
    }

    #[test]
    fn apply_extraction_skips_user_and_omi_entities() {
        let dir = tempfile::TempDir::new().unwrap();
        let db = MemoryDb::open_at(dir.path().join("memory.db")).unwrap();
        let extraction = ExtractionResult {
            entities: vec![ExtractedEntity {
                label: "User".into(),
                entity_type: "person".into(),
                aliases: vec![],
            }],
            relationships: vec![],
        };
        let report = db.apply_extraction(extraction);
        assert_eq!(report.entities_added, 0);
    }

    #[test]
    fn apply_extraction_creates_missing_relationship_nodes() {
        let dir = tempfile::TempDir::new().unwrap();
        let db = MemoryDb::open_at(dir.path().join("memory.db")).unwrap();
        let extraction = ExtractionResult {
            entities: vec![],
            relationships: vec![ExtractedRelationship {
                source: " standalone entity".into(),
                target: "other entity".into(),
                label: "related_to".into(),
            }],
        };
        let report = db.apply_extraction(extraction);
        assert_eq!(report.relationships_added, 1);
        let (nodes, _) = db.graph().unwrap();
        assert!(nodes.iter().any(|n| n.label.contains("standalone")));
    }

    #[test]
    fn apply_extraction_connects_to_existing_entities() {
        let dir = tempfile::TempDir::new().unwrap();
        let db = MemoryDb::open_at(dir.path().join("memory.db")).unwrap();
        db.upsert_node(&MemoryNode {
            id: "acme-id".into(),
            label: "Acme Corp".into(),
            node_type: "organization".into(),
            created_at: String::new(),
        })
        .unwrap();
        db.apply_extraction(ExtractionResult {
            entities: vec![
                ExtractedEntity {
                    label: "Jane Doe".into(),
                    entity_type: "person".into(),
                    aliases: vec![],
                },
                ExtractedEntity {
                    label: "Acme Corp".into(),
                    entity_type: "concept".into(),
                    aliases: vec![],
                },
            ],
            relationships: vec![ExtractedRelationship {
                source: "Jane Doe".into(),
                target: "Acme Corp".into(),
                label: "works_at".into(),
            }],
        });
        let (_, edges) = db.graph().unwrap();
        let (nodes, _) = db.graph().unwrap();
        assert_eq!(
            nodes
                .iter()
                .find(|node| node.id == "acme-id")
                .unwrap()
                .node_type,
            "organization"
        );
        assert!(edges.iter().any(|edge| {
            edge.source == "jane-doe" && edge.target == "acme-id" && edge.label == "works_at"
        }));
    }
}
