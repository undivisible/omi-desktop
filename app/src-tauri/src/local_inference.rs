#[cfg(target_os = "android")]
use std::sync::OnceLock;

#[cfg(target_os = "android")]
use std::sync::Arc;

#[cfg(target_os = "android")]
use jni::JavaVM;

#[cfg(target_os = "android")]
static ANDROID_JVM: OnceLock<Arc<JavaVM>> = OnceLock::new();

#[cfg(target_os = "android")]
pub fn init_android_jvm(jvm: Arc<JavaVM>) {
    let _ = ANDROID_JVM.set(jvm);
}

#[cfg(target_os = "android")]
pub fn init_android() {
    let (tx, rx) = std::sync::mpsc::channel::<Result<Arc<JavaVM>, String>>();
    tauri::wry::prelude::dispatch(move |env, _activity, _webview| {
        let result = env.get_java_vm().map(Arc::new).map_err(|e| e.to_string());
        let _ = tx.send(result);
    });
    match rx.recv() {
        Ok(Ok(jvm)) => init_android_jvm(jvm),
        Ok(Err(e)) => eprintln!("Android JVM init failed: {e}"),
        Err(_) => eprintln!("Android dispatch channel closed"),
    }
}

pub fn is_available() -> bool {
    #[cfg(any(target_os = "macos", target_os = "ios"))]
    {
        rs_ai_local::foundationmodels::is_available()
    }
    #[cfg(target_os = "windows")]
    {
        rs_ai_local::phi_silica::native_bridge_available()
    }
    #[cfg(target_os = "android")]
    {
        ANDROID_JVM.get().is_some_and(|jvm| {
            let bridge = rs_ai_local::JniGeminiNanoBridge::new(jvm.clone());
            bridge.is_available()
        })
    }
    #[cfg(not(any(
        target_os = "macos",
        target_os = "ios",
        target_os = "windows",
        target_os = "android"
    )))]
    {
        false
    }
}

pub async fn respond(prompt: &str) -> Result<String, String> {
    #[cfg(any(target_os = "macos", target_os = "ios"))]
    {
        rs_ai_local::foundationmodels::respond(prompt)
            .await
            .map_err(|e| e.to_string())
    }
    #[cfg(target_os = "windows")]
    {
        use rs_ai_local::phi_silica::{NativePhiSilicaBridge, PhiSilicaBridge};
        let bridge = NativePhiSilicaBridge;
        let avail = bridge.availability().await;
        if avail != rs_ai_local::phi_silica::PhiSilicaAvailability::Available {
            return Err(format!("Phi Silica unavailable: {avail:?}"));
        }
        bridge.generate(prompt, None).await
    }
    #[cfg(target_os = "android")]
    {
        let jvm = ANDROID_JVM
            .get()
            .ok_or_else(|| "Android JVM not initialized".to_string())?
            .clone();
        let bridge = rs_ai_local::JniGeminiNanoBridge::new(jvm);
        if !bridge.is_available() {
            return Err("Gemini Nano not available on this device".into());
        }
        let request = serde_json::json!({
            "parts": [{"text": prompt}],
            "config": {}
        })
        .to_string();
        let result_json = bridge.generate_content_json(&request)?;
        let result: serde_json::Value =
            serde_json::from_str(&result_json).map_err(|e| e.to_string())?;
        result
            .get("text")
            .and_then(|t| t.as_str())
            .map(|s| s.to_string())
            .ok_or_else(|| "Malformed Gemini Nano response".to_string())
    }
    #[cfg(not(any(
        target_os = "macos",
        target_os = "ios",
        target_os = "windows",
        target_os = "android"
    )))]
    {
        let _ = prompt;
        Err("Local inference is not supported on this platform".to_string())
    }
}
