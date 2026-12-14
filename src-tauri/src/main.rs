#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use serde::{Deserialize, Serialize};
use tauri::{
    menu::{Menu, MenuItem},
    tray::TrayIconBuilder,
    AppHandle, Emitter, Manager, PhysicalPosition, State,
};

const DEFAULT_API_KEY: &str = "AIzaSyBOti4mM-6x9WDnZIjIeyEU21OpBXqWBgw";

#[derive(Clone, Serialize, Deserialize)]
struct Settings {
    hotkey: String,
    lang_mode: u8, // 0=Auto, 1=Persian, 2=English
    show_pill: bool,
    auto_paste: bool,
    preserve_clipboard: bool,
    direct_type: bool,
    privacy_mode: bool,
    pill_pos: u8, // 0=Bottom, 1=Top
    theme_id: u8, // 0=Blue, 1=Emerald, 2=Purple
    mic_gain_pct: u16,
    paste_delay_ms: u64,
    custom_api_key: String,
    proxy_url: String,
    snippets: String,
    total_words: u64,
    total_requests: u64,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            hotkey: "F9".into(),
            lang_mode: 0,
            show_pill: true,
            auto_paste: true,
            preserve_clipboard: true,
            direct_type: false,
            privacy_mode: false,
            pill_pos: 0,
            theme_id: 0,
            mic_gain_pct: 100,
            paste_delay_ms: 100,
            custom_api_key: String::new(),
            proxy_url: String::new(),
            snippets: String::new(),
            total_words: 0,
            total_requests: 0,
        }
    }
}

struct SharedState {
    settings: Mutex<Settings>,
    recording: Mutex<bool>,
    busy: Mutex<bool>,
    pcm: Arc<Mutex<Vec<i16>>>,
    last_pcm: Mutex<Vec<i16>>,
    last_text: Mutex<String>,
    history: Mutex<Vec<String>>,
    rec_stop: Arc<AtomicBool>,
}

fn config_dir() -> PathBuf {
    if let Some(proj) = directories::ProjectDirs::from("com", "voicetyper", "VoiceTyper") {
        let dir = proj.config_dir().to_path_buf();
        let _ = fs::create_dir_all(&dir);
        return dir;
    }
    PathBuf::from(".")
}

fn load_settings() -> Settings {
    let p = config_dir().join("settings.json");
    if let Ok(data) = fs::read_to_string(p) {
        if let Ok(s) = serde_json::from_str::<Settings>(&data) {
            return s;
        }
    }
    Settings::default()
}

fn save_settings_disk(s: &Settings) {
    let p = config_dir().join("settings.json");
    if let Ok(json) = serde_json::to_string_pretty(s) {
        let _ = fs::write(p, json);
    }
}

fn log_line(s: &Settings, msg: &str) {
    if s.privacy_mode {
        return;
    }
    let p = config_dir().join("voicetyper.log");
    let _ = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(p)
        .and_then(|mut f| {
            use std::io::Write;
            writeln!(f, "{}", msg)
        });
}

fn position_pill(app: &AppHandle, pos: u8) {
    if let Some(win) = app.get_webview_window("pill") {
        let _ = win.set_shadow(false);
        if let Ok(Some(mon)) = win.primary_monitor() {
            let size = mon.size();
            let scale = mon.scale_factor();
            let w_size = win.outer_size().unwrap_or(tauri::PhysicalSize::new((360.0 * scale) as u32, (72.0 * scale) as u32));
            let x = (size.width as i32 - w_size.width as i32) / 2;
            let y = if pos == 1 {
                (10.0 * scale) as i32
            } else {
                size.height as i32 - w_size.height as i32 - (52.0 * scale) as i32
            };
            let _ = win.set_position(PhysicalPosition::new(x, y));
        }
    }
}

