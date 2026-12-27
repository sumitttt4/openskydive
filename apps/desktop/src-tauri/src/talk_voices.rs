//! Natural talk-back voices. Free, open-source Piper voices that run on this PC with the
//! bundled sherpa-onnx library (its command-line runner is the fallback), so replies sound like a person and never
//! leave the machine. The built-in Windows voice stays the default and the fallback.
//!
//! Each voice is two files from Hugging Face (the model and its tokens, about 63 MB).
//! The shared pronunciation data (espeak-ng-data) ships with the installer next to the
//! runner. Downloads reuse the speech-model downloader: trusted host, size and SHA-256
//! checks, and `.part` files so a broken download never looks installed.

use crate::transcribe::ModelDescriptor;
use serde::Serialize;
use std::path::{Path, PathBuf};

const HF: &str = "https://huggingface.co/csukuangfj";
pub const TTS_EXE: &str = "sherpa-onnx-offline-tts.exe";

struct Voice {
    id: &'static str,
    piper: &'static str,
    name: &'static str,
    language: &'static str,
    description: &'static str,
    sha256: &'static str,
}

const VOICES: &[Voice] = &[
    Voice { id: "voice-en-us-amy", piper: "en_US-amy-medium", name: "Amy", language: "English (US)",
        description: "Warm, clear female voice. A good default.",
        sha256: "fbaa8e36d8f26fe6f3ebb65cab461e629d8b37a5b7c5fb78fb64317db73e1c25" },
    Voice { id: "voice-en-us-ryan", piper: "en_US-ryan-medium", name: "Ryan", language: "English (US)",
        description: "Calm male voice.",
        sha256: "8a4063318faeda9bf67f89d25b29cc4bd5fde8832422aa451a5d5d2647553081" },
    Voice { id: "voice-en-us-lessac", piper: "en_US-lessac-medium", name: "Lessac", language: "English (US)",
        description: "Expressive female voice.",
        sha256: "ea793a648ce0370665f99fbf891eae3b3a973565c72b08534bb5b2c04e8f2332" },
    Voice { id: "voice-en-gb-alba", piper: "en_GB-alba-medium", name: "Alba", language: "English (UK)",
        description: "Soft Scottish English female voice.",
        sha256: "c904d007a8047ab13628b021351b983d0a2627c0d7a81c64a6fe9ad661adb1cf" },
    Voice { id: "voice-hi-in-priyamvada", piper: "hi_IN-priyamvada-medium", name: "Priyamvada", language: "Hindi",
        description: "Female Hindi voice.",
        sha256: "8871f3e07adb6ca490f8dbcd3956a8647c53c35b5d0a1c2a8d097b3bf721a31b" },
    Voice { id: "voice-hi-in-pratham", piper: "hi_IN-pratham-medium", name: "Pratham", language: "Hindi",
        description: "Male Hindi voice.",
        sha256: "1d77908e8ab724c813c5cefaa48feadc9f2670ec5d145f83bade981c428740a0" },
    Voice { id: "voice-es-es-davefx", piper: "es_ES-davefx-medium", name: "Dave", language: "Spanish (Spain)",
        description: "Male voice.",
        sha256: "329fc723ef304f8688df9ef819eea169a4181f60a77f53e087b19dbca07b09f8" },
    Voice { id: "voice-es-mx-ald", piper: "es_MX-ald-medium", name: "Ald", language: "Spanish (Mexico)",
        description: "Male voice.",
        sha256: "b5e77074846d97651421244167a11d53c762fa41f953de98ab21957a6036eab4" },
    Voice { id: "voice-fr-fr-siwis", piper: "fr_FR-siwis-medium", name: "Siwis", language: "French",
        description: "Female voice.",
        sha256: "830f55d861ce7c8a442fd5593890ff5ee50c9d5efd4c4f42d24d537fe46d2d52" },
    Voice { id: "voice-de-de-thorsten", piper: "de_DE-thorsten-medium", name: "Thorsten", language: "German",
        description: "Male voice.",
        sha256: "1c305abe13dda2f50a9783da3e7645396833cdf2d09f24fa9a823c91293d65a6" },
    Voice { id: "voice-it-it-paola", piper: "it_IT-paola-medium", name: "Paola", language: "Italian",
        description: "Female voice.",
        sha256: "cbe315465f8a0be7db8b40f922fe906cf202996b0e15d388c540e9ac3d4b7fd7" },
    Voice { id: "voice-pt-br-faber", piper: "pt_BR-faber-medium", name: "Faber", language: "Portuguese (Brazil)",
        description: "Male voice.",
        sha256: "39fb6b580d6d40a3230b7a9d0851d282074537b9694892b5b3cd90ff87c6cbb3" },
    Voice { id: "voice-pl-pl-darkman", piper: "pl_PL-darkman-medium", name: "Darkman", language: "Polish",
        description: "Male voice.",
        sha256: "fe8df9888ce02d985472355b3cad5fa2267c8bffa7c09438029bb16d07060adc" },
    Voice { id: "voice-vi-vn-vais1000", piper: "vi_VN-vais1000-medium", name: "Vais", language: "Vietnamese",
        description: "Female voice.",
        sha256: "7264e130a2f2e62c2dd586e3790ba054b669f9f72a2bdb2c0d60207136611576" },
];

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VoiceInfo {
    pub id: String,
    pub name: String,
    pub language: String,
    pub description: String,
    pub disk_size_mb: u64,
    pub installed: bool,
    /// Whether the voice runner and its pronunciation data were found.
    pub runtime_ready: bool,
}

