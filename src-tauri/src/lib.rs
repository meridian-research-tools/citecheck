//! CiteCheck Tauri v2 backend (v1.0.2).
//! Supports Portable Mode (when `portable.flag` or `Data/` sits next to the executable)
//! and Microsoft Store MSIX / standard installed mode (when no `portable.flag` exists,
//! storing `settings.json` and `cache.sqlite` under `%LOCALAPPDATA%`).

use citecheck_core::csl::{format_all_csl, format_result_csl, CslStyle};
use citecheck_core::export::{self, Lang};
use citecheck_core::{analyze, analyze_folder, AnalysisOptions, AnalysisReport, BatchFileSummary};
use citecheck_parser::{parse_file, parse_text, ParsedDocument};
use citecheck_providers::{build, Cache, ProviderSettings};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Emitter, Manager, State};

pub const APP_VERSION: &str = "1.0.2";

pub const SUPPORTED_LANGS: &[&str] = &[
    "en", "tr", "fr", "ru", "pt", "zh", "ja", "ko", "fa", "es", "de",
];

pub fn normalize_locale_tag(tag: &str) -> &'static str {
    let primary = tag
        .trim()
        .split(['-', '_', '.', '@'])
        .next()
        .unwrap_or("")
        .to_ascii_lowercase();
    for &code in SUPPORTED_LANGS {
        if primary == code {
            return code;
        }
    }
    "en"
}

