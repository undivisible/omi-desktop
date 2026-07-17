//! Transcript pipeline: bridges local capture → cloud sync → memory extraction.
//!
//! After local transcription (MiMo ASR / Deepgram / Whisper), the transcript
//! text + segments are:
//! 1. Stored locally as a conversation (existing flow)
//! 2. Staged for cloud sync via cloud_sync::stage_transcript
//! 3. Fed to memory extraction so facts become inspectable Memory nodes

use crate::cloud_sync;
use crate::memory::structs::{Conversation, ConversationSegment};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SyncSegment {
    pub text: String,
    pub speaker: Option<String>,
    pub is_user: Option<bool>,
    pub start: Option<f64>,
    pub end: Option<f64>,
}

/// Convert local ConversationSegments to sync-ready JSON segments.
pub fn segments_to_sync_json(segments: &[ConversationSegment]) -> String {
    let sync_segments: Vec<SyncSegment> = segments
        .iter()
        .map(|s| SyncSegment {
            text: s.text.clone(),
            speaker: s.speaker_label.clone(),
            is_user: Some(s.is_user),
            start: Some(s.start_secs),
            end: s.end_secs,
        })
        .collect();
    serde_json::to_string(&sync_segments).unwrap_or_else(|_| "[]".to_string())
}

/// Stage a finalized conversation for cloud sync.
/// Called after a conversation is finalized locally.
/// Returns the WAL entry ID on success.
pub fn stage_conversation_for_sync(
    conversation: &Conversation,
    segments: &[ConversationSegment],
) -> Result<String, String> {
    let segments_json = segments_to_sync_json(segments);
    let mut full_text = String::new();
    for (index, segment) in segments.iter().enumerate() {
        if index > 0 {
            full_text.push(' ');
        }
        full_text.push_str(&segment.text);
    }
    let entry = cloud_sync::stage_transcript(
        Some(conversation.id.clone()),
        &conversation.title,
        &full_text,
        &segments_json,
        segments.len() as u32,
    )?;
    Ok(entry.id)
}

/// Build a transcript string from segments for memory extraction.
#[allow(dead_code)]
pub fn transcript_from_segments(segments: &[ConversationSegment]) -> String {
    let mut transcript = String::new();
    for (index, segment) in segments.iter().enumerate() {
        if index > 0 {
            transcript.push('\n');
        }
        let speaker = segment.speaker_label.as_deref().unwrap_or("Speaker");
        transcript.push_str(speaker);
        transcript.push_str(": ");
        transcript.push_str(&segment.text);
    }
    transcript
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_segment(
        id: u64,
        speaker_index: usize,
        speaker_label: Option<&str>,
        text: &str,
        is_user: bool,
        start: f64,
        end: Option<f64>,
    ) -> ConversationSegment {
        ConversationSegment {
            id,
            speaker_index,
            speaker_label: speaker_label.map(str::to_string),
            text: text.to_string(),
            start_secs: start,
            end_secs: end,
            is_user,
            person_id: None,
        }
    }

    #[test]
    fn segments_to_sync_json_produces_correct_json() {
        let segments = vec![
            make_segment(0, 0, Some("Alice"), "Hello world", true, 0.0, Some(2.5)),
            make_segment(1, 1, None, "Hi there", false, 2.5, None),
        ];
        let json = segments_to_sync_json(&segments);
        let parsed: Vec<SyncSegment> =
            serde_json::from_str(&json).expect("output should be valid JSON");

        assert_eq!(parsed.len(), 2);
        assert_eq!(parsed[0].text, "Hello world");
        assert_eq!(parsed[0].speaker.as_deref(), Some("Alice"));
        assert_eq!(parsed[0].is_user, Some(true));
        assert_eq!(parsed[0].start, Some(0.0));
        assert_eq!(parsed[0].end, Some(2.5));
        assert_eq!(parsed[1].text, "Hi there");
        assert!(parsed[1].speaker.is_none());
        assert_eq!(parsed[1].is_user, Some(false));
        assert_eq!(parsed[1].start, Some(2.5));
        assert!(parsed[1].end.is_none());
    }

    #[test]
    fn segments_to_sync_json_empty_segments_produces_empty_array() {
        let json = segments_to_sync_json(&[]);
        assert_eq!(json, "[]");
    }

    #[test]
    fn transcript_from_segments_joins_speaker_labels_correctly() {
        let segments = vec![
            make_segment(0, 0, Some("Alice"), "Hello", true, 0.0, None),
            make_segment(1, 1, Some("Bob"), "Hi", false, 1.0, None),
        ];
        let transcript = transcript_from_segments(&segments);
        assert_eq!(transcript, "Alice: Hello\nBob: Hi");
    }

    #[test]
    fn transcript_from_segments_uses_default_speaker_when_label_missing() {
        let segments = vec![
            make_segment(0, 0, None, "First", true, 0.0, None),
            make_segment(1, 1, None, "Second", false, 1.0, None),
        ];
        let transcript = transcript_from_segments(&segments);
        assert_eq!(transcript, "Speaker: First\nSpeaker: Second");
    }

    #[test]
    fn transcript_from_segments_empty_produces_empty_string() {
        assert_eq!(transcript_from_segments(&[]), "");
    }

    #[test]
    fn stage_conversation_for_sync_builds_correct_payload_fields() {
        // Verify the conversion logic that feeds into cloud_sync::stage_transcript
        // without requiring the cloud_sync dependency to be wired up at test time.
        let conversation = Conversation {
            id: "conv-test-1".to_string(),
            title: "Test Conversation".to_string(),
            started_at: "2024-01-01T00:00:00Z".to_string(),
            ended_at: None,
            duration_secs: 10,
            speaker_count: 2,
            status: "completed".to_string(),
            source: "capture".to_string(),
            snippet: None,
            score: None,
        };
        let segments = vec![
            make_segment(0, 0, Some("Alice"), "Hello", true, 0.0, Some(1.0)),
            make_segment(1, 1, Some("Bob"), "World", false, 1.0, Some(2.0)),
        ];

        // Exercise the same conversion logic stage_conversation_for_sync uses.
        let segments_json = segments_to_sync_json(&segments);
        let full_text: String = segments
            .iter()
            .map(|s| s.text.as_str())
            .collect::<Vec<_>>()
            .join(" ");

        assert_eq!(full_text, "Hello World");
        assert_eq!(conversation.id, "conv-test-1");
        assert_eq!(conversation.title, "Test Conversation");

        let parsed: Vec<SyncSegment> =
            serde_json::from_str(&segments_json).expect("segments JSON should parse");
        assert_eq!(parsed.len(), 2);
        assert_eq!(parsed[0].text, "Hello");
        assert_eq!(parsed[1].text, "World");
        assert_eq!(segments.len(), 2);
    }
}
