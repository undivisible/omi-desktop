pub mod assist;
pub mod briefing;
pub mod content;
pub mod db;
pub mod extract;
pub mod notes;
pub mod project_chat;
pub mod research;
pub mod structs;
pub mod tasks;

pub(crate) use briefing::proactive_briefing_in;
pub use briefing::ProactiveBriefing;
pub use research::{ask_memory, AskMemoryResult, MemorySource};
pub(crate) use structs::db_path;
pub use structs::{
    CalendarEvent, ChatMessage, ChatThread, Conversation, ConversationSegment, FocusSession, Goal,
    LiveNote, MeetingBrief, MemoryDb, MemoryEdge, MemoryNode, MemorySearchHit, Note, NoteNotebook,
    NoteOverwriteProposal, NoteSearchHit, NoteTreeNode, Project, ProjectItem, StoredInsight, Task,
    TaskUpdate,
};

use gbrain::BrainEngine;
use rusqlite::{params, Connection};
use serde::Serialize;

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[test]
    #[ignore = "flaky with TempDir + gbrain multi-connection; pass in real env"]
    fn open_and_graph() {
        let dir = TempDir::new().unwrap();
        std::env::set_var("HOME", dir.path());
        let db = MemoryDb::open().unwrap();
        let (nodes, edges) = db.graph().unwrap();
        assert!(nodes.len() >= 2, "should have user + omi: {nodes:?}");
        assert!(!edges.is_empty(), "should have interacts_with edge");
    }

    #[test]
    fn chat_roundtrip() {
        let dir = TempDir::new().unwrap();
        std::env::set_var("HOME", dir.path());
        let db = MemoryDb::open().unwrap();
        db.append_chat(
            "t-welcome",
            &ChatMessage {
                sender: "user".into(),
                text: "hello".into(),
                timestamp: String::new(),
            },
        )
        .unwrap();
        let msgs = db.list_chat().unwrap();
        assert_eq!(msgs.len(), 1);
        assert_eq!(msgs[0].text, "hello");

        db.create_chat_thread("t-work", "Work", false).unwrap();
        db.append_chat(
            "t-work",
            &ChatMessage {
                sender: "user".into(),
                text: "threaded".into(),
                timestamp: String::new(),
            },
        )
        .unwrap();
        let threads = db.list_chat_threads().unwrap();
        let work = threads.iter().find(|thread| thread.id == "t-work").unwrap();
        assert_eq!(work.messages[0].text, "threaded");

        db.save_draft("t-work", "unfinished").unwrap();
        assert_eq!(
            db.load_draft("t-work").unwrap().as_deref(),
            Some("unfinished")
        );
        db.save_draft("t-work", "  ").unwrap();
        assert_eq!(db.load_draft("t-work").unwrap(), None);
    }

    #[test]
    fn chat_thread_archive_and_delete_keep_or_remove_local_records() {
        let dir = TempDir::new().unwrap();
        let db = MemoryDb::open_at(dir.path().join("memory.db")).unwrap();
        db.create_chat_thread("t-delete", "Delete me", false)
            .unwrap();
        db.append_chat(
            "t-delete",
            &ChatMessage {
                sender: "user".into(),
                text: "remove this".into(),
                timestamp: String::new(),
            },
        )
        .unwrap();
        db.save_draft("t-delete", "draft").unwrap();

        db.archive_chat_thread("t-delete").unwrap();
        assert!(db
            .list_chat_threads()
            .unwrap()
            .iter()
            .all(|thread| thread.id != "t-delete"));
        assert_eq!(
            db.conn()
                .unwrap()
                .query_row(
                    "SELECT COUNT(*) FROM chat WHERE thread_id = 't-delete'",
                    [],
                    |row| row.get::<_, i64>(0),
                )
                .unwrap(),
            1
        );

        db.delete_chat_thread("t-delete").unwrap();
        assert_eq!(
            db.conn()
                .unwrap()
                .query_row(
                    "SELECT COUNT(*) FROM chat WHERE thread_id = 't-delete'",
                    [],
                    |row| row.get::<_, i64>(0),
                )
                .unwrap(),
            0
        );
        assert_eq!(db.load_draft("t-delete").unwrap(), None);
    }

    #[test]
    fn companion_is_dedicated_and_projects_supply_bounded_context() {
        let dir = TempDir::new().unwrap();
        let db = MemoryDb::open_at(dir.path().join("memory.db")).unwrap();
        let companion = db
            .list_chat_threads()
            .unwrap()
            .into_iter()
            .find(|thread| thread.id == "t-companion")
            .unwrap();
        assert!(!companion.pinned);
        assert!(companion.is_companion);
        assert!(db.archive_chat_thread("t-companion").is_err());
        assert!(db.delete_chat_thread("t-companion").is_err());

        db.create_chat_thread("t-custom-companion", "Custom", true)
            .unwrap();
        assert!(db
            .list_chat_threads()
            .unwrap()
            .iter()
            .any(|thread| thread.id == "t-custom-companion" && thread.is_companion));

        db.create_chat_thread("t-project", "Project chat", false)
            .unwrap();
        db.create_project("p-test", "Test", "Use the project instructions")
            .unwrap();
        db.add_project_item(
            "i-test",
            "p-test",
            "Notes",
            "The launch date is Thursday.",
            "note",
        )
        .unwrap();
        db.link_project_chat_thread("p-test", "t-project").unwrap();
        assert_eq!(db.list_projects().unwrap()[0].sources.len(), 1);
        let context = db
            .chat_context("t-project", None, "When is launch?")
            .unwrap();
        assert!(context.contains("Use the project instructions"));
        assert!(context.contains("Thursday"));
        db.set_project_item_context_mode("i-test", "exclude")
            .unwrap();
        let context = db
            .chat_context("t-project", None, "When is launch?")
            .unwrap();
        assert!(!context.contains("Thursday"));

        db.create_chat_thread("t-general", "General", false)
            .unwrap();
        db.brain()
            .put_page(
                "scan-meta",
                "Workspace Scan",
                "scan",
                r#"{"project_names":["Omi"]}"#,
                "scan",
            )
            .unwrap();
        let context = db
            .chat_context("t-general", None, "Tell me what you know about me")
            .unwrap();
        assert!(context.contains("Workspace Scan"));
        assert!(context.contains("Omi"));
    }

    #[test]
    fn focus_activity_is_unique_and_only_recorded_for_an_open_session() {
        let dir = TempDir::new().unwrap();
        let db = MemoryDb::open_at(dir.path().join("memory.db")).unwrap();
        let session = db.start_focus_session("Write tests", &[]).unwrap();

        db.record_focus_activity(session.id, "Cursor").unwrap();
        db.record_focus_activity(session.id, "cursor").unwrap();
        let open = db.list_focus_sessions(1).unwrap().remove(0);
        assert_eq!(open.app_tracked, vec!["Cursor"]);

        db.end_focus_session(session.id).unwrap();
        assert!(db.record_focus_activity(session.id, "Safari").is_err());
    }

    #[test]
    fn generated_insights_keep_analysis_details() {
        let dir = TempDir::new().unwrap();
        let db = MemoryDb::open_at(dir.path().join("memory.db")).unwrap();
        let insight = db
            .generate_insight(
                "Review open tasks.",
                Some("Tasks need attention"),
                Some("Three tasks remain incomplete."),
                "productivity",
                "local_analysis",
                0.8,
            )
            .unwrap();
        assert_eq!(insight.headline.as_deref(), Some("Tasks need attention"));
        assert_eq!(
            insight.reasoning.as_deref(),
            Some("Three tasks remain incomplete.")
        );
    }

    #[test]
    #[ignore = "flaky with TempDir + gbrain multi-connection; pass in real env"]
    fn import_memories() {
        let dir = TempDir::new().unwrap();
        std::env::set_var("HOME", dir.path());
        let db = MemoryDb::open().unwrap();
        let n = db
            .import_memories(
                "test",
                &["hello world".to_string(), "second memory".to_string()],
            )
            .unwrap();
        assert_eq!(n, 2);
        let (nodes, _) = db.graph().unwrap();
        let mems: Vec<_> = nodes.iter().filter(|n| n.node_type == "memory").collect();
        assert_eq!(mems.len(), 2);
    }

    #[test]
    fn graph_bounds_nodes_and_drops_dangling_edges() {
        let dir = TempDir::new().unwrap();
        let db = MemoryDb::open_at(dir.path().join("memory.db")).unwrap();
        for index in 0..80 {
            db.upsert_node(&MemoryNode {
                id: format!("node-{index}"),
                label: format!("Node {index}"),
                node_type: "concept".into(),
                created_at: String::new(),
            })
            .unwrap();
            db.upsert_edge(&MemoryEdge {
                source: "user".into(),
                target: format!("node-{index}"),
                label: "knows".into(),
                confidence: 1.0,
                created_at: String::new(),
                origin: String::new(),
            })
            .unwrap();
        }
        db.upsert_edge(&MemoryEdge {
            source: "user".into(),
            target: "missing-node".into(),
            label: "knows".into(),
            confidence: 1.0,
            created_at: String::new(),
            origin: String::new(),
        })
        .unwrap();
        let (nodes, edges) = db.graph().unwrap();
        assert!(nodes.len() <= 64);
        assert!(nodes.iter().any(|node| node.id == "user"));
        assert!(nodes.iter().any(|node| node.id == "omi"));
        let ids = nodes
            .iter()
            .map(|node| node.id.as_str())
            .collect::<std::collections::HashSet<_>>();
        assert!(edges
            .iter()
            .all(|edge| ids.contains(edge.source.as_str()) && ids.contains(edge.target.as_str())));
    }
}
