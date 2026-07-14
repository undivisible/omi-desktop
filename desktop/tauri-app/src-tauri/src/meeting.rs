use serde::Serialize;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{LazyLock, Mutex};
use std::time::{Duration, Instant};

static ACTIVE: LazyLock<Mutex<bool>> = LazyLock::new(|| Mutex::new(false));
static LAST_PROMPT: LazyLock<Mutex<Option<Instant>>> = LazyLock::new(|| Mutex::new(None));
static TITLE: LazyLock<Mutex<String>> = LazyLock::new(|| Mutex::new(String::new()));
static INFERENCE_ACTIVE: AtomicBool = AtomicBool::new(false);

#[derive(Clone, Serialize)]
pub struct LiveInsight {
    pub kind: &'static str,
    pub text: String,
    pub source_text: String,
}

pub fn start(title: &str) {
    if let Ok(mut active) = ACTIVE.lock() {
        *active = true;
    }
    if let Ok(mut last_prompt) = LAST_PROMPT.lock() {
        *last_prompt = None;
    }
    if let Ok(mut current_title) = TITLE.lock() {
        *current_title = title.trim().to_string();
    }
}

pub fn stop() {
    if let Ok(mut active) = ACTIVE.lock() {
        *active = false;
    }
    if let Ok(mut current_title) = TITLE.lock() {
        current_title.clear();
    }
}

pub fn title() -> String {
    TITLE.lock().map(|title| title.clone()).unwrap_or_default()
}

pub fn is_active() -> bool {
    ACTIVE.lock().map(|active| *active).unwrap_or(false)
}

pub fn predict_insight(transcript: &str) -> Option<LiveInsight> {
    let sentence = transcript
        .rsplit(['.', '!', '?'])
        .find(|part| !part.trim().is_empty())
        .unwrap_or(transcript)
        .trim();
    if sentence.len() < 12 {
        return None;
    }
    let text = sentence.to_lowercase();
    let words: Vec<_> = text
        .split_whitespace()
        .map(|word| word.trim_matches(|character: char| !character.is_alphanumeric()))
        .collect();
    let has = |candidates: &[&str]| candidates.iter().any(|candidate| words.contains(candidate));
    let future_commitment = has(&["will", "shall", "gonna"]) && has(&["i", "we", "you"])
        || text.starts_with("let me ")
        || text.starts_with("i'll ")
        || text.starts_with("we'll ");
    let decision = has(&[
        "agree", "approved", "approve", "decided", "choose", "selected",
    ]) || text.starts_with("let's ")
        || text.starts_with("we should ")
        || text.starts_with("we're going to ");
    let question = transcript.trim_end().ends_with('?')
        || words.first().is_some_and(|first| {
            matches!(
                *first,
                "who"
                    | "what"
                    | "when"
                    | "where"
                    | "why"
                    | "how"
                    | "can"
                    | "could"
                    | "would"
                    | "should"
            )
        });
    if decision {
        return Some(LiveInsight {
            kind: "decision",
            text: "Capture this decision".into(),
            source_text: sentence.into(),
        });
    }
    if future_commitment {
        return Some(LiveInsight {
            kind: "action",
            text: "Capture this commitment".into(),
            source_text: sentence.into(),
        });
    }
    question.then(|| LiveInsight {
        kind: "response",
        text: "Offer a concise answer".into(),
        source_text: sentence.into(),
    })
}

fn local_insight(response: &str, transcript: &str) -> Option<LiveInsight> {
    let kind = response
        .split_whitespace()
        .next()?
        .trim_matches(|character: char| !character.is_alphanumeric())
        .to_lowercase();
    let (kind, text) = match kind.as_str() {
        "decision" => ("decision", "Capture this decision"),
        "action" => ("action", "Capture this commitment"),
        "response" => ("response", "Offer a concise answer"),
        _ => return None,
    };
    Some(LiveInsight {
        kind,
        text: text.into(),
        source_text: transcript.trim().to_string(),
    })
}

fn select_insight(local: Option<LiveInsight>, transcript: &str) -> Option<LiveInsight> {
    local.or_else(|| predict_insight(transcript))
}

#[cfg(target_os = "macos")]
async fn foundation_models_insight(transcript: &str) -> Option<LiveInsight> {
    use rs_ai_local::foundationmodels::{is_available, respond};

    if !is_available() {
        return None;
    }
    let prompt = format!(
        "Classify this meeting utterance. Reply with exactly one word: decision for an agreed choice, action for a concrete commitment, response for a question needing an answer, or none. Utterance: {transcript}"
    );
    local_insight(&respond(&prompt).await.ok()?, transcript)
}

