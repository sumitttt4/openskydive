//! Keeps the Parakeet model loaded between phrases.
//!
//! `sherpa-onnx-offline.exe` reads the whole model from disk for every phrase, which
//! costs seconds before any audio is decoded. This module loads the bundled
//! `sherpa-onnx-c-api` library once, keeps one recognizer in memory and decodes each
//! phrase in-process. It loads only the exact pinned version, because the config
//! structs in `sherpa_ffi` are tied to it. Any failure returns an error so the caller
//! can fall back to the one-shot runner. The model is released after 2 idle hours.

use crate::sherpa_ffi::*;
use anyhow::{anyhow, Result};
use std::ffi::{c_char, CStr, CString};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

/// Must match `SHERPA_DEFAULT` in `scripts/fetch-runtimes.sh`.
pub const PINNED_VERSION: &str = "1.13.8";
// Loading again takes 6 s or more, so keep it through a normal break.
const IDLE_UNLOAD: Duration = Duration::from_secs(2 * 60 * 60);

#[cfg(windows)]
pub(crate) const LIB_NAME: &str = "sherpa-onnx-c-api.dll";
#[cfg(not(windows))]
pub(crate) const LIB_NAME: &str = "libsherpa-onnx-c-api.so";

type CreateRecognizer =
    unsafe extern "C" fn(*const SherpaOnnxOfflineRecognizerConfig) -> *const SherpaOnnxOfflineRecognizer;
type DestroyRecognizer = unsafe extern "C" fn(*const SherpaOnnxOfflineRecognizer);
type CreateStream = unsafe extern "C" fn(*const SherpaOnnxOfflineRecognizer) -> *const SherpaOnnxOfflineStream;
type DestroyStream = unsafe extern "C" fn(*const SherpaOnnxOfflineStream);
type AcceptWaveform = unsafe extern "C" fn(*const SherpaOnnxOfflineStream, i32, *const f32, i32);
type DecodeStream = unsafe extern "C" fn(*const SherpaOnnxOfflineRecognizer, *const SherpaOnnxOfflineStream);
type GetResult =
    unsafe extern "C" fn(*const SherpaOnnxOfflineStream) -> *const SherpaOnnxOfflineRecognizerResult;
type DestroyResult = unsafe extern "C" fn(*const SherpaOnnxOfflineRecognizerResult);
type VersionStr = unsafe extern "C" fn() -> *const c_char;

struct Api {
    create_recognizer: CreateRecognizer,
    destroy_recognizer: DestroyRecognizer,
    create_stream: CreateStream,
    destroy_stream: DestroyStream,
    accept_waveform: AcceptWaveform,
    decode: DecodeStream,
    get_result: GetResult,
    destroy_result: DestroyResult,
    // Keeps the function pointers above valid; declared last so it drops last.
    _lib: libloading::Library,
}

/// One loaded speech model: Parakeet, or the small Quick English one.
pub struct Recognizer {
    api: Api,
    handle: *const SherpaOnnxOfflineRecognizer,
    model_dir: PathBuf,
}

// The recognizer is only used behind `Mutex` in `Slot`, one phrase at a time.
unsafe impl Send for Recognizer {}
unsafe impl Sync for Recognizer {}

impl Drop for Recognizer {
    fn drop(&mut self) {
        unsafe { (self.api.destroy_recognizer)(self.handle) }
    }
}

#[cfg(windows)]
pub(crate) fn open_library(path: &Path) -> Result<libloading::Library> {
    // Resolve onnxruntime.dll from the runtime folder rather than the app folder.
    const LOAD_WITH_ALTERED_SEARCH_PATH: u32 = 0x0000_0008;
    let lib = unsafe { libloading::os::windows::Library::load_with_flags(path, LOAD_WITH_ALTERED_SEARCH_PATH) }?;
    Ok(lib.into())
}

#[cfg(not(windows))]
pub(crate) fn open_library(path: &Path) -> Result<libloading::Library> {
    Ok(unsafe { libloading::Library::new(path) }?)
}

