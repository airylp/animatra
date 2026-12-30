//! The few functions of the C interface of sherpa-onnx 2.0.4 that are needed, found at run time.
//! The structures must match that exact version, the one that `install` downloads.

use std::{
    ffi::{CString, c_char, c_void},
    path::Path,
    ptr::null,
};

type Str = *const c_char;

#[repr(C)]
struct Vits { paths: [Str; 4], scales: [f32; 3], dict: Str }
#[repr(C)]
struct Matcha { paths: [Str; 5], scales: [f32; 2], dict: Str }
#[repr(C)]
struct Kokoro { paths: [Str; 4], scale: f32, more: [Str; 3] }
#[repr(C)]
struct Kitten { paths: [Str; 4], scale: f32, lexicon: Str }
#[repr(C)]
struct Zipvoice { paths: [Str; 6], scales: [f32; 4] }
#[repr(C)]
struct Pocket { paths: [Str; 7], cache: i32 }

/// Settings of every kind of voice; only the last ones are used.
#[repr(C)]
struct Config {
    vits: Vits,
    threads: i32,
    debug: i32,
    provider: Str,
    matcha: Matcha,
    kokoro: Kokoro,
    kitten: Kitten,
    zipvoice: Zipvoice,
    pocket: Pocket,
    supertonic: [Str; 7],
    rule_fsts: Str,
    max_sentences: i32,
    rule_fars: Str,
    silence_scale: f32,
}

#[repr(C)]
struct Generation {
    silence_scale: f32,
    speed: f32,
    sid: i32,
    reference: *const f32,
    reference_len: i32,
    reference_rate: i32,
    reference_text: Str,
    steps: i32,
    extra: Str,
    phonemes: *const i32,
    phoneme_lens: *const i32,
    phoneme_sentences: i32,
    tokens: *const Str,
    token_lens: *const i32,
    token_sentences: i32,
}

#[repr(C)]
struct Audio { samples: *const f32, n: i32, rate: i32 }

type Create = unsafe extern "C" fn(*const Config) -> *const c_void;
type Generate = unsafe extern "C" fn(*const c_void, Str, *const Generation, *const c_void, *mut c_void) -> *const Audio;
type Free = unsafe extern "C" fn(*const Audio);

pub struct Voice {
    tts: *const c_void,
    generate: Generate,
    free: Free,
}

fn open(path: &Path) -> Result<&'static libloading::Library, String> {
    // It stays loaded until the process ends.
    unsafe {
        #[cfg(unix)]
        let l: libloading::Library = {
            use libloading::os::unix::{Library, RTLD_GLOBAL, RTLD_NOW};
            Library::open(Some(path), RTLD_NOW | RTLD_GLOBAL).map_err(|e| e.to_string())?.into()
        };
        #[cfg(not(unix))]
        let l = libloading::Library::new(path).map_err(|e| format!("{}: {e}", path.display()))?;
        Ok(Box::leak(Box::new(l)))
    }
}

fn text(s: &str) -> Result<CString, String> {
    CString::new(s).map_err(|e| e.to_string())
}

impl Voice {
    pub fn load(dir: &Path) -> Result<Self, String> {
        let library = |name: &str| dir.join(format!("{}{name}{}", std::env::consts::DLL_PREFIX, std::env::consts::DLL_SUFFIX));
        // First the one that the other needs, so that it is not looked for in the system.
        open(&library("onnxruntime"))?;
        let lib = open(&library("sherpa-onnx-c-api"))?;
        let files = ["duration_predictor.int8.onnx", "text_encoder.int8.onnx", "vector_estimator.int8.onnx", "vocoder.int8.onnx", "tts.json", "unicode_indexer.bin", "voice.bin"];
        let files = files.map(|f| text(&dir.join(f).to_string_lossy()));
        let mut supertonic = [null(); 7];
        for (to, f) in supertonic.iter_mut().zip(&files) {
            *to = f.as_ref().map_err(Clone::clone)?.as_ptr();
        }
        let threads = std::thread::available_parallelism().map_or(2, |n| n.get() / 2).clamp(1, 4) as i32;
        unsafe {
            // Zero is «not set» for every field.
            let config = Config { threads, provider: c"cpu".as_ptr(), supertonic, max_sentences: 1, silence_scale: 0.2, ..std::mem::zeroed() };
            let create = *lib.get::<Create>(b"SherpaOnnxCreateOfflineTts\0").map_err(|e| e.to_string())?;
            let generate = *lib.get::<Generate>(b"SherpaOnnxOfflineTtsGenerateWithConfig\0").map_err(|e| e.to_string())?;
            let free = *lib.get::<Free>(b"SherpaOnnxDestroyOfflineTtsGeneratedAudio\0").map_err(|e| e.to_string())?;
            let tts = create(&config);
            if tts.is_null() { Err("the voices could not be loaded".into()) } else { Ok(Self { tts, generate, free }) }
        }
    }

    pub fn say(&self, line: &str, lang: &str, speaker: u32, speed: f32) -> Result<Vec<f32>, String> {
        let (line, extra) = (text(line)?, text(&serde_json::json!({"lang": lang}).to_string())?);
        unsafe {
            let g = Generation { silence_scale: 0.2, speed, sid: speaker as i32, steps: 12, extra: extra.as_ptr(), ..std::mem::zeroed() };
            let a = (self.generate)(self.tts, line.as_ptr(), &g, null(), std::ptr::null_mut());
            if a.is_null() || (*a).n <= 0 || (*a).samples.is_null() {
                return Err("the voice could not say the line".into());
            }
            let v = std::slice::from_raw_parts((*a).samples, (*a).n as usize).to_vec();
            let rate = (*a).rate as u32;
            (self.free)(a);
            if rate == super::RATE { Ok(v) } else { Err("unexpected sound format".into()) }
        }
    }
}
