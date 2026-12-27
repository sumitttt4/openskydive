//! Speaks with a Piper voice through the bundled `sherpa-onnx-c-api` library.
//!
//! The command-line runner reads its text through the Windows code page, which turns
//! accents, Hindi and Vietnamese into other characters. The library takes UTF-8.

use crate::sherpa_native::{cstring, open_library, LIB_NAME, PINNED_VERSION};
use anyhow::{anyhow, Result};
use std::ffi::{c_char, c_void, CStr, CString};
use std::path::Path;
use std::sync::{Mutex, OnceLock};

// v1.13.8 layouts, from c-api.h. The other voice families stay zero (unused).
#[repr(C)]
struct VitsConfig {
    model: *const c_char,
    lexicon: *const c_char,
    tokens: *const c_char,
    data_dir: *const c_char,
    noise_scale: f32,
    noise_scale_w: f32,
    length_scale: f32,
    dict_dir: *const c_char,
}
#[repr(C)]
struct TtsConfig {
    vits: VitsConfig,
    num_threads: i32,
    debug: i32,
    provider: *const c_char,
    other_families: [usize; 43],
    rule_fsts: *const c_char,
    max_num_sentences: i32,
    rule_fars: *const c_char,
    silence_scale: f32,
}
#[repr(C)]
struct Audio {
    samples: *const f32,
    n: i32,
    sample_rate: i32,
}
#[cfg(target_pointer_width = "64")]
const _: () = {
    assert!(std::mem::size_of::<VitsConfig>() == 56);
    assert!(std::mem::size_of::<TtsConfig>() == 448);
    assert!(std::mem::offset_of!(TtsConfig, provider) == 64);
    assert!(std::mem::offset_of!(TtsConfig, rule_fsts) == 416);
    assert!(std::mem::offset_of!(TtsConfig, silence_scale) == 440);
    assert!(std::mem::size_of::<Audio>() == 16);
};

struct Api {
    create: unsafe extern "C" fn(*const TtsConfig) -> *const c_void,
    destroy: unsafe extern "C" fn(*const c_void),
    generate: unsafe extern "C" fn(*const c_void, *const c_char, i32, f32) -> *const Audio,
    free_audio: unsafe extern "C" fn(*const Audio),
    _lib: libloading::Library,
}

fn load(runtime_dir: &Path) -> Result<Api> {
    let lib = open_library(&runtime_dir.join(LIB_NAME))?;
    unsafe {
        let version: libloading::Symbol<unsafe extern "C" fn() -> *const c_char> = lib.get(b"SherpaOnnxGetVersionStr\0")?;
        let found = CStr::from_ptr(version()).to_string_lossy().into_owned();
        if found != PINNED_VERSION {
            return Err(anyhow!("sherpa-onnx {found} found, {PINNED_VERSION} expected"));
        }
        Ok(Api {
            create: *lib.get(b"SherpaOnnxCreateOfflineTts\0")?,
            destroy: *lib.get(b"SherpaOnnxDestroyOfflineTts\0")?,
            generate: *lib.get(b"SherpaOnnxOfflineTtsGenerate\0")?,
            free_audio: *lib.get(b"SherpaOnnxDestroyOfflineTtsGeneratedAudio\0")?,
            _lib: lib,
        })
    }
}

/// Turns `text` into 16-bit mono WAV bytes. Blocking. One voice at a time: the
/// pronunciation library keeps global state, so the lock is held throughout.
pub fn render(runtime_dir: &Path, data_dir: &Path, model: &Path, tokens: &Path, text: &str) -> Result<Vec<u8>> {
    static API: OnceLock<Mutex<Option<Api>>> = OnceLock::new();
    let mut slot = API.get_or_init(|| Mutex::new(None)).lock().map_err(|_| anyhow!("voice lock poisoned"))?;
    if slot.is_none() {
        *slot = Some(load(runtime_dir)?);
    }
    let api = slot.as_ref().unwrap();
    let (model, tokens, data_dir) = (cstring(model)?, cstring(tokens)?, cstring(data_dir)?);
    let provider = CString::new("cpu").unwrap();
    let text = CString::new(text).map_err(|_| anyhow!("text contains a NUL byte"))?;
    unsafe {
        let mut config: TtsConfig = std::mem::zeroed();
        config.vits.model = model.as_ptr();
        config.vits.tokens = tokens.as_ptr();
        config.vits.data_dir = data_dir.as_ptr();
        config.vits.noise_scale = 0.667;
        config.vits.noise_scale_w = 0.8;
        config.vits.length_scale = 1.0;
        config.num_threads = 2;
        config.provider = provider.as_ptr();
        config.max_num_sentences = 1;
        config.silence_scale = 0.2;
        let tts = (api.create)(&config);
        if tts.is_null() {
            return Err(anyhow!("sherpa-onnx could not load the voice"));
        }
        let audio = (api.generate)(tts, text.as_ptr(), 0, 1.0);
        let out = if audio.is_null() || (*audio).samples.is_null() || (*audio).n <= 0 {
            Err(anyhow!("the voice made no sound"))
        } else {
            Ok(wav(std::slice::from_raw_parts((*audio).samples, (*audio).n as usize), (*audio).sample_rate as u32))
        };
        if !audio.is_null() {
            (api.free_audio)(audio);
        }
        (api.destroy)(tts);
        out
    }
}

fn wav(samples: &[f32], rate: u32) -> Vec<u8> {
    let len = (samples.len() * 2) as u32;
    let mut out = Vec::with_capacity(44 + len as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + len).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&rate.to_le_bytes());
    out.extend_from_slice(&(rate * 2).to_le_bytes());
    out.extend_from_slice(&2u16.to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&len.to_le_bytes());
    for s in samples {
        out.extend_from_slice(&((s.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_a_playable_wav_header() {
        let w = wav(&[0.0, 1.0, -2.0], 22_050);
        assert_eq!(w.len(), 50);
        assert_eq!(&w[..4], b"RIFF");
        assert_eq!(u32::from_le_bytes(w[24..28].try_into().unwrap()), 22_050);
        assert_eq!(&w[46..], [0xff, 0x7f, 0x01, 0x80]);
    }

    /// Speaks for real. SHERPA_TEST_RUNTIME holds the v1.13.8 library and espeak-ng-data,
    /// SHERPA_TEST_VOICE one voice's .onnx (tokens.txt beside it as NAME.txt), SHERPA_TEST_TEXT the words.
    #[test]
    #[ignore]
    fn speaks_a_real_sentence() {
        let var = |n: &str| std::env::var(n).unwrap();
        let runtime = std::path::PathBuf::from(var("SHERPA_TEST_RUNTIME"));
        let model = std::path::PathBuf::from(var("SHERPA_TEST_VOICE"));
        let started = std::time::Instant::now();
        for _ in 0..2 {
            let w = render(&runtime, &runtime.join("espeak-ng-data"), &model, &model.with_extension("txt"), &var("SHERPA_TEST_TEXT")).unwrap();
            let loud = w[44..].chunks_exact(2).map(|c| i16::from_le_bytes([c[0], c[1]]).unsigned_abs()).max().unwrap();
            eprintln!("{}: {:.2}s of speech, peak {loud}, {} ms", model.display(), (w.len() - 44) as f32 / 44_100.0, started.elapsed().as_millis());
            assert!(w.len() > 22_050 && loud > 2_000);
        }
    }
}
