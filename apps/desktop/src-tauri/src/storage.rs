use crate::agent::executor::AgentMode;
use crate::agent::safety::SafetyConfig;
use crate::cleanup::{CleanupMode, VocabularyEntry};
use crate::injector::{default_app_style_rules, AppStyleRule, AppToneStyle};
use crate::transcribe::ByokConfig;
use anyhow::Result;
use chrono::{NaiveDate, Utc};
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::path::Path;
use std::sync::Mutex;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ShortcutTriggerMode {
    HoldToTalk,
    PressToToggle,
}

impl Default for ShortcutTriggerMode {
    fn default() -> Self {
        Self::PressToToggle
    }
}

/// Visual style of the always-on-top dictation overlay.
/// - `Capsule`: floating pill near the bottom-center of the active monitor.
/// - `Notch`: Dynamic-Island-style pill attached to the top edge of the active monitor.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OverlayStyle {
    Capsule,
    Notch,
}

impl Default for OverlayStyle {
    fn default() -> Self {
        Self::Capsule
    }
}

/// Color scheme of the overlay pill.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OverlayTheme {
    Dark,
    Light,
}

impl Default for OverlayTheme {
    fn default() -> Self {
        Self::Dark
    }
}

/// Which monitor the overlay appears on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum OverlayMonitor {
    /// The monitor the mouse cursor is on (follows you across screens).
    #[default]
    Cursor,
    /// Always the primary monitor.
    Primary,
}

/// Per-app behavior overrides, keyed by executable name (e.g. "slack.exe").
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct AppBehavior {
    pub app_exe: String,
    /// Shortcut does nothing in this app (games, password managers, ...).
    pub disabled: bool,
    /// Press Enter after pasting (send the message in chat apps).
    pub press_enter: bool,
    /// Type the text key by key instead of pasting (apps that block Ctrl+V).
    pub type_text: bool,
    /// Never store dictations made in this app.
    pub skip_history: bool,
    /// Spoken-language override for this app ("" = use the global language).
    pub language: String,
}

/// Longest custom pet image accepted, as a data URL (the UI downsizes to 96px first).
pub const MAX_PET_IMAGE_CHARS: usize = 200_000;

/// Color scheme of the main window (dashboard + setup).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum AppTheme {
    System,
    Light,
    #[default]
    Dark,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct AgentSettings {
    pub mode: AgentMode,
    /// `vendor:model` string (openrouter:*, gemini:*, openai:*, anthropic:*, ollama:*, local:*, demo:scripted).
    pub model_spec: String,
    pub api_key: String,
    pub base_url: String,
    pub max_turns: u32,
    pub confirm_threshold: f32,
    /// When true, speaking via the global hotkey launches an OpenSkydive screen task instead of pasting text.
    pub voice_to_agent: bool,
    pub sensitive_apps: Vec<String>,
}

