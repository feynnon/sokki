mod dictation;
#[cfg(target_os = "ios")]
mod ios;
#[cfg(target_os = "android")]
mod keyboard_voice;
mod link;
#[cfg(mobile)]
mod note_check;
mod pieces;
#[cfg(target_os = "ios")]
mod speech;

// On an iPhone `transcribe_cpp::…` means `speech.rs` (Core ML).
#[cfg(target_os = "ios")]
extern crate self as transcribe_cpp;
#[cfg(target_os = "ios")]
pub use speech::*;

/// Where the pairing and the speech model are: the app's data folder, on iOS
/// the folder it shares with the keyboard.
fn data_dir(app: &tauri::AppHandle) -> Result<std::path::PathBuf, String> {
    #[cfg(target_os = "ios")]
    let dir = {
        let _ = app;
        ios::data_dir()
    };
    #[cfg(not(target_os = "ios"))]
    let dir = {
        use tauri::Manager;
        app.path().app_data_dir().map_err(|e| e.to_string())
    };
    dir
}

// iOS starts through `ios::start_app`.
#[cfg_attr(all(mobile, not(target_os = "ios")), tauri::mobile_entry_point)]
pub fn run() {
    let builder = tauri::Builder::default().plugin(tauri_plugin_opener::init());
    #[cfg(mobile)]
    let builder = builder.plugin(tauri_plugin_barcode_scanner::init());
    #[cfg(target_os = "ios")]
    let builder = builder.plugin(
        tauri::plugin::Builder::<tauri::Wry>::new("sokki-ios")
            .js_init_script(ios::init_script())
            .build(),
    );
    builder
        .manage(dictation::Dictation::default())
        .manage(link::Link::default())
        .setup(|app| {
            #[cfg(target_os = "ios")]
            ios::setup(app.handle());
            dictation::update_model(app.handle());
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            dictation::dictation_model,
            dictation::dictation_download,
            dictation::dictation_load,
            dictation::dictation_start,
            dictation::dictation_push,
            dictation::dictation_stop,
            link::link_pairing,
            link::link_pair,
            link::link_unpair,
            link::link_ping,
            link::link_upload,
            link::link_status,
            link::link_send_journal,
            link::link_live_start,
            link::link_live_part,
            link::link_live_end,
            #[cfg(target_os = "ios")]
            ios::ios_call,
        ])
        .build(tauri::generate_context!())
        .expect("error while building tauri application")
        .run(|_app, _event| {
            #[cfg(target_os = "ios")]
            if let tauri::RunEvent::Opened { urls } = &_event {
                ios::opened(urls);
            }
        });
}
