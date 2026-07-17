use std::collections::BTreeMap;
use std::sync::Arc;

use async_trait::async_trait;
use firebase_rs_sdk::app::{get_app, initialize_app, FirebaseAppSettings, FirebaseOptions};
use firebase_rs_sdk::firestore::{
    Firestore, FirestoreClient, FirestoreResult, FirestoreValue, TokenProvider, TokenProviderArc,
    ValueKind,
};

struct FirebaseIdTokenProvider(String);

#[async_trait]
impl TokenProvider for FirebaseIdTokenProvider {
    async fn get_token(&self) -> FirestoreResult<Option<String>> {
        Ok(Some(self.0.clone()))
    }

    fn invalidate_token(&self) {}
}

fn resolve_token(auth_token: Option<String>) -> Result<String, String> {
    auth_token
        .filter(|token| !token.trim().is_empty())
        .or_else(|| std::env::var("FIREBASE_ID_TOKEN").ok())
        .ok_or_else(|| "Firestore requires Firebase ID token".to_string())
}

const FIREBASE_PROJECT_SERVICE: &str = "com.omi.desktop-tauri.firebase";
const FIREBASE_PROJECT_ACCOUNT: &str = "project-id";

pub fn set_project_id(id: &str) -> Result<(), String> {
    crate::keychain::set(FIREBASE_PROJECT_SERVICE, FIREBASE_PROJECT_ACCOUNT, id)
}

pub fn get_project_id() -> Result<Option<String>, String> {
    crate::keychain::get(FIREBASE_PROJECT_SERVICE, FIREBASE_PROJECT_ACCOUNT)
}

fn resolve_project(project_id: Option<String>) -> Result<String, String> {
    if let Some(project) = project_id {
        let trimmed = project.trim();
        if !trimmed.is_empty() {
            return Ok(trimmed.to_string());
        }
    }
    if let Ok(project) = std::env::var("FIREBASE_PROJECT_ID") {
        let trimmed = project.trim();
        if !trimmed.is_empty() {
            return Ok(trimmed.to_string());
        }
    }
    if let Ok(Some(project)) = get_project_id() {
        let trimmed = project.trim();
        if !trimmed.is_empty() {
            return Ok(trimmed.to_string());
        }
    }
    Err(
        "Firebase project ID not configured. Set it in Settings or via FIREBASE_PROJECT_ID env var."
            .to_string(),
    )
}

fn ensure_enabled(enabled: bool) -> Result<(), String> {
    if enabled || std::env::var("OMI_ENABLE_FIRESTORE").ok().as_deref() == Some("1") {
        Ok(())
    } else {
        Err("Firestore disabled".into())
    }
}

async fn client(project: String, token: String) -> Result<(Firestore, FirestoreClient), String> {
    let name = format!("omi-tauri-{project}");
    let app = match get_app(Some(&name)).await {
        Ok(app) => app,
        Err(_) => initialize_app(
            FirebaseOptions {
                project_id: Some(project),
                ..Default::default()
            },
            Some(FirebaseAppSettings {
                name: Some(name),
                ..Default::default()
            }),
        )
        .await
        .map_err(|error| error.to_string())?,
    };
    let firestore = Firestore::from_arc(
        firebase_rs_sdk::firestore::get_firestore(Some(app))
            .await
            .map_err(|error| error.to_string())?,
    );
    let provider: TokenProviderArc = Arc::new(FirebaseIdTokenProvider(token));
    let client =
        FirestoreClient::with_http_datastore_authenticated(firestore.clone(), provider, None)
            .map_err(|error| error.to_string())?;
    Ok((firestore, client))
}

pub async fn get(
    path: &str,
    project_id: Option<String>,
    auth_token: Option<String>,
    enabled: bool,
) -> Result<serde_json::Value, String> {
    ensure_enabled(enabled)?;
    let (firestore, client) =
        client(resolve_project(project_id)?, resolve_token(auth_token)?).await?;
    if path_segments(path).is_multiple_of(2) {
        let snapshot = client
            .get_doc(path)
            .await
            .map_err(|error| error.to_string())?;
        Ok(snapshot_to_json(&snapshot))
    } else {
        let query = firestore
            .collection(path)
            .map_err(|error| error.to_string())?
            .query();
        let snapshots = client
            .get_docs(&query)
            .await
            .map_err(|error| error.to_string())?;
        Ok(serde_json::json!({
            "documents": snapshots.documents().iter().map(snapshot_to_json).collect::<Vec<_>>()
        }))
    }
}

pub async fn create(
    path: &str,
    data: serde_json::Value,
    project_id: Option<String>,
    auth_token: Option<String>,
    enabled: bool,
) -> Result<serde_json::Value, String> {
    ensure_enabled(enabled)?;
    let (_, client) = client(resolve_project(project_id)?, resolve_token(auth_token)?).await?;
    let snapshot = client
        .add_doc(path, json_to_fields(data)?)
        .await
        .map_err(|error| error.to_string())?;
    Ok(snapshot_to_json(&snapshot))
}