impl Default for AgentSettings {
    fn default() -> Self {
        let safety = SafetyConfig::default();
        Self {
            mode: AgentMode::DryRun,
            model_spec: "demo:scripted".into(),
            api_key: String::new(),
            base_url: "http://localhost:11434/v1".into(),
            max_turns: 8,
            confirm_threshold: safety.confirm_threshold,
            voice_to_agent: true,
            sensitive_apps: safety.sensitive_apps,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentRunRecord {
    #[serde(default)]
    pub resumable: bool,
    pub id: String,
    pub created_at: String,
    pub task: String,
    pub mode: AgentMode,
    pub model_spec: String,
    pub status: String,
    pub summary: String,
    pub steps_count: u32,
    pub duration_ms: u64,
    pub app_exe: String,
}

// `#[serde(default)]` keeps settings saved by older versions loadable when new fields are
// added (previously a missing field made parsing fail and silently reset every setting,
// including `onboarding_completed`).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct AppSettings {
    pub shortcut: String,
    pub trigger_mode: ShortcutTriggerMode,
    pub trigger_mode_chosen: bool,
    pub active_model_id: String,
    pub cleanup_mode: CleanupMode,
    pub input_device: String,
    pub language: String,
    pub restore_clipboard: bool,
    pub show_capsule_partials: bool,
    pub overlay_style: OverlayStyle,
    pub overlay_theme: OverlayTheme,
    pub app_theme: AppTheme,
    /// Accent color as `#RRGGBB` (live dot, success check, highlights).
    pub accent_color: String,
    /// Companion shown in the overlay: any emoji (e.g. "🐶", "🐱", "🦊"), empty for none.
    pub pet: String,
    /// Custom pet picture as a `data:image/...;base64,` URL; shown instead of the emoji.
    pub pet_image: String,
    pub launch_at_login: bool,
    pub launch_minimized: bool,
    pub onboarding_completed: bool,

    // --- Shortcuts ---
    /// While recording, Esc throws the recording away.
    pub cancel_with_escape: bool,
    /// Optional global shortcut that pastes the last dictation again ("" = off).
    pub paste_last_shortcut: String,

    // --- Recording ---
    /// Stop automatically after this much silence once you've spoken (0 = off).
    pub silence_auto_stop_ms: u32,
    /// Hard limit for one dictation in seconds (0 = no limit).
    pub max_recording_secs: u32,
    /// Start / stop / cancel chimes.
    pub sound_cues: bool,
    /// Chime volume 0-100.
    pub sound_volume: u8,

    // --- Output ---
    /// Append a space after each dictation so the next one doesn't run into it.
    pub add_trailing_space: bool,
    /// "twenty five" -> "25" (one to nine stay words).
    pub numbers_as_digits: bool,
    /// "thumbs up emoji" -> 👍
    pub spoken_emoji: bool,
    /// Whisper only: translate any spoken language into English text.
    pub translate_to_english: bool,
    pub app_behaviors: Vec<AppBehavior>,

    // --- Privacy ---
    pub save_history: bool,
    /// Delete history older than this many days (0 = keep forever).
    pub history_retention_days: u32,

    // --- Overlay placement ---
    pub overlay_monitor: OverlayMonitor,
    /// Extra distance from the screen edge in logical px (moves the capsule up / notch down).
    pub overlay_offset: i32,
    /// 30-100 (%).
    pub overlay_opacity: u8,
    /// How long the "Pasted" confirmation stays on screen.
    pub overlay_hold_ms: u32,
    /// Ask GitHub once per launch whether a newer release exists. Nothing else is sent.
    pub check_for_updates: bool,
    /// Phrases that run several steps.
    pub routines: Vec<crate::agent::routines::Routine>,
    /// Keep listening for "Hey Skydive" on this PC and run what follows.
    pub wake_word: bool,

    pub ollama_url: String,
    pub ollama_model: String,
    pub byok: ByokConfig,
    pub agent: AgentSettings,
}

impl AppSettings {
    /// Clamps user-provided customization values to safe, renderable forms.
    pub fn sanitized(mut self) -> Self {
        let hex = self.accent_color.trim();
        let valid = hex.len() == 7
            && hex.starts_with('#')
            && hex[1..].chars().all(|c| c.is_ascii_hexdigit());
        self.accent_color = if valid {
            hex.to_ascii_uppercase()
        } else {
            "#10B981".into()
        };
        self.pet = self.pet.trim().chars().take(8).collect();
        let img = self.pet_image.trim();
        self.pet_image = if img.starts_with("data:image/") && img.len() <= MAX_PET_IMAGE_CHARS {
            img.to_string()
        } else {
            String::new()
        };
        self.paste_last_shortcut = self.paste_last_shortcut.trim().to_string();
        self.routines = crate::agent::routines::sanitized(std::mem::take(&mut self.routines));
        self.silence_auto_stop_ms = match self.silence_auto_stop_ms {
            0 => 0,
            ms => ms.clamp(500, 10_000),
        };
        self.max_recording_secs = match self.max_recording_secs {
            0 => 0,
            s => s.clamp(10, 1800),
        };
        self.sound_volume = self.sound_volume.min(100);
        self.history_retention_days = self.history_retention_days.min(3650);
        self.overlay_offset = self.overlay_offset.clamp(-200, 600);
        self.overlay_opacity = self.overlay_opacity.clamp(30, 100);
        self.overlay_hold_ms = self.overlay_hold_ms.clamp(300, 10_000);

        // One entry per app, lowercase, and drop entries that override nothing.
        let mut seen = std::collections::HashSet::new();
        self.app_behaviors = self
            .app_behaviors
            .into_iter()
            .map(|mut b| {
                b.app_exe = b.app_exe.trim().to_lowercase();
                b.language = b.language.trim().to_lowercase();
                b
            })
            .filter(|b| {
                !b.app_exe.is_empty()
                    && (b.disabled || b.press_enter || b.type_text || b.skip_history || !b.language.is_empty())
                    && seen.insert(b.app_exe.clone())
            })
            .collect();
        self
    }

    /// Language for dictation in this app: its override, else the global setting.
    pub fn language_for(&self, exe: &str) -> String {
        let b = self.behavior_for(exe);
        if b.language.is_empty() { self.language.clone() } else { b.language }
    }

    /// Behavior overrides for an executable (all off when the app has none).
    pub fn behavior_for(&self, exe: &str) -> AppBehavior {
        let exe = exe.to_lowercase();
        self.app_behaviors
            .iter()
            .find(|b| b.app_exe == exe)
            .cloned()
            .unwrap_or_default()
    }
}

// Older builds always saved hold-to-talk and did not offer a choice in the dashboard.
// Preserve explicit choices and existing paste-only dictation behavior.
fn read_shortcut_preferences(json:&str)->Result<AppSettings>{
    let mut settings:AppSettings=serde_json::from_str(json)?;
    if !settings.trigger_mode_chosen && settings.agent.voice_to_agent {
        settings.trigger_mode=ShortcutTriggerMode::PressToToggle;
    }
    Ok(settings)
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            shortcut: "Alt+Space".into(),
            trigger_mode: ShortcutTriggerMode::PressToToggle,
            trigger_mode_chosen: false,
            active_model_id: "parakeet-tdt-v3".into(),
            cleanup_mode: CleanupMode::Light,
            input_device: "default".into(),
            language: "en".into(),
            restore_clipboard: true,
            show_capsule_partials: true,
            overlay_style: OverlayStyle::Capsule,
            overlay_theme: OverlayTheme::Dark,
            app_theme: AppTheme::Dark,
            accent_color: "#10B981".into(),
            pet: String::new(),
            pet_image: String::new(),
            launch_at_login: false,
            launch_minimized: false,
            onboarding_completed: false,
            cancel_with_escape: true,
            paste_last_shortcut: String::new(),
            silence_auto_stop_ms: 0,
            max_recording_secs: 300,
            sound_cues: true,
            sound_volume: 40,
            add_trailing_space: false,
            numbers_as_digits: false,
            spoken_emoji: false,
            translate_to_english: false,
            app_behaviors: Vec::new(),
            save_history: true,
            history_retention_days: 0,
            overlay_monitor: OverlayMonitor::Cursor,
            overlay_offset: 0,
            overlay_opacity: 100,
            overlay_hold_ms: 900,
            check_for_updates: true,
            routines: Vec::new(),
            wake_word: false,
            ollama_url: "http://localhost:11434".into(),
            ollama_model: "llama3.2:3b".into(),
            byok: ByokConfig::default(),
            agent: AgentSettings::default(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TranscriptRecord {
    pub id: String,
    pub created_at: String,
    pub raw_text: String,
    pub cleaned_text: String,
    pub app_exe: String,
    pub style: AppToneStyle,
    pub model_id: String,
    pub cleanup_mode: CleanupMode,
    pub duration_ms: u64,
    pub word_count: usize,
    pub words_cleaned: usize,
    pub wpm: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InsightsSummary {
    pub total_words: usize,
    pub average_wpm: u32,
    pub words_cleaned: usize,
    pub streak_days: u32,
    pub total_dictations: usize,
    pub minutes_saved: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MeetingSegment {
    pub speaker: String, // "Me" | "Them"
    pub timestamp: String,
    pub text: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MeetingNoteRecord {
    pub id: String,
    pub created_at: String,
    pub title: String,
    pub duration_ms: u64,
    pub segments: Vec<MeetingSegment>,
    pub summary: String,
}

pub struct Storage {
    conn: Mutex<Connection>,
}

impl Storage {
    pub fn open(db_path: &Path) -> Result<Self> {
        if let Some(parent) = db_path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let conn = Connection::open(db_path)?;
        conn.pragma_update(None, "secure_delete", "ON")?;
        let storage = Self {
            conn: Mutex::new(conn),
        };
        storage.init_schema()?;
        storage.seed_defaults()?;
        Ok(storage)
    }

    fn init_schema(&self) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute_batch(
            "
            PRAGMA journal_mode = WAL;
            CREATE TABLE IF NOT EXISTS settings (
                key TEXT PRIMARY KEY,
                value TEXT NOT NULL
            );
            CREATE TABLE IF NOT EXISTS transcripts (
                id TEXT PRIMARY KEY,
                created_at TEXT NOT NULL,
                raw_text TEXT NOT NULL,
                cleaned_text TEXT NOT NULL,
                app_exe TEXT NOT NULL,
                style TEXT NOT NULL,
                model_id TEXT NOT NULL,
                cleanup_mode TEXT NOT NULL,
                duration_ms INTEGER NOT NULL,
                word_count INTEGER NOT NULL,
                words_cleaned INTEGER NOT NULL,
                wpm INTEGER NOT NULL
            );
            CREATE TABLE IF NOT EXISTS vocabulary (
                id TEXT PRIMARY KEY,
                spoken TEXT NOT NULL,
                replacement TEXT NOT NULL,
                case_sensitive INTEGER NOT NULL DEFAULT 0
            );
            CREATE TABLE IF NOT EXISTS app_styles (
                app_exe TEXT PRIMARY KEY,
                display_name TEXT NOT NULL,
                style TEXT NOT NULL
            );
            CREATE TABLE IF NOT EXISTS meeting_notes (
                id TEXT PRIMARY KEY,
                created_at TEXT NOT NULL,
                title TEXT NOT NULL,
                duration_ms INTEGER NOT NULL,
                segments_json TEXT NOT NULL,
                summary TEXT NOT NULL
            );
            CREATE TABLE IF NOT EXISTS agent_checkpoints (
                run_id TEXT PRIMARY KEY,
                sealed TEXT NOT NULL
            );
            CREATE TABLE IF NOT EXISTS agent_runs (
                id TEXT PRIMARY KEY,
                created_at TEXT NOT NULL,
                task TEXT NOT NULL,
                mode TEXT NOT NULL,
                model_spec TEXT NOT NULL,
                status TEXT NOT NULL,
                summary TEXT NOT NULL,
                steps_count INTEGER NOT NULL,
                duration_ms INTEGER NOT NULL,
                app_exe TEXT NOT NULL
            );
            ",
        )?;
        Ok(())
    }

    fn seed_defaults(&self) -> Result<()> {
        let conn = self.conn.lock().unwrap();

        let style_count: i64 =
            conn.query_row("SELECT COUNT(*) FROM app_styles", [], |r| r.get(0))?;
        if style_count == 0 {
            for rule in default_app_style_rules() {
                let style_json = serde_json::to_string(&rule.style)?;
                conn.execute(
                    "INSERT OR IGNORE INTO app_styles (app_exe, display_name, style) VALUES (?1, ?2, ?3)",
                    params![rule.app_exe, rule.display_name, style_json],
                )?;
            }
        }

        let vocab_count: i64 =
            conn.query_row("SELECT COUNT(*) FROM vocabulary", [], |r| r.get(0))?;
        if vocab_count == 0 {
            let defaults = [
                ("open skydive", "OpenSkydive"),
                ("parakeet tdt", "Parakeet TDT v3"),
                ("wasapi", "WASAPI"),
                ("powershell", "PowerShell"),
            ];
            for (spoken, replacement) in defaults {
                conn.execute(
                    "INSERT INTO vocabulary (id, spoken, replacement, case_sensitive) VALUES (?1, ?2, ?3, 0)",
                    params![uuid::Uuid::new_v4().to_string(), spoken, replacement],
                )?;
            }
        }

        Ok(())
    }

    fn encode(settings: &AppSettings) -> Result<String> {
        let json = serde_json::to_string(settings)?;
        if settings.agent.api_key.is_empty() && settings.byok.api_key.is_empty() {
            return Ok(json);
        }
        Ok(format!("sealed-v1:{}", crate::connections::seal_settings(&json)?))
    }

    fn current(conn: &Connection) -> Result<Option<String>> {
        use rusqlite::OptionalExtension;
        Ok(conn.query_row("SELECT value FROM settings WHERE key = 'app_settings'",
            [], |row| row.get(0)).optional()?)
    }

    pub fn get_settings(&self) -> Result<AppSettings> {
        let conn = self.conn.lock().unwrap();
        let Some(value) = Self::current(&conn)? else { return Ok(AppSettings::default()) };
        if let Some(blob) = value.strip_prefix("sealed-v1:") {
            return read_shortcut_preferences(&crate::connections::unlock_settings(blob)?);
        }
        // Upgrade old plaintext rows under the same lock, only after protection succeeds.
        let settings = read_shortcut_preferences(&value)?;
        if !settings.agent.api_key.is_empty() || !settings.byok.api_key.is_empty() {
            conn.execute("UPDATE settings SET value=?1 WHERE key='app_settings' AND value=?2",
                params![Self::encode(&settings)?, value])?;
        }
        Ok(settings)
    }

    pub fn save_settings(&self, settings: &AppSettings) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        // A transient vault failure must never replace locked settings with defaults.
        if let Some(value) = Self::current(&conn)? {
            if let Some(blob) = value.strip_prefix("sealed-v1:") {
                crate::connections::unlock_settings(blob)?;
            }
        }
        let json = Self::encode(settings)?;
        conn.execute(
            "INSERT INTO settings (key, value) VALUES ('app_settings', ?1)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![json],
        )?;
        Ok(())
    }

    /// Deletes dictations older than `days` days. Returns how many were removed.
    pub fn prune_history(&self, days: u32) -> Result<usize> {
        if days == 0 {
            return Ok(0);
        }
        let cutoff = (chrono::Utc::now() - chrono::Duration::days(days as i64)).to_rfc3339();
        let conn = self.conn.lock().unwrap();
        let removed = conn.execute("DELETE FROM transcripts WHERE created_at < ?1", params![cutoff])?;
        Ok(removed)
    }

    pub fn insert_transcript(&self, rec: &TranscriptRecord) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        let style_str = serde_json::to_string(&rec.style)?;
        let mode_str = serde_json::to_string(&rec.cleanup_mode)?;
        conn.execute(
            "INSERT INTO transcripts (
                id, created_at, raw_text, cleaned_text, app_exe, style,
                model_id, cleanup_mode, duration_ms, word_count, words_cleaned, wpm
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
            params![
                rec.id,
                rec.created_at,
                rec.raw_text,
                rec.cleaned_text,
                rec.app_exe,
                style_str,
                rec.model_id,
                mode_str,
                rec.duration_ms as i64,
                rec.word_count as i64,
                rec.words_cleaned as i64,
                rec.wpm as i64,
            ],
        )?;
        Ok(())
    }

    pub fn list_transcripts(&self, query: Option<&str>, limit: usize) -> Result<Vec<TranscriptRecord>> {
        let conn = self.conn.lock().unwrap();
        let search = query.unwrap_or("").trim().to_lowercase();
        let mut stmt = if search.is_empty() {
            conn.prepare(
                "SELECT id, created_at, raw_text, cleaned_text, app_exe, style, model_id, cleanup_mode,
                        duration_ms, word_count, words_cleaned, wpm
                 FROM transcripts ORDER BY created_at DESC LIMIT ?1",
            )?
        } else {
            conn.prepare(
                "SELECT id, created_at, raw_text, cleaned_text, app_exe, style, model_id, cleanup_mode,
                        duration_ms, word_count, words_cleaned, wpm
                 FROM transcripts
                 WHERE lower(raw_text) LIKE ?1 OR lower(cleaned_text) LIKE ?1 OR lower(app_exe) LIKE ?1
                 ORDER BY created_at DESC LIMIT ?2",
            )?
        };

        let parse_row = |row: &rusqlite::Row| -> rusqlite::Result<TranscriptRecord> {
            let style_raw: String = row.get(5)?;
            let mode_raw: String = row.get(7)?;
            Ok(TranscriptRecord {
                id: row.get(0)?,
                created_at: row.get(1)?,
                raw_text: row.get(2)?,
                cleaned_text: row.get(3)?,
                app_exe: row.get(4)?,
                style: serde_json::from_str(&style_raw).unwrap_or(AppToneStyle::Work),
                model_id: row.get(6)?,
                cleanup_mode: serde_json::from_str(&mode_raw).unwrap_or(CleanupMode::Light),
                duration_ms: row.get::<_, i64>(8)?.max(0) as u64,
                word_count: row.get::<_, i64>(9)?.max(0) as usize,
                words_cleaned: row.get::<_, i64>(10)?.max(0) as usize,
                wpm: row.get::<_, i64>(11)?.max(0) as u32,
            })
        };

        let mut records = Vec::new();
        if search.is_empty() {
            let iter = stmt.query_map(params![limit as i64], parse_row)?;
            for item in iter {
                records.push(item?);
            }
        } else {
            let like = format!("%{search}%");
            let iter = stmt.query_map(params![like, limit as i64], parse_row)?;
            for item in iter {
                records.push(item?);
            }
        }
        Ok(records)
    }

    pub fn delete_transcript(&self, id: &str) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute("DELETE FROM transcripts WHERE id = ?1", params![id])?;
        Ok(())
    }

    pub fn list_vocabulary(&self) -> Result<Vec<VocabularyEntry>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT id, spoken, replacement, case_sensitive FROM vocabulary ORDER BY spoken ASC",
        )?;
        let iter = stmt.query_map([], |row| {
            Ok(VocabularyEntry {
                id: row.get(0)?,
                spoken: row.get(1)?,
                replacement: row.get(2)?,
                case_sensitive: row.get::<_, i64>(3)? != 0,
            })
        })?;
        let mut out = Vec::new();
        for item in iter {
            out.push(item?);
        }
        Ok(out)
    }

    pub fn upsert_vocabulary(&self, entry: &VocabularyEntry) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT INTO vocabulary (id, spoken, replacement, case_sensitive)
             VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT(id) DO UPDATE SET
               spoken = excluded.spoken,
               replacement = excluded.replacement,
               case_sensitive = excluded.case_sensitive",
            params![
                entry.id,
                entry.spoken,
                entry.replacement,
                if entry.case_sensitive { 1 } else { 0 }
            ],
        )?;
        Ok(())
    }

    pub fn delete_vocabulary(&self, id: &str) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute("DELETE FROM vocabulary WHERE id = ?1", params![id])?;
        Ok(())
    }

    pub fn list_app_styles(&self) -> Result<Vec<AppStyleRule>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT app_exe, display_name, style FROM app_styles ORDER BY display_name ASC",
        )?;
        let iter = stmt.query_map([], |row| {
            let style_raw: String = row.get(2)?;
            Ok(AppStyleRule {
                app_exe: row.get(0)?,
                display_name: row.get(1)?,
                style: serde_json::from_str(&style_raw).unwrap_or(AppToneStyle::Work),
            })
        })?;
        let mut out = Vec::new();
        for item in iter {
            out.push(item?);
        }
        Ok(out)
    }

    pub fn upsert_app_style(&self, rule: &AppStyleRule) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        let style_raw = serde_json::to_string(&rule.style)?;
        conn.execute(
            "INSERT INTO app_styles (app_exe, display_name, style)
             VALUES (?1, ?2, ?3)
             ON CONFLICT(app_exe) DO UPDATE SET
               display_name = excluded.display_name,
               style = excluded.style",
            params![rule.app_exe.to_lowercase(), rule.display_name, style_raw],
        )?;
        Ok(())
    }

    pub fn delete_app_style(&self, app_exe: &str) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "DELETE FROM app_styles WHERE app_exe = ?1",
            params![app_exe.to_lowercase()],
        )?;
        Ok(())
    }

    pub fn list_meeting_notes(&self) -> Result<Vec<MeetingNoteRecord>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT id, created_at, title, duration_ms, segments_json, summary
             FROM meeting_notes ORDER BY created_at DESC",
        )?;
        let iter = stmt.query_map([], |row| {
            let seg_json: String = row.get(4)?;
            Ok(MeetingNoteRecord {
                id: row.get(0)?,
                created_at: row.get(1)?,
                title: row.get(2)?,
                duration_ms: row.get::<_, i64>(3)?.max(0) as u64,
                segments: serde_json::from_str(&seg_json).unwrap_or_default(),
                summary: row.get(5)?,
            })
        })?;
        let mut out = Vec::new();
        for item in iter {
            out.push(item?);
        }
        Ok(out)
    }

    pub fn save_meeting_note(&self, note: &MeetingNoteRecord) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        let seg_json = serde_json::to_string(&note.segments)?;
        conn.execute(
            "INSERT INTO meeting_notes (id, created_at, title, duration_ms, segments_json, summary)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)
             ON CONFLICT(id) DO UPDATE SET
               title = excluded.title,
               duration_ms = excluded.duration_ms,
               segments_json = excluded.segments_json,
               summary = excluded.summary",
            params![
                note.id,
                note.created_at,
                note.title,
                note.duration_ms as i64,
                seg_json,
                note.summary
            ],
        )?;
        Ok(())
    }

    pub fn compute_insights(&self) -> Result<InsightsSummary> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT created_at, word_count, words_cleaned, wpm FROM transcripts ORDER BY created_at DESC",
        )?;

        let mut total_words: usize = 0;
        let mut words_cleaned: usize = 0;
        let mut wpm_sum: u64 = 0;
        let mut total_dictations: usize = 0;
        let mut active_days: BTreeSet<NaiveDate> = BTreeSet::new();

        let rows = stmt.query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, i64>(1)?.max(0) as usize,
                row.get::<_, i64>(2)?.max(0) as usize,
                row.get::<_, i64>(3)?.max(0) as u64,
            ))
        })?;

        for r in rows {
            let (created_at, wc, cleaned, wpm) = r?;
            total_words += wc;
            words_cleaned += cleaned;
            wpm_sum += wpm;
            total_dictations += 1;
            if let Ok(dt) = chrono::DateTime::parse_from_rfc3339(&created_at) {
                active_days.insert(dt.date_naive());
            }
        }

        let average_wpm = if total_dictations > 0 {
            (wpm_sum / total_dictations as u64) as u32
        } else {
            0
        };

        // Calculate consecutive active days ending today (or yesterday)
        let today = Utc::now().date_naive();
        let mut streak_days = 0u32;
        let mut cursor = if active_days.contains(&today) {
            today
        } else {
            today.pred_opt().unwrap_or(today)
        };
        while active_days.contains(&cursor) {
            streak_days += 1;
            match cursor.pred_opt() {
                Some(prev) => cursor = prev,
                None => break,
            }
        }

        // Compare against 40 WPM baseline typing speed
        let typing_minutes = total_words as f32 / 40.0;
        let speaking_minutes = if average_wpm > 0 {
            total_words as f32 / average_wpm as f32
        } else {
            0.0
        };
        let minutes_saved = (typing_minutes - speaking_minutes).max(0.0);

        Ok(InsightsSummary {
            total_words,
            average_wpm,
            words_cleaned,
            streak_days,
            total_dictations,
            minutes_saved: (minutes_saved * 10.0).round() / 10.0,
        })
    }

    pub fn checkpoint(&self, id: &str) -> Result<String> {
        let conn = self.conn.lock().unwrap();
        Ok(conn.query_row("SELECT sealed FROM agent_checkpoints WHERE run_id = ?1", [id], |r| r.get(0))?)
    }

    // History and its private recovery data change together, including after a crash.
    pub fn insert_agent_run(&self, rec: &AgentRunRecord, sealed: Option<&str>, previous: Option<&str>) -> Result<()> {
        let mut guard = self.conn.lock().unwrap();
        let conn = guard.transaction()?;
        let mode_json = serde_json::to_string(&rec.mode)?;
        conn.execute(
            "INSERT OR REPLACE INTO agent_runs
             (id, created_at, task, mode, model_spec, status, summary, steps_count, duration_ms, app_exe)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
            params![
                rec.id,
                rec.created_at,
                rec.task,
                mode_json,
                rec.model_spec,
                rec.status,
                rec.summary,
                rec.steps_count as i64,
                rec.duration_ms as i64,
                rec.app_exe,
            ],
        )?;
        if let Some(blob) = sealed {
            conn.execute("INSERT OR REPLACE INTO agent_checkpoints VALUES (?1, ?2)", params![rec.id, blob])?;
        } else {
            conn.execute("DELETE FROM agent_checkpoints WHERE run_id = ?1", [&rec.id])?;
        }
        if let Some(old) = previous.filter(|_| sealed.is_some() || rec.status == "completed") {
            conn.execute("DELETE FROM agent_checkpoints WHERE run_id = ?1", [old])?;
        }
        conn.commit()?;
        Ok(())
    }

    pub fn list_agent_runs(&self, limit: usize) -> Result<Vec<AgentRunRecord>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT id, created_at, task, mode, model_spec, status, summary, steps_count, duration_ms, app_exe,
                    EXISTS(SELECT 1 FROM agent_checkpoints WHERE run_id=agent_runs.id)
             FROM agent_runs ORDER BY created_at DESC LIMIT ?1",
        )?;
        let rows = stmt.query_map(params![limit as i64], |r| {
            let mode_str: String = r.get(3)?;
            let mode = serde_json::from_str(&mode_str).unwrap_or(AgentMode::DryRun);
            Ok(AgentRunRecord {
                id: r.get(0)?,
                created_at: r.get(1)?,
                task: r.get(2)?,
                mode,
                model_spec: r.get(4)?,
                status: r.get(5)?,
                summary: r.get(6)?,
                steps_count: r.get::<_, i64>(7)?.max(0) as u32,
                duration_ms: r.get::<_, i64>(8)?.max(0) as u64,
                app_exe: r.get(9)?,
                resumable: r.get(10)?,
            })
        })?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        Ok(out)
    }

    pub fn clear_agent_runs(&self) -> Result<()> {
        let mut conn = self.conn.lock().unwrap();
        let tx = conn.transaction()?;
        tx.execute("DELETE FROM agent_checkpoints", [])?;
        tx.execute("DELETE FROM agent_runs", [])?;
        tx.commit()?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn interrupted_runs_have_single_use_recovery_data_and_clear_with_history() {
        let dir = tempfile::tempdir().unwrap();
        let db = dir.path().join("runs.db");
        let storage = Storage::open(&db).unwrap();
        let mut rec = AgentRunRecord {
            resumable: false, id: "run".into(), created_at: "1".into(), task: "task".into(),
            mode: AgentMode::Drive, model_spec: "model".into(), status: "interrupted".into(),
            summary: String::new(), steps_count: 3, duration_ms: 42, app_exe: "app".into(),
        };
        storage.insert_agent_run(&rec, Some("sealed"), None).unwrap();
        drop(storage);
        let storage = Storage::open(&db).unwrap();
        assert!(storage.list_agent_runs(1).unwrap()[0].resumable);
        assert_eq!(storage.checkpoint("run").unwrap(), "sealed");
        rec.id = "next".into();
        storage.insert_agent_run(&rec, Some("new"), Some("run")).unwrap();
        assert!(storage.checkpoint("run").is_err());
        storage.clear_agent_runs().unwrap();
        assert!(storage.checkpoint("next").is_err());
        assert!(storage.list_agent_runs(1).unwrap().is_empty());
    }

    #[test]
    fn unreadable_settings_are_not_overwritten() {
        let dir = tempfile::tempdir().unwrap();
        let storage = Storage::open(&dir.path().join("test.db")).unwrap();
        storage.conn.lock().unwrap().execute(
            "INSERT OR REPLACE INTO settings (key,value) VALUES ('app_settings','sealed-v1:bad')", []
        ).unwrap();
        assert!(storage.get_settings().is_err());
        assert!(storage.save_settings(&AppSettings::default()).is_err());
        let conn = storage.conn.lock().unwrap();
        assert_eq!(Storage::current(&conn).unwrap().as_deref(), Some("sealed-v1:bad"));
    }

    #[test]
    fn sqlite_roundtrip_works() {
        let dir = std::env::temp_dir().join(format!("bw-test-{}", uuid::Uuid::new_v4()));
        let db = dir.join("betterwispr.db");
        let storage = Storage::open(&db).expect("open sqlite");

        let rec = TranscriptRecord {
            id: uuid::Uuid::new_v4().to_string(),
            created_at: Utc::now().to_rfc3339(),
            raw_text: "um hello world".into(),
            cleaned_text: "Hello world.".into(),
            app_exe: "slack.exe".into(),
            style: AppToneStyle::Casual,
            model_id: "parakeet-tdt-v3".into(),
            cleanup_mode: CleanupMode::Light,
            duration_ms: 2000,
            word_count: 2,
            words_cleaned: 1,
            wpm: 145,
        };
        storage.insert_transcript(&rec).expect("insert transcript");

        let list = storage.list_transcripts(None, 10).expect("list transcripts");
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].cleaned_text, "Hello world.");

        let insights = storage.compute_insights().expect("compute insights");
        assert_eq!(insights.total_words, 2);
        assert_eq!(insights.words_cleaned, 1);
        assert_eq!(insights.streak_days, 1);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn sanitizes_customization_values() {
        let s = AppSettings {
            accent_color: "red; drop".into(),
            pet: "  🐶🐶🐶🐶🐶🐶🐶🐶🐶🐶 ".into(),
            ..AppSettings::default()
        }
        .sanitized();
        assert_eq!(s.accent_color, "#10B981");
        assert_eq!(s.pet.chars().count(), 8);
        let ok = AppSettings {
            accent_color: "#ff66aa".into(),
            ..AppSettings::default()
        }
        .sanitized();
        assert_eq!(ok.accent_color, "#FF66AA");
    }

    #[test]
    fn shortcut_migration_preserves_explicit_hold_and_paste() {
        let mut s=AppSettings::default();
        assert_eq!(s.trigger_mode,ShortcutTriggerMode::PressToToggle);
        s.trigger_mode=ShortcutTriggerMode::HoldToTalk;
        let read=|s:&AppSettings|read_shortcut_preferences(&serde_json::to_string(s).unwrap()).unwrap().trigger_mode;
        assert_eq!(read(&s),ShortcutTriggerMode::PressToToggle);
        s.agent.voice_to_agent=false;
        assert_eq!(read(&s),ShortcutTriggerMode::HoldToTalk);
        s.agent.voice_to_agent=true;
        s.trigger_mode_chosen=true;
        assert_eq!(read(&s),ShortcutTriggerMode::HoldToTalk);
    }

    #[test]
    fn legacy_settings_without_new_fields_still_parse() {
        let legacy = r#"{"shortcut":"F8","triggerMode":"press_to_toggle","onboardingCompleted":true}"#;
        let parsed: AppSettings = serde_json::from_str(legacy).expect("legacy settings parse");
        assert_eq!(parsed.shortcut, "F8");
        assert!(parsed.onboarding_completed);
        assert_eq!(parsed.overlay_style, OverlayStyle::Capsule);
        assert_eq!(parsed.app_theme, AppTheme::Dark);
    }

    #[test]
    fn sanitizes_control_values_and_app_behaviors() {
        let s = AppSettings {
            silence_auto_stop_ms: 50,
            max_recording_secs: 5,
            sound_volume: 250,
            overlay_opacity: 5,
            overlay_offset: 9_999,
            overlay_hold_ms: 1,
            pet_image: "javascript:alert(1)".into(),
            app_behaviors: vec![
                AppBehavior { app_exe: " Slack.EXE ".into(), press_enter: true, ..Default::default() },
                AppBehavior { app_exe: "slack.exe".into(), disabled: true, ..Default::default() },
                AppBehavior { app_exe: "notepad.exe".into(), ..Default::default() },
                AppBehavior { app_exe: "whatsapp.exe".into(), language: " HI ".into(), ..Default::default() },
            ],
            ..AppSettings::default()
        }
        .sanitized();
        assert_eq!(s.silence_auto_stop_ms, 500);
        assert_eq!(s.max_recording_secs, 10);
        assert_eq!(s.sound_volume, 100);
        assert_eq!(s.overlay_opacity, 30);
        assert_eq!(s.overlay_offset, 600);
        assert_eq!(s.overlay_hold_ms, 300);
        assert!(s.pet_image.is_empty());
        // Deduplicated (first wins), lowercased, and no-op entries dropped.
        assert_eq!(s.app_behaviors.len(), 2);
        assert_eq!(s.language_for("WhatsApp.exe"), "hi");
        assert_eq!(s.language_for("slack.exe"), s.language);
        assert!(s.behavior_for("SLACK.exe").press_enter);
        assert!(!s.behavior_for("slack.exe").disabled);
        assert_eq!(s.behavior_for("other.exe"), AppBehavior::default());

        let off = AppSettings { silence_auto_stop_ms: 0, max_recording_secs: 0, ..AppSettings::default() }.sanitized();
        assert_eq!((off.silence_auto_stop_ms, off.max_recording_secs), (0, 0));
        let img = AppSettings { pet_image: "data:image/png;base64,AAAA".into(), ..AppSettings::default() }.sanitized();
        assert_eq!(img.pet_image, "data:image/png;base64,AAAA");
    }

    #[test]
    fn prunes_old_history_only() {
        let dir = std::env::temp_dir().join(format!("bw-test-{}", uuid::Uuid::new_v4()));
        let storage = Storage::open(&dir.join("betterwispr.db")).expect("open sqlite");
        let mk = |id: &str, created_at: String| TranscriptRecord {
            id: id.into(),
            created_at,
            raw_text: "x".into(),
            cleaned_text: "x".into(),
            app_exe: "slack.exe".into(),
            style: AppToneStyle::Casual,
            model_id: "m".into(),
            cleanup_mode: CleanupMode::Light,
            duration_ms: 1000,
            word_count: 1,
            words_cleaned: 0,
            wpm: 100,
        };
        storage.insert_transcript(&mk("old", (Utc::now() - chrono::Duration::days(40)).to_rfc3339())).unwrap();
        storage.insert_transcript(&mk("new", Utc::now().to_rfc3339())).unwrap();
        assert_eq!(storage.prune_history(0).unwrap(), 0);
        assert_eq!(storage.prune_history(30).unwrap(), 1);
        let left = storage.list_transcripts(None, 10).unwrap();
        assert_eq!(left.len(), 1);
        assert_eq!(left[0].id, "new");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
