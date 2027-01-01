// The private browser window for skybrowser.rs, built on WebView2.
// NOT run yet. Left to do: the site's extra content rules (headers) and the WebRTC setting.

use std::sync::mpsc; // hands the answer back from the window's thread
use std::time::Duration; // how long to wait
use tauri::{AppHandle, WebviewUrl, WebviewWindow, WebviewWindowBuilder}; // making a window
use serde_json::{json, Value}; // DevTools messages
use webview2_com::{take_pwstr, CallDevToolsProtocolMethodCompletedHandler}; // Windows text, and a DevTools answer
use webview2_com::{BasicAuthenticationRequestedEventHandler, ClientCertificateRequestedEventHandler, NavigationStartingEventHandler, NewWindowRequestedEventHandler, PermissionRequestedEventHandler, WebResourceRequestedEventHandler}; // the blocks
use webview2_com::Microsoft::Web::WebView2::Win32::{ICoreWebView2, ICoreWebView2Environment, ICoreWebView2_10, ICoreWebView2_5, COREWEBVIEW2_PERMISSION_STATE_DENY, COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL}; // WebView2 itself
use wv2_core::{Interface, PWSTR}; // asking for newer features, and Windows text
use wv2_core::HSTRING; // Windows text

// Opens a hidden window that keeps nothing and stays on one site.
pub fn open(app: &AppHandle, address: &str) -> Result<WebviewWindow, String> {
    let safe = crate::skybrowser_commands::browser_url(address).ok_or("refused")?; // safe https only
    let url = tauri::Url::parse(&safe).map_err(|_| "refused")?;
    let origin = url.origin().ascii_serialization(); // the one allowed site
    let title = origin.clone(); // the page cannot choose the title
    let blank = tauri::Url::parse("about:blank").map_err(|_| "load")?; // start empty, so the blocks are in place before the site
    let site = origin.clone(); // for the request blocks
    let window = WebviewWindowBuilder::new(app, "sky-browser", WebviewUrl::External(blank))
        .title(title)
        .visible(false) // shown only after the page loaded
        .incognito(true) // no cookies or history are kept
        .devtools(false) // no developer tools
        .on_navigation(move |next| next.as_str() == "about:blank" || crate::skybrowser::same_origin(next.as_str(), &origin)) // never leave the site
        .on_download(|_, _| false) // no downloads
        .build()
        .map_err(|_| "load".to_string())?;
    // No blocks, no page.
    if harden(&window, site).and_then(|()| window.navigate(url).map_err(|_| "load".to_string())).is_err() {
        let _ = window.destroy();
        return Err("load".to_string());
    }
    Ok(window)
}

// The safety blocks of Opensky's browser/index.js: no permissions, pop-ups, sign-in boxes, certificates,
// embedded pages or requests to other sites. Must not be called on the main thread.
fn harden(window: &WebviewWindow, origin: String) -> Result<(), String> {
    let (send, receive) = mpsc::channel(); // did it work?
    window
        .with_webview(move |webview| {
            let environment = webview.environment(); // makes the "refused" answers
            // Safety: runs on the thread that owns the web view, with live objects.
            let done = unsafe { webview.controller().CoreWebView2().and_then(|core| block(&core, environment, origin)) };
            let _ = send.send(done.is_ok());
        })
        .map_err(|_| "load".to_string())?;
    match receive.recv_timeout(Duration::from_secs(10)) {
        Ok(true) => Ok(()),
        _ => Err("load".to_string()),
    }
}

