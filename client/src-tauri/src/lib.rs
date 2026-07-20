mod backend;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .manage(backend::BackendState::default())
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(tauri::generate_handler![
            backend::lifecycle::frontend_ready,
            backend::chat::chat_connect,
            backend::chat::chat_auto_connect,
            backend::chat::chat_status,
            backend::bot::select_bot,
            backend::bot::list_bot_candidates,
            backend::bot::list_saved_bots,
            backend::bot::add_bot,
            backend::bot::open_bot_settings,
            backend::topic::list_topics,
            backend::topic::select_topic,
            backend::topic::toggle_topic_collapsed,
            backend::topic::create_topic,
            backend::header::toggle_notifications,
            backend::header::open_pinned_messages,
            backend::header::open_inbox,
            backend::header::search_messages,
            backend::header::mark_topic_read,
            backend::message::list_topic_messages,
            backend::message::subscribe_bot_messages,
            backend::message::update_message_draft,
            backend::message::send_message,
            backend::message::open_attachment_picker,
            backend::message::open_gift_picker,
            backend::message::open_gif_picker,
            backend::message::open_emoji_picker,
            backend::settings::open_settings,
            backend::settings::close_settings,
            backend::settings::select_settings_section,
            backend::settings::update_setting_bool,
        ])
        .setup(|app| {
            use tauri::Manager;

            let handle = app.handle().clone();

            std::thread::spawn(move || {
                std::thread::sleep(std::time::Duration::from_millis(1500));

                if let Some(window) = handle.get_webview_window("main") {
                    let _ = window.show();
                }
            });

            Ok(())
        })
        .on_page_load(|webview, payload| {
            if webview.window().label() == "main"
                && matches!(payload.event(), tauri::webview::PageLoadEvent::Finished)
            {
                let _ = webview.window().show();
            }
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
