// ponytail: writing tools integration needs NSTextWritingTools entitlement
// and a per-WKWebView configuration. The native writingToolsBehavior(.disabled)
// is a SwiftUI View modifier with no direct objc2 equivalent for web views.
// This stub exists so the frontend can call configure_writing_tools without
// a runtime error. Implement when the CPU-burn issue is reproduced in Tauri.

#[tauri::command]
pub fn configure_writing_tools(enable: bool) -> Result<(), String> {
    let _ = enable;
    Ok(())
}
