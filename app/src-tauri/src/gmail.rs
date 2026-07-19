//! Gmail API integration via Google REST API.
//! ponytail: OAuth2 + single-label fetch. Use browser-cookie fallback for zero-config.
//! Full push/subscription would need PubSub.

use crate::memory::MemoryDb;

const GMAIL_API_BASE: &str = "https://gmail.googleapis.com/gmail/v1/users/me";

/// Fetch recent emails from Gmail API and store in memory graph.
pub async fn sync_emails(
    access_token: &str,
    memory: &MemoryDb,
    max_results: u64,
) -> Result<usize, String> {
    let max_results = max_results.clamp(1, 100);
    let client = reqwest::Client::new();
    let url = format!("{GMAIL_API_BASE}/messages?maxResults={max_results}&q=in:inbox");
    let resp = client
        .get(&url)
        .header("Authorization", format!("Bearer {access_token}"))
        .send()
        .await
        .map_err(|e| format!("gmail list: {e}"))?;

    if !resp.status().is_success() {
        let status = resp.status();
        let body = resp.text().await.unwrap_or_default();
        return Err(format!("gmail API {status}: {body}"));
    }

    let body: serde_json::Value = resp
        .json()
        .await
        .map_err(|e| format!("gmail list json: {e}"))?;

    let messages = body["messages"]
        .as_array()
        .map(|arr| {
            arr.iter()
                .filter_map(|m| m["id"].as_str().map(|s| s.to_string()))
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();

    let mut imported = 0;
    for msg_id in &messages {
        let detail_url = format!("{GMAIL_API_BASE}/messages/{msg_id}?format=metadata&metadataHeaders=From&metadataHeaders=Subject&metadataHeaders=Date");
        match client
            .get(&detail_url)
            .header("Authorization", format!("Bearer {access_token}"))
            .send()
            .await
        {
            Ok(detail_resp) if detail_resp.status().is_success() => {
                if let Ok(detail) = detail_resp.json::<serde_json::Value>().await {
                    let headers = detail["payload"]["headers"]
                        .as_array()
                        .cloned()
                        .unwrap_or_default();
                    let subject = headers
                        .iter()
                        .find(|h| h["name"].as_str() == Some("Subject"))
                        .and_then(|h| h["value"].as_str())
                        .unwrap_or("(no subject)")
                        .to_string();
                    let from = headers
                        .iter()
                        .find(|h| h["name"].as_str() == Some("From"))
                        .and_then(|h| h["value"].as_str())
                        .unwrap_or("unknown")
                        .to_string();
                    let date = headers
                        .iter()
                        .find(|h| h["name"].as_str() == Some("Date"))
                        .and_then(|h| h["value"].as_str())
                        .unwrap_or("")
                        .to_string();

                    let body_text = format!("From: {from}\nDate: {date}\nSubject: {subject}");
                    let slug = format!("gmail-{}", msg_id.chars().take(24).collect::<String>());
                    let _ = memory
                        .brain()
                        .put_page(&slug, &subject, "email", &body_text, "gmail");
                    let _ = memory.brain().add_link("user", &slug, "received_email");
                    imported += 1;
                }
            }
            _ => {}
        }
    }

    Ok(imported)
}
