// The private browser window for skybrowser.rs, built on WebView2.
// NOT run yet. Left to do: permission, certificate and sign-in blocks, frame blocking, running a step.

use std::sync::mpsc; // hands the answer back from the window's thread
use std::time::Duration; // how long to wait
use tauri::{AppHandle, WebviewUrl, WebviewWindow, WebviewWindowBuilder}; // making a window
use webview2_com::CallDevToolsProtocolMethodCompletedHandler; // receives a DevTools answer
use wv2_core::HSTRING; // Windows text

// Opens a hidden window that keeps nothing and stays on one site.
pub fn open(app: &AppHandle, address: &str) -> Result<WebviewWindow, String> {
    let safe = crate::skybrowser_commands::browser_url(address).ok_or("refused")?; // safe https only
    let url = tauri::Url::parse(&safe).map_err(|_| "refused")?;
    let origin = url.origin().ascii_serialization(); // the one allowed site
    let title = origin.clone(); // the page cannot choose the title
    WebviewWindowBuilder::new(app, "sky-browser", WebviewUrl::External(url))
        .title(title)
        .visible(false) // shown only after the page loaded
        .incognito(true) // no cookies or history are kept
        .devtools(false) // no developer tools
        .on_navigation(move |next| crate::skybrowser::same_origin(next.as_str(), &origin)) // never leave the site
        .on_download(|_, _| false) // no downloads
        .build()
        .map_err(|_| "load".to_string())
}

// Sends one DevTools command to the window. Must not be called on the main thread.
pub fn devtools(window: &WebviewWindow, method: &str, params: &str) -> Result<String, String> {
    let (send, receive) = mpsc::channel(); // one answer
    let (method, params) = (HSTRING::from(method), HSTRING::from(params));
    window
        .with_webview(move |webview| {
            let done = send.clone(); // for the answer
            let handler = CallDevToolsProtocolMethodCompletedHandler::create(Box::new(move |result, json| {
                let _ = done.send(result.map(|_| json).map_err(|_| "changed".to_string()));
                Ok(())
            }));
            // Safety: runs on the thread that owns the web view, with live objects.
            let sent = unsafe {
                webview.controller().CoreWebView2().and_then(|core| core.CallDevToolsProtocolMethod(&method, &params, &handler))
            };
            if sent.is_err() {
                let _ = send.send(Err("changed".to_string()));
            }
        })
        .map_err(|_| "changed".to_string())?;
    receive.recv_timeout(Duration::from_secs(30)).map_err(|_| "changed".to_string())? // 30 s, as Opensky
}