pub fn is_voice_id(id: &str) -> bool {
    VOICES.iter().any(|v| v.id == id)
}

fn voice(id: &str) -> Option<&'static Voice> {
    VOICES.iter().find(|v| v.id == id)
}

fn folder(id: &str) -> String {
    format!("voices/{id}")
}

/// `(path relative to the models folder, URL)` for both files of a voice, model first.
pub fn artifacts(id: &str) -> Vec<(String, String)> {
    let Some(v) = voice(id) else { return Vec::new() };
    let repo = format!("{HF}/vits-piper-{}/resolve/main", v.piper);
    vec![
        (format!("{}/{}.onnx", folder(id), v.piper), format!("{repo}/{}.onnx", v.piper)),
        (format!("{}/tokens.txt", folder(id)), format!("{repo}/tokens.txt")),
    ]
}

/// A downloader descriptor for a voice, so the speech-model downloader can fetch it.
pub fn descriptor(id: &str) -> Option<ModelDescriptor> {
    let v = voice(id)?;
    let (model_rel, model_url) = artifacts(id).into_iter().next()?;
    Some(ModelDescriptor {
        id: v.id.into(),
        name: v.name.into(),
        engine: "piper".into(),
        description: v.description.into(),
        disk_size_mb: 61,
        ram_usage_mb: 120,
        languages: v.language.into(),
        streaming_partials: false,
        recommended: v.id == "voice-en-us-amy",
        download_url: model_url,
        file_name: model_rel,
        installed: false,
        runtime_ready: false,
        version: "medium".into(),
        expected_sha256: Some(v.sha256.into()),
    })
}

fn installed(models_dir: &Path, id: &str) -> bool {
    let files = artifacts(id);
    !files.is_empty()
        && files.iter().all(|(rel, _)| models_dir.join(rel).metadata().is_ok_and(|m| m.is_file() && m.len() > 0))
}

/// The text-to-speech runner and the pronunciation data next to it, if both are present.
pub fn find_tts_runtime(runtimes_dir: Option<&Path>, models_dir: &Path) -> Option<(PathBuf, PathBuf)> {
    let mut dirs = Vec::new();
    if let Some(dir) = runtimes_dir {
        dirs.push(dir.join("sherpa-onnx"));
    }
    dirs.push(models_dir.join("sherpa-onnx"));
    dirs.into_iter().find_map(|dir| {
        let exe = dir.join(TTS_EXE);
        let data = dir.join("espeak-ng-data");
        (exe.is_file() && data.join("phontab").is_file()).then_some((exe, data))
    })
}

pub fn catalog(models_dir: &Path, runtimes_dir: Option<&Path>) -> Vec<VoiceInfo> {
    let runtime_ready = find_tts_runtime(runtimes_dir, models_dir).is_some();
    VOICES
        .iter()
        .map(|v| VoiceInfo {
            id: v.id.into(),
            name: v.name.into(),
            language: v.language.into(),
            description: v.description.into(),
            disk_size_mb: 61,
            installed: installed(models_dir, v.id),
            runtime_ready,
        })
        .collect()
}

pub fn delete(models_dir: &Path, id: &str) {
    if !is_voice_id(id) {
        return;
    }
    for (rel, _) in artifacts(id) {
        let _ = std::fs::remove_file(models_dir.join(rel));
    }
    let _ = std::fs::remove_dir(models_dir.join(folder(id)));
}

/// The runner arguments that turn `text` into `out` with voice `id`.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn tts_args(models_dir: &Path, data_dir: &Path, id: &str, text: &str, out: &Path) -> Option<Vec<String>> {
    let files = artifacts(id);
    let (model, tokens) = (files.first()?, files.get(1)?);
    Some(vec![
        format!("--vits-model={}", models_dir.join(&model.0).display()),
        format!("--vits-tokens={}", models_dir.join(&tokens.0).display()),
        format!("--vits-data-dir={}", data_dir.display()),
        "--num-threads=2".into(),
        format!("--output-filename={}", out.display()),
        text.to_string(),
    ])
}