fn start_recording(app: &AppHandle, st: &Arc<SharedState>) {
    if *st.busy.lock().unwrap() || *st.recording.lock().unwrap() {
        return;
    }
    let host = cpal::default_host();
    let Some(device) = host.default_input_device() else {
        let _ = app.emit("pill-state", serde_json::json!({ "state": "error", "msg": "No microphone found" }));
        return;
    };

    let default_cfg = match device.default_input_config() {
        Ok(c) => c,
        Err(_) => {
            let _ = app.emit("pill-state", serde_json::json!({ "state": "error", "msg": "Microphone config error" }));
            return;
        }
    };
    let in_rate = default_cfg.sample_rate().0;
    let in_ch = default_cfg.channels() as usize;
    let config: cpal::StreamConfig = default_cfg.into();

    st.pcm.lock().unwrap().clear();
    st.rec_stop.store(false, Ordering::SeqCst);
    *st.recording.lock().unwrap() = true;

    let s_cfg = st.settings.lock().unwrap().clone();
    if s_cfg.show_pill {
        position_pill(app, s_cfg.pill_pos);
        if let Some(w) = app.get_webview_window("pill") {
            let _ = w.show();
        }
        let _ = app.emit("pill-state", serde_json::json!({ "state": "recording", "theme": s_cfg.theme_id }));
    }

    let pcm_ref = Arc::clone(&st.pcm);
    let stop_ref = Arc::clone(&st.rec_stop);
    let app_clone = app.clone();

    std::thread::spawn(move || {
        let mut phase: f64 = 0.0;
        let step: f64 = in_rate as f64 / 16000.0;
        let stream = device.build_input_stream(
            &config,
            move |data: &[f32], _: &cpal::InputCallbackInfo| {
                let frames = data.len() / in_ch;
                if frames == 0 { return; }
                let mut peak: f32 = 0.0;
                if let Ok(mut buf) = pcm_ref.lock() {
                    while (phase as usize) < frames {
                        let idx = (phase as usize) * in_ch;
                        let mut sum = 0.0f32;
                        for c in 0..in_ch { sum += data[idx + c]; }
                        let mono = (sum / in_ch as f32).clamp(-1.0, 1.0);
                        peak = peak.max(mono.abs());
                        buf.push((mono * 32767.0) as i16);
                        phase += step;
                    }
                    phase -= frames as f64;
                }
                let lvl = (peak * 2.5).min(1.0);
                let _ = app_clone.emit("audio-level", lvl);
            },
            |_err| {},
            None,
        );
        if let Ok(s) = stream {
            if s.play().is_ok() {
                while !stop_ref.load(Ordering::SeqCst) {
                    std::thread::sleep(Duration::from_millis(30));
                }
            }
        }
    });
}

fn stop_recording(app: &AppHandle, st: &Arc<SharedState>, cancel: bool) {
    if !*st.recording.lock().unwrap() {
        return;
    }
    *st.recording.lock().unwrap() = false;
    st.rec_stop.store(true, Ordering::SeqCst);

    if cancel {
        let _ = app.emit("pill-state", serde_json::json!({ "state": "hidden" }));
        return;
    }

    let raw = st.pcm.lock().unwrap().clone();
    if raw.len() < 8000 {
        let _ = app.emit("pill-state", serde_json::json!({ "state": "hidden" }));
        return;
    }

    *st.last_pcm.lock().unwrap() = raw.clone();
    *st.busy.lock().unwrap() = true;
    let _ = app.emit("pill-state", serde_json::json!({ "state": "processing" }));

    let app_c = app.clone();
    let st_c = Arc::clone(st);
    std::thread::spawn(move || process_audio(&app_c, &st_c, raw));
}

