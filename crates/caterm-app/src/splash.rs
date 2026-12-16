//! Splash screen desktop CATerm: jendela kecil terpisah, tanpa bingkai dan transparan, dengan
//! kartu bersudut bulat (lihat `frontend/static/splash.html`). Port mekanisme CAFramework.
//!
//! Jendela utama dibuat tersembunyi; begitu frontend melapor siap (`splash_ready`) dan splash
//! sudah tampil minimal `SPLASH.min_ms`, jendela utama tampil (maximized) dan splash ditutup.
//! Paling lama `SPLASH.max_ms` sejak splash terlihat, jendela utama tetap ditampilkan walau
//! frontend belum siap. Overlay di dalam halaman (`app.html`) menutupi sisa waktunya bila
//! jendela splash gagal dibuat (mode fallback).

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindowBuilder};

/// Konfigurasi kartu splash (ekuivalen `[splash]` di app.toml CAFramework).
/// CATerm tidak punya app.toml, jadi nilainya didefinisikan di sini.
pub struct SplashInfo {
    pub enabled: bool,
    pub min_ms: u64,
    pub max_ms: u64,
    pub width: u32,
    pub height: u32,
    pub radius: u32,
    pub tagline: &'static str,
    pub brand: &'static str,
    pub by: &'static str,
    pub maximize_main: bool,
}

pub const SPLASH: SplashInfo = SplashInfo {
    enabled: true,
    min_ms: 1200,
    max_ms: 3000,
    width: 560,
    height: 340,
    radius: 20,
    tagline: "Enterprise SSH Manager & Prompt Studio",
    brand: "#ef4444",
    by: "Cecep Azhar - Founder Fathforce Studio",
    maximize_main: true,
};

/// Ruang transparan di sekeliling kartu untuk bayangan CSS (px, per sisi).
const SHADOW_PAD: u32 = 28;

pub const LABEL: &str = "splash";

/// Query string untuk splash.html. Nilai di-encode supaya aman di URL.
pub fn query(app: &tauri::AppHandle, mode: &str) -> String {
    let info = app.package_info();
    let pairs = [
        ("name", info.name.clone()),
        ("version", info.version.to_string()),
        ("tagline", SPLASH.tagline.to_string()),
        ("brand", SPLASH.brand.to_string()),
        ("by", SPLASH.by.to_string()),
        ("radius", SPLASH.radius.to_string()),
        ("pad", SHADOW_PAD.to_string()),
        ("mode", mode.to_string()),
    ];
    pairs
        .iter()
        .map(|(k, v)| format!("{k}={}", encode(v)))
        .collect::<Vec<_>>()
        .join("&")
}

fn encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char)
            }
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

#[derive(Default)]
pub struct SplashState {
    created_at: Mutex<Option<Instant>>,
    shown_at: Mutex<Option<Instant>>,
    ready: AtomicBool,
    finished: AtomicBool,
}

impl SplashState {
    fn since_visible(&self) -> Duration {
        let at = self
            .shown_at
            .lock()
            .ok()
            .and_then(|g| *g)
            .or_else(|| self.created_at.lock().ok().and_then(|g| *g));
        at.map(|t| t.elapsed()).unwrap_or_default()
    }
}