fn load_api(runtime_dir: &Path) -> Result<Api> {
    let path = runtime_dir.join(LIB_NAME);
    if !path.exists() {
        return Err(anyhow!("{} not found in {}", LIB_NAME, runtime_dir.display()));
    }
    let lib = open_library(&path)?;
    unsafe {
        let version: libloading::Symbol<VersionStr> = lib.get(b"SherpaOnnxGetVersionStr\0")?;
        let found = CStr::from_ptr(version()).to_string_lossy().into_owned();
        if found != PINNED_VERSION {
            return Err(anyhow!("sherpa-onnx {found} found, {PINNED_VERSION} expected"));
        }
        Ok(Api {
            create_recognizer: *lib.get(b"SherpaOnnxCreateOfflineRecognizer\0")?,
            destroy_recognizer: *lib.get(b"SherpaOnnxDestroyOfflineRecognizer\0")?,
            create_stream: *lib.get(b"SherpaOnnxCreateOfflineStream\0")?,
            destroy_stream: *lib.get(b"SherpaOnnxDestroyOfflineStream\0")?,
            accept_waveform: *lib.get(b"SherpaOnnxAcceptWaveformOffline\0")?,
            decode: *lib.get(b"SherpaOnnxDecodeOfflineStream\0")?,
            get_result: *lib.get(b"SherpaOnnxGetOfflineStreamResult\0")?,
            destroy_result: *lib.get(b"SherpaOnnxDestroyOfflineRecognizerResult\0")?,
            _lib: lib,
        })
    }
}

pub(crate) fn cstring(path: &Path) -> Result<CString> {
    CString::new(path.to_string_lossy().into_owned()).map_err(|_| anyhow!("path contains a NUL byte"))
}

impl Recognizer {
    /// Loads the model in `model_dir` with the library in `runtime_dir`.
    pub fn load(runtime_dir: &Path, model_dir: &Path, num_threads: i32) -> Result<Self> {
        let api = load_api(runtime_dir)?;
        let tokens = cstring(&model_dir.join("tokens.txt"))?;
        let encoder = cstring(&model_dir.join("encoder.int8.onnx"))?;
        let decoder = cstring(&model_dir.join("decoder.int8.onnx"))?;
        let joiner = cstring(&model_dir.join("joiner.int8.onnx"))?;
        let model_type = CString::new(if is_quick(model_dir) { "" } else { "nemo_transducer" }).unwrap();
        let quick = QUICK_FILES[..4].iter().map(|f| cstring(&model_dir.join(f))).collect::<Result<Vec<_>>>()?;
        let provider = CString::new("cpu").unwrap();
        let method = CString::new("greedy_search").unwrap();

        // Every field the library does not need stays zero (NULL strings mean "default").
        let mut config: SherpaOnnxOfflineRecognizerConfig = unsafe { std::mem::zeroed() };
        config.feat_config.sample_rate = 16_000;
        config.feat_config.feature_dim = 80;
        if is_quick(model_dir) {
            config.model_config.moonshine.preprocessor = quick[0].as_ptr();
            config.model_config.moonshine.encoder = quick[1].as_ptr();
            config.model_config.moonshine.uncached_decoder = quick[2].as_ptr();
            config.model_config.moonshine.cached_decoder = quick[3].as_ptr();
        } else {
            config.model_config.transducer.encoder = encoder.as_ptr();
            config.model_config.transducer.decoder = decoder.as_ptr();
            config.model_config.transducer.joiner = joiner.as_ptr();
        }
        config.model_config.tokens = tokens.as_ptr();
        config.model_config.num_threads = num_threads;
        config.model_config.provider = provider.as_ptr();
        config.model_config.model_type = model_type.as_ptr();
        config.decoding_method = method.as_ptr();

        let handle = unsafe { (api.create_recognizer)(&config) };
        if handle.is_null() {
            return Err(anyhow!("sherpa-onnx could not load the speech model"));
        }
        Ok(Self { api, handle, model_dir: model_dir.to_path_buf() })
    }

    /// Decodes 16 kHz mono samples and returns the trimmed text.
    pub fn transcribe(&self, pcm_16k_mono: &[f32]) -> Result<String> {
        if pcm_16k_mono.is_empty() {
            return Ok(String::new());
        }
        let n = i32::try_from(pcm_16k_mono.len()).map_err(|_| anyhow!("audio clip is too long"))?;
        unsafe {
            let stream = (self.api.create_stream)(self.handle);
            if stream.is_null() {
                return Err(anyhow!("sherpa-onnx could not create a stream"));
            }
            (self.api.accept_waveform)(stream, 16_000, pcm_16k_mono.as_ptr(), n);
            (self.api.decode)(self.handle, stream);
            let result = (self.api.get_result)(stream);
            let text = if result.is_null() || (*result).text.is_null() {
                String::new()
            } else {
                CStr::from_ptr((*result).text).to_string_lossy().trim().to_string()
            };
            if !result.is_null() {
                (self.api.destroy_result)(result);
            }
            (self.api.destroy_stream)(stream);
            Ok(text)
        }
    }
}