fn process_audio(app: &AppHandle, st: &Arc<SharedState>, mut samples: Vec<i16>) {
    let cfg = st.settings.lock().unwrap().clone();
    if cfg.mic_gain_pct > 100 {
        let mult = cfg.mic_gain_pct as f32 / 100.0;
        for s in &mut samples {
            *s = ((*s as f32) * mult).clamp(-32768.0, 32767.0) as i16;
        }
    }

    let mut bytes = Vec::with_capacity(samples.len() * 2);
    for s in samples {
        bytes.extend_from_slice(&s.to_le_bytes());
    }

    let key = if cfg.custom_api_key.trim().is_empty() {
        DEFAULT_API_KEY.to_string()
    } else {
        cfg.custom_api_key.trim().to_string()
    };

    let mut client_builder = reqwest::blocking::Client::builder().timeout(Duration::from_secs(20));
    if !cfg.proxy_url.trim().is_empty() {
        if let Ok(p) = reqwest::Proxy::all(cfg.proxy_url.trim()) {
            client_builder = client_builder.proxy(p);
        }
    }
    let client = client_builder.build().unwrap_or_else(|_| reqwest::blocking::Client::new());

    let recognize = |lang: &str| -> Result<String, String> {
        let url = format!(
            "https://www.google.com/speech-api/v2/recognize?output=json&lang={}&key={}&maxAlternatives=1&client=chromium",
            lang, key
        );
        for attempt in 0..2 {
            let resp = client
                .post(&url)
                .header("Content-Type", "audio/l16; rate=16000; channels=1")
                .body(bytes.clone())
                .send();
            match resp {
                Ok(r) => {
                    if !r.status().is_success() {
                        return Err(format!("API error ({})", r.status().as_u16()));
                    }
                    let body = r.text().unwrap_or_default();
                    let mut out = String::new();
                    for line in body.lines() {
                        if let Ok(v) = serde_json::from_str::<serde_json::Value>(line) {
                            if let Some(t) = v["result"][0]["alternative"][0]["transcript"].as_str() {
                                out = t.to_string();
                            }
                        }
                    }
                    return Ok(out);
                }
                Err(e) => {
                    if attempt == 0 {
                        std::thread::sleep(Duration::from_millis(400));
                        continue;
                    }
                    if e.is_timeout() {
                        return Err("Request timed out".into());
                    }
                    return Err("No internet connection".into());
                }
            }
        }
        Err("Recognition failed".into())
    };

    let result: Result<String, String> = match cfg.lang_mode {
        1 => recognize("fa-IR"),
        2 => recognize("en-US"),
        _ => {
            let fa = recognize("fa-IR");
            let en = recognize("en-US");
            match (fa, en) {
                (Ok(f), Ok(e)) => {
                    if f.chars().any(|c| ('\u{0600}'..='\u{06FF}').contains(&c)) {
                        Ok(f)
                    } else if !e.trim().is_empty() {
                        Ok(e)
                    } else {
                        Ok(f)
                    }
                }
                (Ok(f), Err(_)) if !f.trim().is_empty() => Ok(f),
                (Err(_), Ok(e)) if !e.trim().is_empty() => Ok(e),
                (Err(err), _) => Err(err),
                (_, Err(err)) => Err(err),
            }
        }
    };

    match result {
        Ok(mut text) => {
            text = text.replace('\u{064A}', "\u{06CC}").replace('\u{0643}', "\u{06A9}").trim().to_string();
            if text.is_empty() {
                let _ = app.emit("pill-state", serde_json::json!({ "state": "error", "msg": "No speech detected" }));
            } else {
                *st.last_text.lock().unwrap() = text.clone();
                {
                    let mut s = st.settings.lock().unwrap();
                    s.total_requests += 1;
                    s.total_words += text.split_whitespace().count() as u64;
                    save_settings_disk(&s);
                }
                if !cfg.privacy_mode {
                    let mut h = st.history.lock().unwrap();
                    h.insert(0, text.clone());
                    h.truncate(10);
                }
                paste_text(&text, &cfg);
                let _ = app.emit("pill-state", serde_json::json!({ "state": "hidden" }));
            }
        }
        Err(msg) => {
            log_line(&cfg, &format!("Error: {}", msg));
            let _ = app.emit("pill-state", serde_json::json!({ "state": "error", "msg": msg }));
        }
    }

    *st.busy.lock().unwrap() = false;
}

fn paste_text(text: &str, cfg: &Settings) {
    use enigo::{Direction, Enigo, Key, Keyboard, Settings as EnigoSettings};
    if cfg.direct_type {
        if let Ok(mut enigo) = Enigo::new(&EnigoSettings::default()) {
            let _ = enigo.text(text);
        }
        return;
    }
    if let Ok(mut cb) = arboard::Clipboard::new() {
        let prev = if cfg.preserve_clipboard { cb.get_text().ok() } else { None };
        let _ = cb.set_text(text.to_string());
        if cfg.auto_paste {
            std::thread::sleep(Duration::from_millis(cfg.paste_delay_ms));
            if let Ok(mut enigo) = Enigo::new(&EnigoSettings::default()) {
                let _ = enigo.key(Key::Control, Direction::Press);
                let _ = enigo.key(Key::Unicode('v'), Direction::Click);
                let _ = enigo.key(Key::Control, Direction::Release);
            }
            if let Some(old) = prev {
                std::thread::sleep(Duration::from_millis(320));
                let _ = cb.set_text(old);
            }
        }
    }
}

