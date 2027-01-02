// The private browser window for skybrowser.rs, built on WebView2.
// NOT run yet.

use crate::skybrowser_picture::{looks_same, take, Shot}; // the picture for the question
use std::sync::mpsc; // hands the answer back from the window's thread
use std::time::Duration; // how long to wait
use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder}; // making a window
use serde_json::{json, Value}; // DevTools messages
use webview2_com::{take_pwstr, CallDevToolsProtocolMethodCompletedHandler, DevToolsProtocolEventReceivedEventHandler}; // Windows text, and a DevTools answer
use webview2_com::{BasicAuthenticationRequestedEventHandler, ClientCertificateRequestedEventHandler, NavigationStartingEventHandler, NewWindowRequestedEventHandler, PermissionRequestedEventHandler, WebResourceRequestedEventHandler}; // the blocks
use webview2_com::Microsoft::Web::WebView2::Win32::{ICoreWebView2, ICoreWebView2Environment, ICoreWebView2_10, ICoreWebView2_5, COREWEBVIEW2_PERMISSION_STATE_DENY, COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL}; // WebView2 itself
use wv2_core::{Interface, PWSTR}; // asking for newer features, and Windows text
use wv2_core::HSTRING; // Windows text

// The first part is what Tauri passes by itself; the last one is Opensky's WebRTC rule.
const BROWSER_SWITCHES: &str = "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection --force-webrtc-ip-handling-policy=disable_non_proxied_udp";

