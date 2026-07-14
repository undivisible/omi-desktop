use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct SearchResult {
    pub title: String,
    pub snippet: String,
    pub url: String,
}

fn urlencoding(input: &str) -> String {
    input
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || "-_.~".contains(c) {
                c.to_string()
            } else if c == ' ' {
                "%20".into()
            } else {
                format!("%{:02X}", c as u8)
            }
        })
        .collect()
}

pub async fn search(query: String) -> Result<Vec<SearchResult>, String> {
    let query = query.trim();
    if query.is_empty() {
        return Err("Search query is empty".into());
    }
    let url = format!(
        "https://api.duckduckgo.com/?q={}&format=json",
        urlencoding(&query)
    );
    let response = reqwest::Client::new()
        .get(&url)
        .timeout(std::time::Duration::from_secs(10))
        .send()
        .await
        .map_err(|_| "Could not reach DuckDuckGo".to_string())?;
    if !response.status().is_success() {
        return Err(format!("DuckDuckGo returned {}", response.status()));
    }
    let json: serde_json::Value = response
        .json()
        .await
        .map_err(|_| "Could not read search results".to_string())?;
    let mut results: Vec<SearchResult> = Vec::new();
    if let Some(text) = json.get("AbstractText").and_then(|v| v.as_str()) {
        if !text.is_empty() {
            let url = json
                .get("AbstractURL")
                .and_then(|v| v.as_str())
                .unwrap_or("");
            let title = json
                .get("Heading")
                .and_then(|v| v.as_str())
                .unwrap_or("Result");
            results.push(SearchResult {
                title: title.to_string(),
                snippet: text.to_string(),
                url: url.to_string(),
            });
        }
    }
    if let Some(topics) = json.get("RelatedTopics").and_then(|v| v.as_array()) {
        for topic in topics {
            let text = topic.get("Text").and_then(|v| v.as_str()).unwrap_or("");
            let url = topic.get("FirstURL").and_then(|v| v.as_str()).unwrap_or("");
            if !text.is_empty() && !url.is_empty() {
                results.push(SearchResult {
                    title: text.split(" - ").next().unwrap_or(text).to_string(),
                    snippet: text.to_string(),
                    url: url.to_string(),
                });
            }
        }
    }
    if results.is_empty() {
        return Err("No results found".into());
    }
    Ok(results)
}
