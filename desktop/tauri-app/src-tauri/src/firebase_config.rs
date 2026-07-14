use std::path::Path;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FirebaseConfig {
    pub api_key: String,
    pub project_id: String,
}

fn value(contents: &str, key: &str) -> Option<String> {
    let marker = format!("<key>{key}</key>");
    let tail = contents.split_once(&marker)?.1;
    let start = tail.find("<string>")? + "<string>".len();
    let end = tail[start..].find("</string>")? + start;
    let value = tail[start..end].trim();
    (!value.is_empty()).then(|| value.to_owned())
}

pub fn parse(contents: &str) -> Result<FirebaseConfig, String> {
    Ok(FirebaseConfig {
        api_key: value(contents, "API_KEY").ok_or("Firebase API key is unavailable")?,
        project_id: value(contents, "PROJECT_ID").ok_or("Firebase project ID is unavailable")?,
    })
}

pub fn load(resource_dir: &Path) -> Result<FirebaseConfig, String> {
    let contents = std::fs::read_to_string(resource_dir.join("GoogleService-Info.plist"))
        .map_err(|_| "Firebase configuration is unavailable")?;
    parse(&contents)
}

#[cfg(test)]
mod tests {
    use super::parse;

    #[test]
    fn parses_packaged_firebase_config() {
        let config = parse("<key>API_KEY</key><string>public-key</string><key>PROJECT_ID</key><string>project</string>")
            .expect("config parses");

        assert_eq!(config.api_key, "public-key");
        assert_eq!(config.project_id, "project");
    }

    #[test]
    fn rejects_incomplete_firebase_config() {
        assert!(parse("<key>PROJECT_ID</key><string>project</string>").is_err());
    }
}
