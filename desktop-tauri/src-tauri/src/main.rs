#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[tauri::command]
fn sovereign_meet_info() -> serde_json::Value {
    serde_json::json!({
        "product": "Sovereign Meet",
        "runtime": "tauri-v2",
        "offline_capable": true
    })
}

fn main() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![sovereign_meet_info])
        .run(tauri::generate_context!())
        .expect("error while running Sovereign Meet desktop");
}