/// Membuat jendela splash (tersembunyi sampai halamannya selesai dimuat) dan memulai
/// pengatur waktu min/max. Mengembalikan `false` bila splash dimatikan / gagal dibuat;
/// pemanggil lalu memakai overlay halaman seperti biasa.
pub fn create(app: &tauri::App) -> bool {
    if !SPLASH.enabled {
        return false;
    }
    let handle = app.handle().clone();
    app.manage(SplashState::default());

    let url = WebviewUrl::App(format!("splash.html?{}", query(&handle, "window")).into());
    let w = f64::from(SPLASH.width + SHADOW_PAD * 2);
    let h = f64::from(SPLASH.height + SHADOW_PAD * 2);
    let mut builder = WebviewWindowBuilder::new(&handle, LABEL, url);
    // WebView2 berbagi satu environment per folder data: argumen Chromium splash dan main
    // harus identik, kalau tidak jendela kedua gagal dibuat (lihat window::browser_args).
    if let Some(args) = crate::window::browser_args(app) {
        builder = builder.additional_browser_args(&args);
    }
    let built = builder
        .title(handle.package_info().name.clone())
        .inner_size(w, h)
        .resizable(false)
        .maximizable(false)
        .minimizable(false)
        .decorations(false)
        .transparent(true)
        .shadow(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .center()
        .visible(false)
        .build();
    if let Err(e) = built {
        eprintln!("splash: gagal membuat jendela splash: {e}");
        return false;
    }
    if let Ok(mut g) = handle.state::<SplashState>().created_at.lock() {
        *g = Some(Instant::now());
    }

    // Selesai saat (siap && >= min) atau (>= max).
    let timer = handle.clone();
    tauri::async_runtime::spawn(async move {
        let min = Duration::from_millis(SPLASH.min_ms);
        let max = Duration::from_millis(SPLASH.max_ms);
        // Jaring pengaman bila event page-load splash tidak pernah datang.
        let mut forced_show = false;
        loop {
            tokio::time::sleep(Duration::from_millis(50)).await;
            let st = timer.state::<SplashState>();
            if st.finished.load(Ordering::SeqCst) {
                break;
            }
            let since = st.since_visible();
            if !forced_show
                && st.shown_at.lock().map(|g| g.is_none()).unwrap_or(false)
                && since > Duration::from_millis(1500)
            {
                forced_show = true;
                page_loaded(&timer);
            }
            if (st.ready.load(Ordering::SeqCst) && since >= min) || since >= max {
                finish(&timer);
                break;
            }
        }
    });
    true
}

/// Dipanggil dari `on_page_load` saat splash.html selesai dimuat: tampilkan splash.
pub fn page_loaded(app: &AppHandle) {
    let Some(win) = app.get_webview_window(LABEL) else {
        return;
    };
    let st = app.state::<SplashState>();
    if let Ok(mut g) = st.shown_at.lock() {
        if g.is_some() {
            return;
        }
        *g = Some(Instant::now());
    }
    let _ = win.show();
}

/// Frontend jendela utama sudah siap dipakai.
pub fn ready(app: &AppHandle) {
    if let Some(st) = app.try_state::<SplashState>() {
        st.ready.store(true, Ordering::SeqCst);
    } else {
        show_main(app);
    }
}

/// Teruskan langkah boot ke kartu splash ("Memuat font…", 75).
pub fn step(app: &AppHandle, text: &str, pct: Option<f64>) {
    let Some(win) = app.get_webview_window(LABEL) else {
        return;
    };
    let text = serde_json::to_string(text).unwrap_or_else(|_| "\"\"".into());
    let pct = pct.map_or("null".to_string(), |p| p.clamp(0.0, 100.0).to_string());
    let script = format!("window.catermSplash && window.catermSplash.step({text}, {pct});");
    let _ = win.eval(script);
}

fn show_main(app: &AppHandle) {
    if let Some(main) = app.get_webview_window("main") {
        if SPLASH.maximize_main {
            let _ = main.maximize();
        }
        let _ = main.show();
        let _ = main.set_focus();
    }
}

fn finish(app: &AppHandle) {
    let st = app.state::<SplashState>();
    if st.finished.swap(true, Ordering::SeqCst) {
        return;
    }
    println!(
        "CATERM_SPLASH_MS={} ready={}",
        st.since_visible().as_millis(),
        st.ready.load(Ordering::SeqCst)
    );
    show_main(app);
    if let Some(win) = app.get_webview_window(LABEL) {
        let _ = win.eval("window.catermSplash && window.catermSplash.done();");
        let win2 = win.clone();
        tauri::async_runtime::spawn(async move {
            tokio::time::sleep(Duration::from_millis(260)).await;
            let _ = win2.close();
        });
    }
}

/// Skrip yang disuntikkan ke jendela utama sebelum halaman dimuat, agar `app.html` tahu
/// splash berjalan di jendela terpisah (desktop) dan memakai batas waktu dari konfigurasi.
pub fn init_script(app: &AppHandle, window_mode: bool) -> String {
    let mode = if window_mode { "window" } else { "overlay" };
    format!(
        "window.__CATERM_SPLASH__={{mode:{:?},minMs:{},maxMs:{},enabled:{},width:{},height:{},query:{:?}}};",
        mode,
        SPLASH.min_ms,
        SPLASH.max_ms,
        SPLASH.enabled,
        SPLASH.width + SHADOW_PAD * 2,
        SPLASH.height + SHADOW_PAD * 2,
        query(app, "overlay")
    )
}