pub fn detect_os_locale() -> &'static str {
    #[cfg(target_os = "windows")]
    {
        extern "system" {
            fn GetUserDefaultUILanguage() -> u16;
        }
        let lang_id = unsafe { GetUserDefaultUILanguage() };
        let primary = lang_id & 0x3ff;
        match primary {
            0x09 => "en",
            0x1f => "tr",
            0x0c => "fr",
            0x19 => "ru",
            0x16 => "pt",
            0x04 => "zh",
            0x11 => "ja",
            0x12 => "ko",
            0x29 => "fa",
            0x0a => "es",
            0x07 => "de",
            _ => "en",
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        for var in ["LC_ALL", "LC_MESSAGES", "LANG"] {
            if let Ok(val) = std::env::var(var) {
                if !val.trim().is_empty() {
                    return normalize_locale_tag(&val);
                }
            }
        }
        "en"
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppSettings {
    pub mailto: Option<String>,
    pub openalex_api_key: Option<String>,
    #[serde(default = "default_true")]
    pub use_openalex: bool,
    #[serde(default = "default_true")]
    pub use_pubmed: bool,
    #[serde(default = "default_true")]
    pub use_datacite: bool,
    #[serde(default = "default_theme")]
    pub theme: String,
    #[serde(default = "default_font_size")]
    pub font_size: String,
    #[serde(default = "default_csl_style")]
    pub csl_style: String,
}

fn default_true() -> bool {
    true
}
fn default_theme() -> String {
    "light".into()
}
fn default_font_size() -> String {
    "normal".into()
}
fn default_csl_style() -> String {
    "apa7".into()
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            mailto: None,
            openalex_api_key: None,
            use_openalex: true,
            use_pubmed: true,
            use_datacite: true,
            theme: default_theme(),
            font_size: default_font_size(),
            csl_style: default_csl_style(),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct ProgressEvent {
    pub done: usize,
    pub total: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct AnalysisOutcome {
    pub report: AnalysisReport,
    pub batch_files: Vec<BatchFileSummary>,
    pub cache_hits: usize,
    pub network_requests: usize,
}

pub struct AppState {
    pub data_dir: PathBuf,
    pub cache: Arc<Cache>,
    pub settings: Mutex<AppSettings>,
    pub last_report: Mutex<Option<AnalysisReport>>,
    pub last_batch_files: Mutex<Vec<BatchFileSummary>>,
    pub cancel_flag: Arc<AtomicBool>,
}

/// Resolves data directory:
/// 1. If `portable.flag` file or `Data/` directory exists next to executable -> `<exe_dir>/Data` (Portable Mode)
/// 2. Otherwise (e.g. Microsoft Store MSIX where installation directory is read-only) -> `<app_local_data_dir>` (%LOCALAPPDATA%).
pub fn resolve_data_dir(app_local_data: Option<PathBuf>) -> PathBuf {
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            let portable_dir = dir.join("Data");
            let portable_flag = dir.join("portable.flag");
            if portable_flag.is_file() || portable_dir.is_dir() {
                if std::fs::create_dir_all(&portable_dir).is_ok() {
                    return portable_dir;
                }
            }
        }
    }
    let dir = app_local_data.unwrap_or_else(|| {
        std::env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(std::env::temp_dir)
            .join("CiteCheck")
    });
    let _ = std::fs::create_dir_all(&dir);
    dir
}

fn settings_path(data_dir: &Path) -> PathBuf {
    data_dir.join("settings.json")
}

fn load_settings_from_disk(data_dir: &Path) -> AppSettings {
    let p = settings_path(data_dir);
    std::fs::read_to_string(p)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

fn save_settings_to_disk(data_dir: &Path, s: &AppSettings) -> Result<(), String> {
    let p = settings_path(data_dir);
    let json = serde_json::to_string_pretty(s).map_err(|e| e.to_string())?;
    std::fs::write(p, json).map_err(|e| e.to_string())
}

fn build_provider_set(state: &AppState) -> Result<citecheck_providers::ProviderSet, String> {
    let settings = state.settings.lock().map_err(|e| e.to_string())?.clone();
    build(
        &ProviderSettings {
            mailto: settings.mailto,
            openalex_api_key: settings.openalex_api_key,
            use_openalex: settings.use_openalex,
            use_pubmed: settings.use_pubmed,
            use_datacite: settings.use_datacite,
        },
        Some(state.cache.clone()),
    )
}

fn execute_analysis(
    doc: ParsedDocument,
    offline: bool,
    state: &AppState,
    on_progress: impl Fn(usize, usize),
) -> Result<AnalysisOutcome, String> {
    state.cancel_flag.store(false, Ordering::SeqCst);
    let pset = build_provider_set(state)?;
    let opts = AnalysisOptions {
        offline,
        secondary_retraction_check: true,
    };
    let cancel = state.cancel_flag.clone();
    let report = analyze(&doc, &pset.as_refs(), &opts, &mut |done, total| {
        on_progress(done, total);
        !cancel.load(Ordering::SeqCst)
    });
    if let Ok(mut last) = state.last_report.lock() {
        *last = Some(report.clone());
    }
    if let Ok(mut bf) = state.last_batch_files.lock() {
        bf.clear();
    }
    Ok(AnalysisOutcome {
        report,
        batch_files: vec![],
        cache_hits: pset.cache_hits(),
        network_requests: pset.network_requests(),
    })
}

fn execute_folder_analysis(
    folder: &Path,
    offline: bool,
    state: &AppState,
    on_progress: impl Fn(usize, usize),
) -> Result<AnalysisOutcome, String> {
    state.cancel_flag.store(false, Ordering::SeqCst);
    let pset = build_provider_set(state)?;
    let opts = AnalysisOptions {
        offline,
        secondary_retraction_check: true,
    };
    let cancel = state.cancel_flag.clone();
    let batch = analyze_folder(folder, &pset.as_refs(), &opts, &mut |done, total| {
        on_progress(done, total);
        !cancel.load(Ordering::SeqCst)
    })?;
    if let Ok(mut last) = state.last_report.lock() {
        *last = Some(batch.combined.clone());
    }
    if let Ok(mut bf) = state.last_batch_files.lock() {
        *bf = batch.files.clone();
    }
    Ok(AnalysisOutcome {
        report: batch.combined,
        batch_files: batch.files,
        cache_hits: pset.cache_hits(),
        network_requests: pset.network_requests(),
    })
}

#[tauri::command]
async fn analyze_file(
    path: String,
    offline: bool,
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
) -> Result<AnalysisOutcome, String> {
    let st = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let p = Path::new(&path);
        if p.is_dir() {
            return execute_folder_analysis(p, offline, &st, |done, total| {
                let _ = app.emit("progress", ProgressEvent { done, total });
            });
        }
        let doc = parse_file(p).map_err(|e| e.to_string())?;
        execute_analysis(doc, offline, &st, |done, total| {
            let _ = app.emit("progress", ProgressEvent { done, total });
        })
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn analyze_folder_cmd(
    path: String,
    offline: bool,
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
) -> Result<AnalysisOutcome, String> {
    let st = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        execute_folder_analysis(Path::new(&path), offline, &st, |done, total| {
            let _ = app.emit("progress", ProgressEvent { done, total });
        })
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn analyze_text(
    text: String,
    offline: bool,
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
) -> Result<AnalysisOutcome, String> {
    let st = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let doc = parse_text(&text);
        execute_analysis(doc, offline, &st, |done, total| {
            let _ = app.emit("progress", ProgressEvent { done, total });
        })
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
fn cancel_analysis(state: State<'_, Arc<AppState>>) {
    state.cancel_flag.store(true, Ordering::SeqCst);
}

#[tauri::command]
fn get_settings(state: State<'_, Arc<AppState>>) -> Result<AppSettings, String> {
    state.settings.lock().map(|s| s.clone()).map_err(|e| e.to_string())
}

#[tauri::command]
fn save_settings(settings: AppSettings, state: State<'_, Arc<AppState>>) -> Result<(), String> {
    save_settings_to_disk(&state.data_dir, &settings)?;
    if let Ok(mut s) = state.settings.lock() {
        *s = settings;
    }
    Ok(())
}

#[tauri::command]
fn get_os_locale() -> String {
    detect_os_locale().to_string()
}

#[tauri::command]
fn clear_cache(state: State<'_, Arc<AppState>>) -> usize {
    state.cache.clear()
}

#[tauri::command]
fn data_dir(state: State<'_, Arc<AppState>>) -> String {
    state.data_dir.to_string_lossy().to_string()
}

#[tauri::command]
fn export_text(kind: String, lang: String, state: State<'_, Arc<AppState>>) -> Result<String, String> {
    let guard = state.last_report.lock().map_err(|e| e.to_string())?;
    let rep = guard.as_ref().ok_or_else(|| "No report available".to_string())?;
    let l = Lang::parse(&lang);
    Ok(match kind.as_str() {
        "markdown" => export::to_markdown(rep, l),
        "html" => export::to_html(rep, l),
        "csv" => export::to_csv(rep, l),
        "json" => serde_json::to_string_pretty(rep).map_err(|e| e.to_string())?,
        "bibtex" => export::bibtex_all(rep),
        "ris" => export::ris_all(rep),
        "csl" => {
            let style_name = state
                .settings
                .lock()
                .map(|s| s.csl_style.clone())
                .unwrap_or_else(|_| "apa7".into());
            let st = CslStyle::parse(&style_name).unwrap_or(CslStyle::Apa7);
            format_all_csl(rep, st)
        }
        other => {
            if let Some(st) = CslStyle::parse(other) {
                format_all_csl(rep, st)
            } else {
                return Err(format!("Unsupported export format: {other}"));
            }
        }
    })
}

#[tauri::command]
fn record_text(id: usize, kind: String, state: State<'_, Arc<AppState>>) -> Result<String, String> {
    let guard = state.last_report.lock().map_err(|e| e.to_string())?;
    let rep = guard.as_ref().ok_or_else(|| "No report available".to_string())?;
    let r = rep
        .results
        .iter()
        .find(|x| x.reference.id == id)
        .ok_or_else(|| "Reference not found".to_string())?;
    Ok(match (kind.as_str(), &r.official) {
        ("bibtex", Some(m)) => export::bibtex_official(m),
        ("bibtex", None) => export::bibtex_reference(&r.reference),
        ("ris", Some(m)) => export::ris_official(m),
        ("ris", None) => export::ris_reference(&r.reference),
        (other, _) => {
            let style = if other == "csl" {
                let sname = state
                    .settings
                    .lock()
                    .map(|s| s.csl_style.clone())
                    .unwrap_or_else(|_| "apa7".into());
                CslStyle::parse(&sname).unwrap_or(CslStyle::Apa7)
            } else {
                CslStyle::parse(other).ok_or_else(|| format!("Unsupported record format: {other}"))?
            };
            format_result_csl(r, style, Some(r.reference.id + 1))
        }
    })
}

#[tauri::command]
fn write_text_file(path: String, content: String) -> Result<(), String> {
    std::fs::write(path, content).map_err(|e| e.to_string())
}

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            let local_data = app.path().app_local_data_dir().ok();
            let data_dir = resolve_data_dir(local_data);
            let cache_path = data_dir.join("cache.sqlite");
            let cache = Cache::open(&cache_path)
                .or_else(|_| Cache::open_in_memory())
                .expect("Failed to initialize SQLite cache");
            let settings = load_settings_from_disk(&data_dir);
            let state = Arc::new(AppState {
                data_dir,
                cache: Arc::new(cache),
                settings: Mutex::new(settings),
                last_report: Mutex::new(None),
                last_batch_files: Mutex::new(Vec::new()),
                cancel_flag: Arc::new(AtomicBool::new(false)),
            });
            app.manage(state);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            analyze_file,
            analyze_folder_cmd,
            analyze_text,
            cancel_analysis,
            get_settings,
            save_settings,
            get_os_locale,
            clear_cache,
            data_dir,
            export_text,
            record_text,
            write_text_file,
        ])
        .run(tauri::generate_context!())
        .expect("error while running CiteCheck");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_persistence_and_local_data_dir_fallback() {
        let dir = std::env::temp_dir().join(format!("citecheck_tauri_test_{}", std::process::id()));
        let resolved = resolve_data_dir(Some(dir.clone()));
        assert_eq!(resolved, dir);
        let s = AppSettings {
            mailto: Some("editor@journal.org".into()),
            openalex_api_key: None,
            use_openalex: true,
            use_pubmed: true,
            use_datacite: true,
            theme: "dark".into(),
            font_size: "large".into(),
            csl_style: "ieee".into(),
        };
        save_settings_to_disk(&dir, &s).unwrap();
        let loaded = load_settings_from_disk(&dir);
        assert_eq!(loaded.mailto.as_deref(), Some("editor@journal.org"));
        assert_eq!(loaded.theme, "dark");
        assert_eq!(loaded.font_size, "large");
        assert_eq!(loaded.csl_style, "ieee");

        let state = AppState {
            data_dir: dir.clone(),
            cache: Arc::new(Cache::open_in_memory().unwrap()),
            settings: Mutex::new(loaded),
            last_report: Mutex::new(None),
            last_batch_files: Mutex::new(Vec::new()),
            cancel_flag: Arc::new(AtomicBool::new(false)),
        };
        let doc = parse_text("Yılmaz, Ş. (2020). Süt ürünlerinde kalite kontrolü. Gıda Dergisi, 12(1), 10-20.");
        let out = execute_analysis(doc, true, &state, |_, _| {}).unwrap();
        assert_eq!(out.report.summary.total, 1);
        assert!(out.report.offline);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn locale_tag_normalization_supports_11_languages_with_en_fallback() {
        for (input, expected) in [
            ("en-US", "en"),
            ("tr-TR", "tr"),
            ("fr_FR.UTF-8", "fr"),
            ("ru-RU", "ru"),
            ("pt-BR", "pt"),
            ("zh-Hans-CN", "zh"),
            ("ja-JP", "ja"),
            ("ko-KR", "ko"),
            ("fa-IR", "fa"),
            ("es-ES", "es"),
            ("de-DE", "de"),
            ("it-IT", "en"),
            ("ar-SA", "en"),
            ("nl-NL", "en"),
            ("", "en"),
        ] {
            assert_eq!(normalize_locale_tag(input), expected, "input={input}");
        }
        assert!(SUPPORTED_LANGS.contains(&detect_os_locale()));
    }
}