struct Slot {
    recognizer: Option<Arc<Recognizer>>,
    last_used: Instant,
    /// The model that last failed to load, so a broken setup is not retried every phrase.
    failed: Option<PathBuf>,
}

/// Files of the Quick English model (Moonshine Base), in the order the library wants them.
pub const QUICK_FILES: [&str; 5] =
    ["preprocess.onnx", "encode.int8.onnx", "uncached_decode.int8.onnx", "cached_decode.int8.onnx", "tokens.txt"];

fn is_quick(model_dir: &Path) -> bool {
    model_dir.join(QUICK_FILES[0]).is_file()
}

/// Quick English has its own place, so it can answer while the larger model loads or decodes.
fn slot(quick: bool) -> &'static Mutex<Slot> {
    static SLOTS: OnceLock<[Mutex<Slot>; 2]> = OnceLock::new();
    let slots = SLOTS.get_or_init(|| {
        std::thread::spawn(|| loop {
            std::thread::sleep(Duration::from_secs(60));
            for quick in [false, true] {
                if let Ok(mut s) = slot(quick).lock() {
                    if s.recognizer.is_some() && s.last_used.elapsed() > IDLE_UNLOAD {
                        s.recognizer = None;
                        log::info!("Released an idle speech model");
                    }
                }
            }
        });
        [false, true].map(|_| Mutex::new(Slot { recognizer: None, last_used: Instant::now(), failed: None }))
    });
    &slots[quick as usize]
}

/// Frees the memory of a model that is not needed now.
pub fn release(model_dir: &Path) {
    // Never wait here: a model that is still loading holds the lock.
    if let Ok(mut s) = slot(is_quick(model_dir)).try_lock() {
        if s.recognizer.as_ref().is_some_and(|r| r.model_dir == model_dir) {
            s.recognizer = None;
        }
    }
}

/// Real cores only, at most 4. Measured on 4 cores, 8 threads took about three times as long as 4.
fn threads() -> i32 {
    num_cpus::get_physical().clamp(2, 4) as i32
}

/// Whether `model_dir` is in memory. False while it is still loading.
pub fn is_loaded(model_dir: &Path) -> bool {
    slot(is_quick(model_dir)).try_lock().is_ok_and(|s| s.recognizer.as_ref().is_some_and(|r| r.model_dir == model_dir))
}

/// Returns the loaded recognizer for `model_dir`, loading it on first use.
/// Blocking: call from a blocking thread.
pub fn get(runtime_dir: &Path, model_dir: &Path) -> Result<Arc<Recognizer>> {
    let mut s = slot(is_quick(model_dir)).lock().map_err(|_| anyhow!("speech engine lock poisoned"))?;
    s.last_used = Instant::now();
    if let Some(r) = &s.recognizer {
        if r.model_dir == model_dir {
            return Ok(r.clone());
        }
    }
    if s.failed.as_deref() == Some(model_dir) {
        return Err(anyhow!("in-memory Parakeet unavailable; using the runner"));
    }
    s.recognizer = None;
    let started = Instant::now();
    match Recognizer::load(runtime_dir, model_dir, threads()) {
        Ok(r) => {
            log::info!("Loaded {} in memory in {} ms", model_dir.display(), started.elapsed().as_millis());
            let r = Arc::new(r);
            s.recognizer = Some(r.clone());
            s.failed = None;
            Ok(r)
        }
        Err(e) => {
            log::warn!("In-memory speech model failed to load: {e:#}");
            s.failed = Some(model_dir.to_path_buf());
            Err(e)
        }
    }
}