#[tauri::command]
fn get_settings(st: State<Arc<SharedState>>) -> Settings {
    st.settings.lock().unwrap().clone()
}

#[tauri::command]
fn save_settings(app: AppHandle, st: State<Arc<SharedState>>, new_settings: Settings) {
    {
        let mut s = st.settings.lock().unwrap();
        *s = new_settings.clone();
        save_settings_disk(&s);
    }
    position_pill(&app, new_settings.pill_pos);
}

#[tauri::command]
fn retry_last(app: AppHandle, st: State<Arc<SharedState>>) {
    let raw = st.last_pcm.lock().unwrap().clone();
    if raw.len() >= 8000 && !*st.busy.lock().unwrap() {
        *st.busy.lock().unwrap() = true;
        let _ = app.emit("pill-state", serde_json::json!({ "state": "processing" }));
        let app_c = app.clone();
        let st_c = Arc::clone(st.inner());
        std::thread::spawn(move || process_audio(&app_c, &st_c, raw));
    }
}

#[tauri::command]
fn hide_pill_window(app: AppHandle) {
    if let Some(w) = app.get_webview_window("pill") {
        let _ = w.hide();
    }
}

#[tauri::command]
fn close_settings(app: AppHandle) {
    if let Some(w) = app.get_webview_window("settings") {
        let _ = w.hide();
    }
}

fn main() {
    let shared = Arc::new(SharedState {
        settings: Mutex::new(load_settings()),
        recording: Mutex::new(false),
        busy: Mutex::new(false),
        pcm: Arc::new(Mutex::new(Vec::new())),
        last_pcm: Mutex::new(Vec::new()),
        last_text: Mutex::new(String::new()),
        history: Mutex::new(Vec::new()),
        rec_stop: Arc::new(AtomicBool::new(false)),
    });

    let st_setup = Arc::clone(&shared);
    tauri::Builder::default()
        .manage(shared)
        .invoke_handler(tauri::generate_handler![
            get_settings,
            save_settings,
            retry_last,
            hide_pill_window,
            close_settings
        ])
        .setup(move |app| {
            let handle = app.handle().clone();
            let st_hk = Arc::clone(&st_setup);

            // Global hotkey listener (cross-platform Windows & Linux)
            std::thread::spawn(move || {
                let mut down = false;
                let _ = rdev::listen(move |event| {
                    let target = st_hk.settings.lock().unwrap().hotkey.clone();
                    match event.event_type {
                        rdev::EventType::KeyPress(k) => {
                            let name = format!("{:?}", k);
                            if name.eq_ignore_ascii_case(&target) && !down {
                                down = true;
                                if target.eq_ignore_ascii_case("ScrollLock") {
                                    if *st_hk.recording.lock().unwrap() {
                                        stop_recording(&handle, &st_hk, false);
                                    } else {
                                        start_recording(&handle, &st_hk);
                                    }
                                } else {
                                    start_recording(&handle, &st_hk);
                                }
                            } else if k == rdev::Key::Escape && *st_hk.recording.lock().unwrap() {
                                stop_recording(&handle, &st_hk, true);
                            }
                        }
                        rdev::EventType::KeyRelease(k) => {
                            let name = format!("{:?}", k);
                            if name.eq_ignore_ascii_case(&target) && down {
                                down = false;
                                if !target.eq_ignore_ascii_case("ScrollLock") {
                                    stop_recording(&handle, &st_hk, false);
                                }
                            }
                        }
                        _ => {}
                    }
                });
            });

            // System Tray
            let settings_i = MenuItem::with_id(app, "settings", "Settings...", true, None::<&str>)?;
            let quit_i = MenuItem::with_id(app, "quit", "Exit", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&settings_i, &quit_i])?;
            let app_h = app.handle().clone();
            TrayIconBuilder::new()
                .icon(app.default_window_icon().unwrap().clone())
                .menu(&menu)
                .on_menu_event(move |_app, event| match event.id.as_ref() {
                    "settings" => {
                        if let Some(w) = app_h.get_webview_window("settings") {
                            let _ = w.show();
                            let _ = w.set_focus();
                        }
                    }
                    "quit" => std::process::exit(0),
                    _ => {}
                })
                .build(app)?;

            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running Voice Typer");
}