#[cfg(not(target_os = "macos"))]
async fn foundation_models_insight(_: &str) -> Option<LiveInsight> {
    None
}

fn rate_limit(insight: LiveInsight) -> Option<LiveInsight> {
    let mut last_prompt = LAST_PROMPT.lock().ok()?;
    if last_prompt.is_some_and(|last| last.elapsed() < Duration::from_secs(20)) {
        return None;
    }
    *last_prompt = Some(Instant::now());
    Some(insight)
}

struct InferencePermit;

impl Drop for InferencePermit {
    fn drop(&mut self) {
        INFERENCE_ACTIVE.store(false, Ordering::Release);
    }
}

fn reserve_inference() -> Option<InferencePermit> {
    if LAST_PROMPT
        .lock()
        .ok()?
        .is_some_and(|last| last.elapsed() < Duration::from_secs(20))
    {
        return None;
    }
    INFERENCE_ACTIVE
        .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
        .ok()
        .map(|_| InferencePermit)
}

pub async fn next_insight_with_local_inference(transcript: &str) -> Option<LiveInsight> {
    let _permit = reserve_inference()?;
    rate_limit(select_insight(
        foundation_models_insight(transcript).await,
        transcript,
    )?)
}

#[cfg(test)]
mod tests {
    use super::{
        local_insight, predict_insight, rate_limit, reserve_inference, select_insight,
        INFERENCE_ACTIVE, LAST_PROMPT,
    };
    use std::sync::atomic::Ordering;
    use std::sync::Mutex;

    static TEST_LOCK: Mutex<()> = Mutex::new(());

    #[test]
    fn predicts_only_actionable_meeting_moments() {
        assert_eq!(
            predict_insight("Could you summarize the risks for us?").map(|insight| insight.kind),
            Some("response")
        );
        assert_eq!(
            predict_insight("I will send the customer the revised plan.")
                .map(|insight| insight.kind),
            Some("action")
        );
        assert!(predict_insight("Thanks").is_none());
        assert_eq!(
            predict_insight("Let's approve the rollout today.").map(|insight| insight.kind),
            Some("decision")
        );
    }

    #[test]
    fn rate_limits_prompt_delivery() {
        let _lock = TEST_LOCK.lock().unwrap();
        *LAST_PROMPT.lock().unwrap() = None;
        assert!(
            rate_limit(predict_insight("Could you summarize the risks for us?").unwrap()).is_some()
        );
        assert!(
            rate_limit(predict_insight("Could you summarize the risks for us?").unwrap()).is_none()
        );
    }

    #[test]
    fn starting_a_meeting_resets_the_prompt_limit() {
        let _lock = TEST_LOCK.lock().unwrap();
        *LAST_PROMPT.lock().unwrap() = Some(std::time::Instant::now());
        super::start("Weekly sync");
        assert!(
            rate_limit(predict_insight("Could you summarize the risks for us?").unwrap()).is_some()
        );
    }

    #[test]
    fn falls_back_to_heuristic_when_local_inference_is_unavailable() {
        assert_eq!(
            select_insight(None, "Could you summarize the risks for us?")
                .map(|insight| insight.kind),
            Some("response")
        );
    }

    #[test]
    fn accepts_only_the_local_model_contract() {
        assert_eq!(
            local_insight("decision", "We agreed to ship Friday.").map(|insight| insight.kind),
            Some("decision")
        );
        assert!(local_insight("capture a decision", "We agreed to ship Friday.").is_none());
    }

    #[test]
    fn preserves_the_utterance_for_a_captured_insight() {
        let insight = predict_insight("We discussed the scope. Let's approve the rollout today.")
            .expect("decision insight");
        assert_eq!(insight.source_text, "Let's approve the rollout today");
    }

    #[test]
    fn allows_only_one_local_inference_at_a_time() {
        let _lock = TEST_LOCK.lock().unwrap();
        *LAST_PROMPT.lock().unwrap() = None;
        INFERENCE_ACTIVE.store(false, Ordering::Release);
        let permit = reserve_inference().unwrap();
        assert!(reserve_inference().is_none());
        drop(permit);
        assert!(reserve_inference().is_some());
    }
}
