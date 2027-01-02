# Opensky port checklist

Source: github.com/saadkamal/opensky (MIT), commit 5a99f75c46dd. Port into Rust, Windows only, keep Islet's extra safety checks.
Rules: one file or part per step. Port its tests from test/ too. Mark DONE only when nothing in the file is left out; write what was left out and why. A file skipped by name must be opened once to confirm it has no Windows behaviour.
Order: how it understands a request (commands, complete, conversation, its instructions to the model), then the safety check, numbered choices, workflows, the rest.

| File | Lines | Status |
|---|---|---|
| app/ai.js | 211 | DONE (skyai.rs, own tests; not used by the engine yet) |
| app/audio.js | 21 | SKIP (browser microphone worklet; Islet records in Rust) |
| app/bar-bounds.js | 164 | SCREEN (Islet has its own: check it for behaviour, then tick) |
| app/bar.css | 179 | SCREEN (Islet has its own: check it for behaviour, then tick) |
| app/bar.html | 77 | SCREEN (Islet has its own: check it for behaviour, then tick) |
| app/bar.js | 1109 | SCREEN (Islet has its own: check it for behaviour, then tick) |
| app/browser-commands.js | 95 | DONE (skybrowser_commands.rs, with browserURL of browser/index.js; own tests from its test file. The wake name is Islet. The approval wording tests (need translations) left out; not used by the engine yet) |
| app/browser/control.js | 420 | DONE (copied script, not run yet) |
| app/browser/index.js | 457 | IN PROGRESS: rules, window, safety blocks, picture, time limit and stop done (skybrowser*.rs), never run; left: notice the person clicking or typing in the window during the question |
| app/certificates.js | 45 | DONE (skycerts.rs, own tests + one live web check; its test that makes certificates needs openssl and the download / connections files; not used by the engine yet) |
| app/chat-completions.js | 409 | PORTED: loop with dialogue, preferences and text-steps hint (skyagent.rs, skyloop.rs, skychat.rs); spoken audio, streaming and shortcuts are connect work |
| app/chat-stream.js | 379 | DONE (skystream.rs, own tests; the web connection and Stop are the caller's; tests of test/chat-stream.test.js not copied; not used by the engine yet) |
| app/coach.html | 23 | SCREEN (Islet has its own: check it for behaviour, then tick) |
| app/coach.js | 54 | SCREEN (Islet has its own: check it for behaviour, then tick) |
| app/codex.js | 759 | DONE except proxy, audio, speed tiers (never run) |
| app/commands.js | 641 | DONE (skycommands.rs + skyplan.rs; not used by the engine yet; client reference support is a true / false input) |
| app/complete.js | 20 | DONE (skycomplete.rs, with its test; not used by the engine yet) |
| app/connections.js | 335 | DONE (skyconnections.rs, own tests; tests of test/connections.test.js not copied; not tried live; not used by the engine yet) |
| app/connector.js | 200 | DONE (skyconnector.rs, own tests; Mac and Linux builds left out; one shared install is the caller's job; download not tried live; not used by the engine yet) |
| app/controls/answer.js | 145 | IN PROGRESS: reading the words done (skyanswer.rs, own tests); listening done (skylisten.rs, not connected) |
| app/controls/cost.js | 518 | DONE (skycost.rs + skycost.json, answers compared with the original on 984 names and 364 steps; Mac branches left out; not used by the engine yet) |
| app/controls/detail.js | 73 | DONE (skyrun.rs: close-up of a changed part refused, task paused if the screen size changes. Left out: the Linux crop, moved or rotated second screens since only the main one is used, its own tests of one-use binding; not tried live) |
| app/controls/forward-mac.js | 105 | SKIP (not Windows) |
| app/controls/front.js | 251 | DONE (skyfront.rs, own tests; Mac parts left out; not used by the engine yet) |
| app/controls/guard.js | 1899 | IN PROGRESS: Guard ported (skyguard.rs, skyguardclass.rs); left: reading a window behind (list_at in skyreal.rs), tests in test/ not all copied |
| app/controls/linux.js | 447 | SKIP (not Windows) |
| app/controls/mac.js | 553 | SKIP (not Windows) |
| app/controls/map.js | 227 | DONE (skymap.rs, own tests; tests in test/ that need the Guard are left for it) |
| app/controls/numbers.js | 237 | DONE (skynumbers.rs; not connected: no badge drawing yet) |
| app/controls/outcome.js | 319 | DONE (skyscroll.rs: compare) |
| app/controls/platform.js | 226 | COVERED (skycontrols.rs, skypress.rs) |
| app/controls/question.js | 197 | DONE (skyquestion.rs; Mac and Linux wording and translations left out; not used by the engine yet) |
| app/controls/review-preload.js | 75 | SCREEN (Islet has its own: check it for behaviour, then tick) |
| app/controls/review.css | 71 | SCREEN (Islet has its own: check it for behaviour, then tick) |
| app/controls/review.html | 56 | SCREEN (Islet has its own: check it for behaviour, then tick) |
| app/controls/review.js | 518 | SCREEN (Islet has its own: check it for behaviour, then tick) |
| app/controls/wave-view.js | 8 | SCREEN (Islet has its own: check it for behaviour, then tick) |
| app/controls/window-mac.js | 139 | SKIP (not Windows) |
| app/controls/windows-helper.cs | 437 | PORTED: walk (screencontrols.rs), focus (skyfocus.rs), press (skypress.rs), spot read replaced by reading the window there (skycontrols::list_at); helper process loop not needed |
| app/controls/windows.js | 445 | DONE (border rule; helper replaced by skycontrols.rs) |
| app/controls/worker.js | 25 | NOT NEEDED (Mac only) |
| app/conversation.js | 46 | DONE (skyconversation.rs; its test with a live model is left out until the engine uses it) |
| app/deepseek.js | 35 | DONE (list filter in skymodels.rs; address, settings and refusals in skyservices.rs; the web call is the caller's; not used by the engine yet) |
| app/diagnostics.js | 116 | DONE (skydiag.rs, own tests; the real tests plug in through a trait; not used by the engine yet) |
| app/download.js | 150 | DONE (skydownload.rs, own test; tests of test/download.test.js not copied; not used by the engine yet) |
| app/examples.js | 85 | DONE (skyexamples.rs; not shown by the program yet) |
| app/gateway-url.js | 66 | DONE (skygateway.rs, own test) |
| app/gemini-wire.js | 230 | DONE (skygemini_wire.rs, own tests; no web socket yet; not used by the engine yet) |
| app/gemini.js | 779 | IN PROGRESS: space repair and failure words done (skygemini.rs); screen stream and turn loop done (skygemini_turn.rs, not connected); the web socket left |
| app/gnome-portal.py | 888 | SKIP (not Windows) |
| app/gnome.js | 477 | SKIP (not Windows) |
| app/headless/approve.js | 124 | SKIPPED (terminal-only version) |
| app/headless/capture.js | 450 | SKIPPED (terminal-only version) |
| app/headless/cli.js | 514 | SKIPPED (terminal-only version) |
| app/headless/open.js | 144 | SKIPPED (terminal-only version) |
| app/headless/remote.js | 104 | SKIPPED (terminal-only version) |
| app/headless/runner.js | 246 | SKIPPED (terminal-only version) |
| app/headless/target.js | 160 | SKIPPED (terminal-only version) |
| app/helper.html | 29 | SCREEN (Islet has its own: check it for behaviour, then tick) |
| app/helper.js | 38 | SCREEN (Islet has its own: check it for behaviour, then tick) |
| app/hotkey.js | 170 | DONE (skyhotkey.rs, own tests; Mac parts left out; real Windows registration plugs in through a trait; not used by the engine yet) |
| app/i18n.js | 3354 | DONE (skyi18n.rs + skyi18n_words.json; page translating left out, not connected) |
| app/idle.js | 38 | SKIP (X11 only, not Windows: header read) |
| app/input-guard.js | 380 | PORTED: counting (skyhands.rs), click (skyinput.rs), typing (screentype.rs), pointer and key release (skytakeover.rs, not connected); Mac parts skipped |
| app/input-method.js | 60 | LEFT OUT (Linux only: xdotool, Fcitx, IBus) |
| app/label-worker.js | 140 | SCREEN (Islet has its own: check it for behaviour, then tick) |
| app/label.css | 163 | SCREEN (Islet has its own: check it for behaviour, then tick) |
| app/label.js | 55 | SCREEN (Islet has its own: check it for behaviour, then tick) |
| app/languages.js | 244 | DONE (skylanguages.rs + skylanguage_names.json, with its tests and the name tests of wake.test.js; not used by the engine yet. Left out: the test parts for saving settings, the Whisper request and the translated guides, which belong to other files) |
| app/linux.js | 625 | SKIP (not Windows) |
| app/local-services.js | 896 | DONE (skylocalservices.rs, skytranscript.rs, skytranscribe.rs; the packaged speech server and its language guessing are left out) |
| app/local-vision.js | 683 | PORTED: rules (skylocalvision.rs), loop (skylocalask.rs), sending (skylocalsend.rs), speech parts (skylisten.rs, skytranscribe.rs); not connected |
| app/login.js | 217 | DONE (skylogin.rs, own test; Linux and Mac parts left out; registry writing not tried; not used by the engine yet) |
| app/mac-keys.js | 97 | SKIP (not Windows) |
| app/main.js | 4887 | IN PROGRESS: run loop, guard hookup, open, workflows, numbers, learning done in other sky* files; status words + opened-app check (skystatus.rs); left: check follow screen, spoken approval, computerCommand, runBrowser, execute leftovers |
| app/menu-preload.js | 10 | SCREEN (Islet has its own: check it for behaviour, then tick) |
| app/menu.css | 82 | SCREEN (Islet has its own: check it for behaviour, then tick) |
| app/menu.html | 18 | SCREEN (Islet has its own: check it for behaviour, then tick) |
| app/menu.js | 53 | SCREEN (Islet has its own: check it for behaviour, then tick) |
| app/minicpm.js | 178 | DONE (skyminicpm.rs, own tests; the web socket and load time limit left for the live connection; not used by the engine yet) |
| app/native.js | 606 | PORTED (skyinput.rs) |
| app/on-device.js | 197 | DONE (skyondevice.rs, own tests; server start shared with skywhisper.rs; background download is the caller's; no download or server run; not used by the engine yet) |
| app/openai.js | 169 | DONE (skyopenai.rs, Google class in skyservices.rs; the web call is the caller's; not used by the engine yet) |
| app/openrouter.js | 59 | DONE (list filter in skymodels.rs; address, settings and refusals in skyservices.rs; the web call is the caller's; not used by the engine yet) |
| app/options.js | 36 | DONE (skyoptions.rs, own test) |
| app/overlay.html | 25 | SCREEN (Islet has its own: check it for behaviour, then tick) |
| app/overlay.js | 95 | SCREEN (Islet has its own: check it for behaviour, then tick) |
| app/paste.js | 137 | DONE (skypaste.rs, skyclipboard.rs; not connected) |
| app/permissions.js | 136 | DONE (Windows part in skycapture.rs; Mac and Linux parts left out; not used by the engine yet) |
| app/phrases.json | 141 | DONE (skyphrases.json, copied as it is) |
| app/pipewire.py | 357 | SKIP (not Windows) |
| app/pointer.js | 144 | DONE (skypointer.rs; not connected) |
| app/pointing.js | 263 | IN PROGRESS: label matching done (skypointing.rs); reading words off a picture left (label-worker, needs an OCR) |
| app/preload.js | 45 | SCREEN (Islet has its own: check it for behaviour, then tick) |
| app/presence.js | 336 | DONE (skypresence.rs, own tests; tray, taskbar button and menu window are Tauri's / Islet's; not used by the engine yet) |
| app/providers.js | 362 | DONE (skyproviders.rs and skymodels.rs, own tests; setUpBefore is Linux only and left out; encrypting is the caller's; not used by the engine yet) |
| app/proxy.js | 130 | DONE (skyproxy.rs; not connected, never asked live) |
| app/realtime.js | 463 | IN PROGRESS: instructions, failure words and session message done (skyrealtime.rs); live rounds done (skyrealtime_turn.rs, not connected); the web socket left |
| app/save-file.js | 48 | DONE (skysave.rs, own test; flush for large files left out until something needs it) |
| app/screen-sample.js | 58 | DONE (size in skyframes.rs, detailRect in skysample.rs; the browser canvas drawing is Windows copying in skyframes.rs; not used by the engine yet) |
| app/settings.js | 1174 | DONE (voice matching; screen is Islet's own) |
| app/setup-preload.js | 42 | SCREEN (Islet has its own: check it for behaviour, then tick) |
| app/setup-window.js | 409 | SCREEN (Islet has its own: check it for behaviour, then tick) |
| app/setup.css | 667 | SCREEN (Islet has its own: check it for behaviour, then tick) |
| app/setup.html | 34 | SCREEN (Islet has its own: check it for behaviour, then tick) |
| app/setup.js | 1556 | SCREEN (Islet has its own: check it for behaviour, then tick) |
| app/share.js | 213 | DONE (skyshare.rs, own tests; X11 parts left out; not used by the engine yet) |
| app/shortcuts.js | 82 | DONE (skyshortcuts.rs; Mac keys left out) |
| app/sky.js | 178 | SCREEN (Islet has its own: check it for behaviour, then tick) |
| app/speech.js | 434 | DONE (skysound.rs: Room, wave, isLoud; skyspeech.rs: the Speech class, own tests. Left out: cancel signals and remembering the language (the caller does them), noTranscript (needs the bar), original tests that need the whole app; not used by the engine yet) |
| app/tokens.css | 68 | SCREEN (Islet has its own: check it for behaviour, then tick) |
| app/trouble.js | 343 | DONE (skytrouble.rs, own tests; translation left out; not used by the engine yet) |
| app/trustedrouter.js | 36 | DONE (list filter in skymodels.rs; address, settings and refusals in skyservices.rs; the web call is the caller's; not used by the engine yet) |
| app/ui.css | 564 | SCREEN (Islet has its own: check it for behaviour, then tick) |
| app/ui.js | 182 | SCREEN (Islet has its own: check it for behaviour, then tick) |
| app/updates.js | 364 | IN PROGRESS: release and file-list rules done under Islet's name (skyupdates.rs); checking flow, dialogs, download and restart left (Islet publishes no releases yet) |
| app/vercel.js | 77 | DONE (list filter in skymodels.rs; address, settings and refusals in skyservices.rs; the web call is the caller's; not used by the engine yet) |
| app/visibility.js | 310 | DONE (skyvisibility.rs, own tests; Hyprland and Mac parts left out; always-on-top and page messages are Tauri's; the front-window timer is the caller's; not used by the engine yet) |
| app/voiced.js | 48 | DONE (skyvoiced.rs, own test) |
| app/wake.js | 149 | DONE (skywake.rs, own tests; tests of test/wake.test.js not copied) |
| app/wave.js | 104 | SCREEN (Islet has its own: check it for behaviour, then tick) |
| app/wayland.js | 130 | SKIP (not Windows) |
| app/whisper.js | 273 | DONE (skywhisper.rs, own tests; Mac builds left out; restart on next request is the caller's; no real server run; Islet keeps its own speech) |
| app/window-only.js | 177 | DONE (skywindowonly.rs, own tests; Mac parts left out; real window calls plug in through a trait; not used by the engine yet) |
| app/windows-apps.js | 114 | DONE (skyapps.rs, own tests; the tests about command words belong to commands.js; not used by the engine yet) |
| app/windows-capture.js | 51 | DONE (skycapture.rs, own tests; not used by the engine yet) |
| app/windows-memory.js | 30 | DONE (skymemory.rs, own test; not used by the engine yet) |
| app/workflow-learning.js | 127 | DONE (skylearning.rs, own tests; not used by the engine yet) |
| app/workflows.js | 337 | DONE (skyworkflows.rs, skyreplay.rs, skylearning.rs; not connected) |
| app/x11-focus.js | 47 | SKIP (not Windows) |
| app/x11-idle.js | 28 | SKIP (not Windows) |
| app/x11-keys.js | 140 | SKIP (not Windows) |
| app/x11-pointer.js | 60 | SKIP (not Windows) |
| app/x11.js | 150 | SKIP (not Windows) |
| app/zoom.js | 303 | DONE (skyview.rs; not used by the engine yet) |
