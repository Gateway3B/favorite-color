use dioxus::prelude::*;

/// The address people use to reach the app: the page's own origin in a
/// browser, the configured server in the apps.
pub async fn app_origin() -> String {
    let origin = match dioxus::document::eval("return window.location.origin").await {
        Ok(value) if !cfg!(feature = "mobile") => value.as_str().unwrap_or_default().to_string(),
        _ => dioxus::fullstack::get_server_url().to_string(),
    };
    origin.trim_end_matches('/').to_string()
}

/// Copies `origin + path` to the clipboard and says `done` in a toast.
/// Called with `(path, done)`.
pub fn use_copy_link() -> Callback<(String, String)> {
    #[cfg(any(
        all(feature = "web", target_arch = "wasm32"),
        target_os = "android",
        target_os = "ios"
    ))]
    let plugins = use_context::<g3_native_plugins::NativePlugins>();
    let toast = g3_ui::use_toast();

    use_callback(move |(path, done): (String, String)| {
        spawn(async move {
            let link = format!("{}{path}", app_origin().await);
            cfg_if::cfg_if! { if #[cfg(any(all(feature = "web", target_arch = "wasm32"), target_os = "android", target_os = "ios"))] {
                match plugins.clipboard.copy_to_clipboard(link).await {
                    Ok(()) => {
                        toast.success(done);
                    }
                    Err(error) => {
                        toast.error(format!("Could not copy the link: {error}"));
                    }
                }
            } else {
                let _ = (link, done, toast);
            }}
        });
    })
}