/// Starts loading in the background so the model is ready when the phrase ends.
pub fn prewarm(runtime_dir: PathBuf, model_dir: PathBuf) {
    std::thread::spawn(move || {
        let _ = get(&runtime_dir, &model_dir);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_library_is_an_error_not_a_crash() {
        let dir = std::env::temp_dir().join("openskydive-no-sherpa");
        let _ = std::fs::create_dir_all(&dir);
        assert!(Recognizer::load(&dir, &dir, 2).is_err());
    }

    /// Decodes a real clip when SHERPA_TEST_RUNTIME and SHERPA_TEST_MODEL point at the
    /// v1.13.8 library folder and a Parakeet TDT v3 model folder (with test_wavs/0.wav).
    #[test]
    #[ignore]
    fn decodes_a_real_clip() {
        let runtime = PathBuf::from(std::env::var("SHERPA_TEST_RUNTIME").unwrap());
        let model = PathBuf::from(std::env::var("SHERPA_TEST_MODEL").unwrap());
        let wav = hound_like_read(&model.join("test_wavs/0.wav"));
        let t = Instant::now();
        let r = get(&runtime, &model).unwrap();
        eprintln!("load {} ms", t.elapsed().as_millis());
        for _ in 0..3 {
            let t = Instant::now();
            let text = r.transcribe(&wav).unwrap();
            eprintln!("decode {} ms: {text}", t.elapsed().as_millis());
            assert!(!text.is_empty());
        }
    }

    /// The bundled model reads commands. QUICK_TEST_MODEL is its folder; QUICK_TEST_WAV a 16 kHz
    /// clip that says "Open YouTube".
    #[test]
    #[ignore]
    fn quick_english_reads_a_command() {
        let runtime = PathBuf::from(std::env::var("SHERPA_TEST_RUNTIME").unwrap());
        let model = PathBuf::from(std::env::var("QUICK_TEST_MODEL").unwrap());
        let wav = hound_like_read(Path::new(&std::env::var("QUICK_TEST_WAV").unwrap()));
        let t = Instant::now();
        let r = get(&runtime, &model).unwrap();
        eprintln!("load {} ms", t.elapsed().as_millis());
        assert!(is_loaded(&model));
        for _ in 0..3 {
            let t = Instant::now();
            let text = r.transcribe(&wav).unwrap();
            eprintln!("decode {} ms: {text}", t.elapsed().as_millis());
            assert!(text.to_lowercase().contains("open youtube"));
        }
        release(&model);
        assert!(!is_loaded(&model));
    }

    /// Times a phrase alone, and while background speech is being checked for the wake name.
    #[test]
    #[ignore]
    fn times_a_phrase_with_background_speech() {
        let runtime = PathBuf::from(std::env::var("SHERPA_TEST_RUNTIME").unwrap());
        let model = PathBuf::from(std::env::var("SHERPA_TEST_MODEL").unwrap());
        let wav = hound_like_read(&model.join("test_wavs/0.wav"));
        let clip = |secs: usize| -> Vec<f32> { wav.iter().copied().cycle().take(secs * 16_000).collect() };
        for threads in [2, 4, 8] {
            let r = Arc::new(Recognizer::load(&runtime, &model, threads).unwrap());
            let _ = r.transcribe(&clip(3));
            let time = |secs: usize| {
                let mut ms: Vec<u128> = (0..5).map(|_| { let t = Instant::now(); r.transcribe(&clip(secs)).unwrap(); t.elapsed().as_millis() }).collect();
                ms.sort();
                ms[2]
            };
            eprintln!("{threads} threads alone: 2 s {} ms, 4 s {} ms, 12 s {} ms", time(2), time(4), time(12));
            let on = Arc::new(std::sync::atomic::AtomicBool::new(true));
            let (flag, other, busy) = (on.clone(), r.clone(), clip(12));
            let noise = std::thread::spawn(move || while flag.load(std::sync::atomic::Ordering::Relaxed) { let _ = other.transcribe(&busy); });
            eprintln!("{threads} threads with background: 4 s {} ms", time(4));
            on.store(false, std::sync::atomic::Ordering::Relaxed);
            noise.join().unwrap();
        }
    }

    /// Minimal 16-bit PCM mono WAV reader for the test above.
    fn hound_like_read(path: &Path) -> Vec<f32> {
        let bytes = std::fs::read(path).unwrap();
        let data = bytes.windows(4).position(|w| w == b"data").unwrap() + 8;
        bytes[data..].chunks_exact(2).map(|c| i16::from_le_bytes([c[0], c[1]]) as f32 / 32768.0).collect()
    }
}