/// Speaks `text` with a natural voice: renders it to a WAV file with the runner, then
/// plays it. A newer call (or empty text) stops the one before it. Returns an error
/// before anything plays when the voice or runner is missing, so the caller can fall
/// back to the Windows voice.
#[cfg(windows)]
pub fn speak(models_dir: &Path, runtimes_dir: Option<&Path>, id: &str, text: &str) -> Result<(), String> {
    use std::sync::atomic::{AtomicU64, Ordering};
    static TURN: AtomicU64 = AtomicU64::new(0);

    let turn = TURN.fetch_add(1, Ordering::SeqCst) + 1;
    stop_playback();
    if text.trim().is_empty() {
        return Ok(());
    }
    if !installed(models_dir, id) {
        return Err("This voice is not downloaded yet.".into());
    }
    let (exe, data) = find_tts_runtime(runtimes_dir, models_dir)
        .ok_or("The natural voice runner is missing. Reinstall OpenSkydive.")?;
    // Two files in turn, so a new reply never overwrites the one still playing.
    let out = std::env::temp_dir().join(format!("openskydive-reply-{}.wav", turn % 2));
    let args = tts_args(models_dir, &data, id, text, &out).ok_or("Unknown voice")?;
    let files = artifacts(id);
    let (model, tokens) = (models_dir.join(&files[0].0), models_dir.join(&files[1].0));
    let text = text.to_string();

    std::thread::spawn(move || {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let dir = exe.parent().unwrap_or(Path::new("."));
        let done = match crate::sherpa_tts::render(dir, &data, &model, &tokens, &text) {
            Ok(wav) => std::fs::write(&out, wav).is_ok(),
            Err(e) => {
                log::warn!("In-process voice failed, using the runner: {e:#}");
                std::process::Command::new(&exe)
                    .current_dir(dir)
                    .args(&args)
                    .creation_flags(CREATE_NO_WINDOW)
                    .stdout(std::process::Stdio::null())
                    .stderr(std::process::Stdio::null())
                    .status()
                    .is_ok_and(|s| s.success())
            }
        };
        // A newer reply or Esc arrived while this one was rendering: drop it.
        if done && TURN.load(Ordering::SeqCst) == turn {
            play_file(&out);
        }
    });
    Ok(())
}

#[cfg(windows)]
fn play_file(path: &Path) {
    use std::os::windows::ffi::OsStrExt;
    use windows::core::PCWSTR;
    use windows::Win32::Media::Audio::{PlaySoundW, SND_ASYNC, SND_FILENAME, SND_NODEFAULT};
    let wide: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
    unsafe {
        let _ = PlaySoundW(PCWSTR(wide.as_ptr()), None, SND_FILENAME | SND_ASYNC | SND_NODEFAULT);
    }
}

#[cfg(windows)]
pub fn stop_playback() {
    use windows::core::PCWSTR;
    use windows::Win32::Media::Audio::{PlaySoundW, SND_ASYNC};
    unsafe {
        let _ = PlaySoundW(PCWSTR::null(), None, SND_ASYNC);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_voice_has_a_model_and_tokens_from_hugging_face() {
        for v in VOICES {
            let files = artifacts(v.id);
            assert_eq!(files.len(), 2);
            assert!(files[0].0.ends_with(".onnx") && files[1].0.ends_with("tokens.txt"));
            assert!(files.iter().all(|(rel, url)| rel.starts_with("voices/")
                && crate::transcribe::is_trusted_model_host(url)));
            assert_eq!(v.sha256.len(), 64);
            assert_eq!(descriptor(v.id).unwrap().expected_sha256.as_deref(), Some(v.sha256));
        }
        assert!(artifacts("whisper-small-en").is_empty());
        assert!(!is_voice_id("whisper-small-en"));
    }

    #[test]
    fn voices_show_as_installed_only_with_both_files() {
        let dir = std::env::temp_dir().join(format!("osd-voices-{}", uuid::Uuid::new_v4()));
        let id = "voice-en-us-amy";
        assert!(!catalog(&dir, None).iter().find(|v| v.id == id).unwrap().installed);
        let files = artifacts(id);
        std::fs::create_dir_all(dir.join(folder(id))).unwrap();
        std::fs::write(dir.join(&files[0].0), b"model").unwrap();
        assert!(!installed(&dir, id));
        std::fs::write(dir.join(&files[1].0), b"tokens").unwrap();
        assert!(installed(&dir, id));
        delete(&dir, id);
        assert!(!installed(&dir, id));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn runner_gets_the_text_as_one_argument() {
        let args = tts_args(Path::new("m"), Path::new("d"), "voice-en-gb-alba", "Done. \"Sent\" & saved", Path::new("o.wav")).unwrap();
        assert_eq!(args.last().unwrap(), "Done. \"Sent\" & saved");
        assert!(args.iter().any(|a| a.starts_with("--vits-data-dir=")));
    }
}