pub async fn update(
    path: &str,
    data: serde_json::Value,
    project_id: Option<String>,
    auth_token: Option<String>,
    enabled: bool,
) -> Result<serde_json::Value, String> {
    ensure_enabled(enabled)?;
    let (_, client) = client(resolve_project(project_id)?, resolve_token(auth_token)?).await?;
    client
        .update_doc(path, json_to_fields(data)?)
        .await
        .map_err(|error| error.to_string())?;
    let snapshot = client
        .get_doc(path)
        .await
        .map_err(|error| error.to_string())?;
    Ok(snapshot_to_json(&snapshot))
}

pub async fn delete(
    path: &str,
    project_id: Option<String>,
    auth_token: Option<String>,
    enabled: bool,
) -> Result<(), String> {
    ensure_enabled(enabled)?;
    let (_, client) = client(resolve_project(project_id)?, resolve_token(auth_token)?).await?;
    client
        .delete_doc(path)
        .await
        .map_err(|error| error.to_string())
}

fn path_segments(path: &str) -> usize {
    path.trim_matches('/')
        .split('/')
        .filter(|segment| !segment.is_empty())
        .count()
}

fn json_to_fields(data: serde_json::Value) -> Result<BTreeMap<String, FirestoreValue>, String> {
    match data {
        serde_json::Value::Object(fields) => fields
            .into_iter()
            .map(|(key, value)| Ok((key, json_to_value(value)?)))
            .collect(),
        value => Ok(BTreeMap::from([("value".into(), json_to_value(value)?)])),
    }
}

fn json_to_value(value: serde_json::Value) -> Result<FirestoreValue, String> {
    match value {
        serde_json::Value::Null => Ok(FirestoreValue::null()),
        serde_json::Value::Bool(value) => Ok(FirestoreValue::from_bool(value)),
        serde_json::Value::Number(value) => {
            if let Some(value) = value.as_i64() {
                Ok(FirestoreValue::from_integer(value))
            } else if let Some(value) = value.as_u64().filter(|value| *value <= i64::MAX as u64) {
                Ok(FirestoreValue::from_integer(value as i64))
            } else {
                value
                    .as_f64()
                    .map(FirestoreValue::from_double)
                    .ok_or_else(|| "Unsupported Firestore number".to_string())
            }
        }
        serde_json::Value::String(value) => Ok(FirestoreValue::from_string(value)),
        serde_json::Value::Array(values) => values
            .into_iter()
            .map(json_to_value)
            .collect::<Result<Vec<_>, _>>()
            .map(FirestoreValue::from_array),
        serde_json::Value::Object(fields) => fields
            .into_iter()
            .map(|(key, value)| Ok((key, json_to_value(value)?)))
            .collect::<Result<BTreeMap<_, _>, String>>()
            .map(FirestoreValue::from_map),
    }
}

fn snapshot_to_json(snapshot: &firebase_rs_sdk::firestore::DocumentSnapshot) -> serde_json::Value {
    serde_json::json!({
        "id": snapshot.id(),
        "fields": snapshot.data().map(fields_to_json).unwrap_or_default(),
        "exists": snapshot.exists(),
    })
}

fn fields_to_json(fields: &BTreeMap<String, FirestoreValue>) -> serde_json::Value {
    serde_json::Value::Object(
        fields
            .iter()
            .map(|(key, value)| (key.clone(), value_to_json(value)))
            .collect(),
    )
}

fn value_to_json(value: &FirestoreValue) -> serde_json::Value {
    match value.kind() {
        ValueKind::Null => serde_json::Value::Null,
        ValueKind::Boolean(value) => serde_json::json!(value),
        ValueKind::Integer(value) => serde_json::json!(value),
        ValueKind::Double(value) => serde_json::json!(value),
        ValueKind::String(value) | ValueKind::Reference(value) => serde_json::json!(value),
        ValueKind::Array(values) => {
            serde_json::Value::Array(values.values().iter().map(value_to_json).collect())
        }
        ValueKind::Map(values) => fields_to_json(values.fields()),
        value => serde_json::json!(format!("{value:?}")),
    }
}

#[cfg(test)]
mod tests {
    use super::{json_to_fields, value_to_json, FirebaseIdTokenProvider};
    use firebase_rs_sdk::firestore::TokenProvider;

    #[test]
    fn firestore_values_preserve_fractional_numbers() {
        let fields = json_to_fields(serde_json::json!({"ratio": 1.5})).unwrap();

        assert_eq!(value_to_json(&fields["ratio"]), serde_json::json!(1.5));
    }

    #[tokio::test]
    async fn id_token_provider_returns_native_firebase_token() {
        let provider = FirebaseIdTokenProvider("native-id-token".into());

        assert_eq!(
            provider.get_token().await.unwrap(),
            Some("native-id-token".into())
        );
    }
}