// Registers each block. Any failure stops the whole window.
unsafe fn block(core: &ICoreWebView2, environment: ICoreWebView2Environment, origin: String) -> wv2_core::Result<()> {
    let mut token = 0i64; // Windows' receipt for a registration; we never unregister
    // Camera, microphone, location, notifications, clipboard ...: all refused.
    core.add_PermissionRequested(&PermissionRequestedEventHandler::create(Box::new(|_, args| {
        args.map_or(Ok(()), |a| a.SetState(COREWEBVIEW2_PERMISSION_STATE_DENY))
    })), &mut token)?;
    // No pop-up windows.
    core.add_NewWindowRequested(&NewWindowRequestedEventHandler::create(Box::new(|_, args| {
        args.map_or(Ok(()), |a| a.SetHandled(true))
    })), &mut token)?;
    // No embedded pages.
    core.add_FrameNavigationStarting(&NavigationStartingEventHandler::create(Box::new(|_, args| {
        args.map_or(Ok(()), |a| a.SetCancel(true))
    })), &mut token)?;
    // No sign-in box of the server.
    core.cast::<ICoreWebView2_10>()?.add_BasicAuthenticationRequested(&BasicAuthenticationRequestedEventHandler::create(Box::new(|_, args| {
        args.map_or(Ok(()), |a| a.SetCancel(true))
    })), &mut token)?;
    // Never offer a personal certificate.
    core.cast::<ICoreWebView2_5>()?.add_ClientCertificateRequested(&ClientCertificateRequestedEventHandler::create(Box::new(|_, args| {
        args.map_or(Ok(()), |a| {
            a.SetCancel(true)?;
            a.SetHandled(true)
        })
    })), &mut token)?;
    // Requests to any other site get "403 refused" instead of leaving the PC.
    core.AddWebResourceRequestedFilter(&HSTRING::from("*"), COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL)?;
    core.add_WebResourceRequested(&WebResourceRequestedEventHandler::create(Box::new(move |_, args| {
        let Some(args) = args else { return Ok(()) };
        let mut address = PWSTR::null(); // where it wants to go
        args.Request()?.Uri(&mut address)?;
        if !crate::skybrowser::same_origin(&take_pwstr(address), &origin) {
            let refused = environment.CreateWebResourceResponse(None, 403, &HSTRING::from("Blocked"), &HSTRING::new())?;
            args.SetResponse(&refused)?;
        }
        Ok(())
    })), &mut token)?;
    Ok(())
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
// A DevTools command with JSON in and out.
fn send(window: &WebviewWindow, method: &str, params: Value) -> Result<Value, String> {
    let answer = devtools(window, method, &params.to_string())?;
    serde_json::from_str(&answer).map_err(|_| "changed".to_string())
}

// Puts the script in a private world and finds the control. Gives back its handle.
// Every value is passed as data, never as script text. `choice` is only for a menu.
pub fn find(window: &WebviewWindow, action: &str, name: &str, origin: &str, scope: Option<&str>, choice: Option<&str>) -> Result<String, String> {
    let tree = send(window, "Page.getFrameTree", json!({}))?; // the top frame
    let world = send(window, "Page.createIsolatedWorld", json!({"frameId": tree["frameTree"]["frame"]["id"], "worldName": "Islet controls"}))?; // the page cannot see it
    let arguments: Vec<Value> = [json!(action), json!(name), json!(origin), json!(scope), json!(choice)]
        .into_iter().map(|value| json!({ "value": value })).collect();
    let found = send(window, "Runtime.callFunctionOn", json!({
        "executionContextId": world["executionContextId"],
        "functionDeclaration": crate::skybrowser::LOCATE,
        "arguments": arguments,
    }))?;
    let result = &found["result"];
    match result["objectId"].as_str() {
        Some(handle) if result["subtype"] != "error" => Ok(handle.to_string()),
        _ => Err("ambiguous".to_string()), // none, or more than one
    }
}

// Calls one method of the found control: ready, current, commit or release.
pub fn call(window: &WebviewWindow, handle: &str, function: &str, values: &[Value]) -> Result<Value, String> {
    let arguments: Vec<Value> = values.iter().map(|value| json!({ "value": value })).collect();
    let answer = send(window, "Runtime.callFunctionOn", json!({
        "objectId": handle,
        "functionDeclaration": function,
        "arguments": arguments,
        "returnByValue": true,
        "awaitPromise": true,
    }))?;
    if !answer["exceptionDetails"].is_null() {
        return Err("changed".to_string()); // the script failed
    }
    Ok(answer["result"]["value"].clone())
}

// Runs one step: find, wait until steady, ask the person, check again, then act once.
// `approve` gets the control's place and role and returns true only for a yes.
// Left from Opensky: the picture in the card and comparing it after the answer.
pub fn perform(window: &WebviewWindow, origin: &str, action: &str, name: &str, text: Option<&str>, scope: Option<&str>, approve: impl FnOnce(&Value) -> bool) -> Result<(), String> {
    let named = |value: &str| !value.trim().is_empty() && value.chars().count() <= 200 && !value.chars().any(char::is_control);
    if !crate::skybrowser::step_allowed(action, name, text, scope, named) {
        return Err("refused".to_string());
    }
    let choice = if action == "select" { text } else { None }; // typed words stay here until approved
    let handle = find(window, action, name, origin, scope, choice)?;
    let result = (|| {
        let info = call(window, &handle, "function () { return this.ready(); }", &[])?;
        if info.is_null() {
            return Err("ambiguous".to_string());
        }
        if !approve(&info) {
            return Err("cancelled".to_string());
        }
        if call(window, &handle, "function () { return this.current(); }", &[])? != true {
            return Err("changed".to_string()); // not what the person saw
        }
        let until = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_err(|_| "changed")?.as_millis() as u64 + 500; // act within half a second
        match call(window, &handle, "function (words, until) { return this.commit(words, until); }", &[json!(text), json!(until)]) {
            Ok(Value::Bool(true)) => Ok(()),
            Ok(Value::Bool(false)) => Err("changed".to_string()), // the page was left alone
            _ => Err("unconfirmed".to_string()), // it may have happened: never repeat
        }
    })();
    let _ = call(window, &handle, "function () { this.release(); }", &[]); // always tidy up
    result
}