// Opens a hidden window that keeps nothing and stays on one site.
pub fn open(app: &AppHandle, address: &str) -> Result<WebviewWindow, String> {
    let safe = crate::skybrowser_commands::browser_url(address).ok_or("refused")?; // safe https only
    let url = tauri::Url::parse(&safe).map_err(|_| "refused")?;
    let origin = url.origin().ascii_serialization(); // the one allowed site
    let title = origin.clone(); // the page cannot choose the title
    let blank = tauri::Url::parse("about:blank").map_err(|_| "load")?; // start empty, so the blocks are in place before the site
    let site = origin.clone(); // for the request blocks
    let data = app.path().app_local_data_dir().map_err(|_| "load")?.join("sky-browser"); // its own folder: other browser switches need one
    let window = WebviewWindowBuilder::new(app, "sky-browser", WebviewUrl::External(blank))
        .title(title)
        .data_directory(data) // kept apart from the island's own web view
        .additional_browser_args(BROWSER_SWITCHES) // WebRTC may not go around the proxy
        .visible(false) // shown only after the page loaded
        .incognito(true) // no cookies or history are kept
        .devtools(false) // no developer tools
        .on_navigation(move |next| next.as_str() == "about:blank" || crate::skybrowser::same_origin(next.as_str(), &origin)) // never leave the site
        .on_download(|_, _| false) // no downloads
        .build()
        .map_err(|_| "load".to_string())?;
    // No blocks, no page.
    if harden(&window, site).and_then(|()| devtools(&window, "Fetch.enable", HOLD)).and_then(|_| window.navigate(url).map_err(|_| "load".to_string())).is_err() {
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
    watch_pages(core)?; // holds each page back until our content rules are added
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
// `job` holds the 30 second limit and the stop switch. `approve` gets the control's place and role,
// plus a small picture for a click, and returns true only for a yes.
// Left from Opensky: noticing the person's own clicks and keys inside this window while asking.
pub fn perform(window: &WebviewWindow, job: &crate::skybrowser_gate::Job<'_>, origin: &str, action: &str, name: &str, text: Option<&str>, scope: Option<&str>, approve: impl FnOnce(&Value, Option<&Shot>) -> bool) -> Result<(), String> {
    let named = |value: &str| !value.trim().is_empty() && value.chars().count() <= 200 && !value.chars().any(char::is_control);
    if !crate::skybrowser::step_allowed(action, name, text, scope, named) {
        return Err("refused".to_string());
    }
    let started = window.url().map_err(|_| "changed")?; // the page the person will be asked about
    // Still the same visible page, not stopped and not out of time?
    let checkpoint = || -> Result<(), String> {
        job.check("changed")?;
        let same = window.url().is_ok_and(|now| now == started) && crate::skybrowser::same_origin(started.as_str(), origin);
        let seen = window.is_visible().unwrap_or(false) && !window.is_minimized().unwrap_or(true);
        if same && seen { Ok(()) } else { Err("changed".to_string()) }
    };
    checkpoint()?;
    let choice = if action == "select" { text } else { None }; // typed words stay here until approved
    let handle = find(window, action, name, origin, scope, choice)?;
    let result = (|| {
        let info = call(window, &handle, "function () { return this.ready(); }", &[])?;
        checkpoint()?;
        if info.is_null() {
            return Err("ambiguous".to_string());
        }
        // Only a click shows a picture.
        let shot = if action == "click" { Some(picture_of(window, &info)?) } else { None };
        if call(window, &handle, "function () { return this.current(); }", &[])? != true {
            return Err("changed".to_string());
        }
        checkpoint()?;
        let yes = approve(&info, shot.as_ref());
        job.check("changed")?; // stopped or too late while asking
        if !yes {
            return Err("cancelled".to_string());
        }
        checkpoint()?;
        if let Some(old) = &shot {
            if !looks_same(old, &picture_of(window, &info)?) {
                return Err("changed".to_string()); // not what the person saw
            }
        }
        checkpoint()?; // the last look before acting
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

// The small picture around the control that `ready` described.
fn picture_of(window: &WebviewWindow, info: &Value) -> Result<Shot, String> {
    let number = |key: &str| info[key].as_f64().ok_or_else(|| "changed".to_string());
    let control = (number("x")?, number("y")?, number("width")?, number("height")?);
    take(window, control, (number("viewportWidth")?, number("viewportHeight")?))
}

// ---- Extra content rules: added to the site's own page headers, as Opensky does. ----

// No embedded pages, background workers or plug-ins; forms and live connections stay on the site.
const LIMITS: &str = "frame-src 'none'; worker-src 'none'; object-src 'none'; base-uri 'self'; form-action 'self'; connect-src 'self'";
// Which answers WebView2 must hold back for us: only whole pages, once the headers have arrived.
const HOLD: &str = r#"{"patterns":[{"urlPattern":"*","resourceType":"Document","requestStage":"Response"}]}"#;

// Must this held answer be given our rules? Redirects and failed loads carry no page.
fn has_page(paused: &Value) -> bool {
    let status = paused["responseStatusCode"].as_u64().unwrap_or(0); // 0 = there is no answer
    status != 0 && !(300..400).contains(&status) // a real page
}

// The answer handed to the page: the same status and headers, plus our rules, plus the body.
fn with_limits(paused: &Value, body: &Value) -> Option<Value> {
    use base64::Engine; // turns bytes into text
    let text = body["body"].as_str()?; // the page itself
    let coded = if body["base64Encoded"] == true { text.to_string() } else { base64::engine::general_purpose::STANDARD.encode(text) }; // DevTools wants base64
    let mut headers: Vec<Value> = paused["responseHeaders"].as_array().cloned().unwrap_or_default(); // the site's headers
    headers.retain(|header| { // the body is already unpacked, so these would be wrong
        let name = header["name"].as_str().unwrap_or("").to_ascii_lowercase(); // headers ignore capitals
        !["content-encoding", "content-length", "transfer-encoding"].contains(&name.as_str()) // keep the others
    }); // end of the filter
    headers.push(json!({"name": "Content-Security-Policy", "value": LIMITS})); // a second policy only ever tightens
    Some(json!({"requestId": paused["requestId"], "responseCode": paused["responseStatusCode"], "responseHeaders": headers, "body": coded}))
}

// Sends a DevTools command from the window's own thread, without waiting here.
unsafe fn tell(core: &ICoreWebView2, method: &str, params: &Value, then: impl FnOnce(bool, String) + 'static) {
    let handler = CallDevToolsProtocolMethodCompletedHandler::create(Box::new(move |result, answer| {
        then(result.is_ok(), answer); // pass the outcome on
        Ok(()) // nothing to report to Windows
    })); // end of the answer handler
    let _ = core.CallDevToolsProtocolMethod(&HSTRING::from(method), &HSTRING::from(params.to_string()), &handler); // unanswered pages stay held
}

// Deals with one held page: adds the rules, or refuses the page if that cannot be done.
unsafe fn release(core: ICoreWebView2, paused: Value) {
    let id = json!({"requestId": paused["requestId"]}); // names the held request
    if !has_page(&paused) { // a redirect or a failure
        return tell(&core, "Fetch.continueRequest", &id, |_, _| {}); // let it go on
    }
    let again = core.clone(); // for the second command
    tell(&core, "Fetch.getResponseBody", &id.clone(), move |worked, answer| { // fetch the page text
        let changed = serde_json::from_str(&answer).ok().filter(|_| worked).and_then(|body| with_limits(&paused, &body)); // add the rules
        // Safety: this runs on the same thread that owns the web view.
        unsafe {
            match changed {
                Some(page) => tell(&again, "Fetch.fulfillRequest", &page, |_, _| {}), // hand over the stricter page
                None => tell(&again, "Fetch.failRequest", &json!({"requestId": id["requestId"], "errorReason": "BlockedByClient"}), |_, _| {}), // no rules, no page
            }
        }
    }); // end of the body request
}

// Listens for held pages.
unsafe fn watch_pages(core: &ICoreWebView2) -> wv2_core::Result<()> {
    let mut token = 0i64; // Windows' receipt; we never unregister
    let receiver = core.GetDevToolsProtocolEventReceiver(&HSTRING::from("Fetch.requestPaused"))?; // the event we want
    receiver.add_DevToolsProtocolEventReceived(&DevToolsProtocolEventReceivedEventHandler::create(Box::new(|core, args| {
        let (Some(core), Some(args)) = (core, args) else { return Ok(()) }; // nothing to work with
        let mut text = PWSTR::null(); // the event as JSON text
        args.ParameterObjectAsJson(&mut text)?; // Windows fills it in
        if let Ok(paused) = serde_json::from_str(&take_pwstr(text)) { // readable
            release(core, paused); // deal with it
        }
        Ok(()) // done
    })), &mut token)?; // registered
    Ok(()) // listening
}

#[cfg(test)]
mod tests {
    use super::*; // the code above

    #[test]
    fn adds_the_rules_to_a_page() {
        let paused = json!({"requestId": "1", "responseStatusCode": 200, "responseHeaders": [{"name": "Content-Length", "value": "2"}, {"name": "content-security-policy", "value": "a"}]}); // a held page
        let page = with_limits(&paused, &json!({"body": "hi", "base64Encoded": false})).unwrap(); // add the rules
        assert_eq!(page["body"], "aGk="); // "hi" in base64
        assert_eq!(page["responseHeaders"].as_array().unwrap().len(), 2); // length dropped, ours added
        assert_eq!(page["responseHeaders"][0]["value"], "a"); // the site's rules stay
        assert!(has_page(&paused) && !has_page(&json!({"responseStatusCode": 302}))); // redirects pass
    }
}
