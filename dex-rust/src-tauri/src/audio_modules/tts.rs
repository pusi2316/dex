use crate::audio_modules::speech::{
    lexicon::Lexicon, normalize::normalize, phonemize::Phonemizer, unknown::UnknownWords,
};
use rodio::buffer::SamplesBuffer;
use rodio::{ChannelCount, DeviceSinkBuilder, MixerDeviceSink, Player, SampleRate};
use sherpa_onnx::{
    GenerationConfig, OfflineTts, OfflineTtsConfig, OfflineTtsKokoroModelConfig, OfflineTtsModelConfig,
};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

// Embedded and written out at startup because the engine only takes file paths,
// and a path relative to the source tree would break once the app is bundled.
const EXTRA_LEXICON: &str = include_str!("../../tts/lexicon-extra.txt");

const REQUIRED_FILES: [&str; 5] = ["model.onnx", "voices.bin", "tokens.txt", "lexicon-us-en.txt", "dict"];

// 4 threads measured fastest on the dev machine; all 8 hyperthreads was about 2x slower.
const THREADS: i32 = 4;
// "af_heart" in the multi-lang v1.0 voice table.
const SPEAKER_ID: i32 = 3;

struct Engine {
    tts: Mutex<OfflineTts>,
    // Dropping the sink stops all playback, so it lives as long as the engine.
    sink: MixerDeviceSink,
    // Without it the engine's own lexicon route is used, which skips words it lacks.
    phonemizer: Option<Phonemizer>,
    unknown: UnknownWords,
}

pub struct TtsState {
    engine: Option<Engine>,
}

impl TtsState {
    // Never fails: speech quality is not worth a crash, so any problem leaves the
    // state without an engine and the caller falls back to macOS `say`.
    pub fn load(model_dir: Option<String>, data_dir: &Path) -> Self {
        let Some(model_dir) = model_dir else {
            eprintln!("TTS_MODEL_DIR is not set; speaking with macOS say");
            return TtsState { engine: None };
        };

        match Engine::new(Path::new(&model_dir), data_dir) {
            Ok(engine) => TtsState { engine: Some(engine) },
            Err(e) => {
                eprintln!("Kokoro unavailable ({e}); speaking with macOS say");
                TtsState { engine: None }
            }
        }
    }

    pub fn is_ready(&self) -> bool {
        self.engine.is_some()
    }

    // Blocks until the whole reply has been spoken, so callers run it off the
    // async runtime. Playback starts as soon as the first sentence is generated.
    pub fn speak(&self, text: &str) -> Result<(), String> {
        let engine = self.engine.as_ref().ok_or("no engine loaded")?;
        let Some((text, config)) = engine.plan(text) else {
            return Ok(());
        };
        let player = Arc::new(Player::connect_new(engine.sink.mixer()));

        {
            let tts = engine.tts.lock().unwrap_or_else(|e| e.into_inner());
            let channels = ChannelCount::new(1).ok_or("invalid channel count")?;
            let sample_rate = u32::try_from(tts.sample_rate())
                .ok()
                .and_then(SampleRate::new)
                .ok_or("invalid sample rate")?;

            // The engine requires a 'static callback, so it owns its own handle on
            // the player; we keep ours to wait for playback to finish.
            let callback_player = Arc::clone(&player);
            let callback = move |samples: &[f32], _progress: f32| {
                callback_player.append(SamplesBuffer::new(channels, sample_rate, samples.to_vec()));
                true
            };

            tts.generate_with_config(&text, &config, Some(callback))
                .ok_or("generation failed")?;
        }

        // The lock is released before waiting so the next reply can start synthesising
        // while this one finishes playing.
        player.sleep_until_end();
        Ok(())
    }

    #[cfg(test)]
    fn synthesize(&self, text: &str) -> Result<(Vec<f32>, i32), String> {
        let engine = self.engine.as_ref().ok_or("no engine loaded")?;
        let Some((text, config)) = engine.plan(text) else {
            return Ok((Vec::new(), 24000));
        };
        let tts = engine.tts.lock().unwrap_or_else(|e| e.into_inner());
        let audio = tts
            .generate_with_config(&text, &config, None::<fn(&[f32], f32) -> bool>)
            .ok_or("generation failed")?;
        Ok((audio.samples().to_vec(), audio.sample_rate()))
    }
}

impl Engine {
    fn new(model_dir: &Path, data_dir: &Path) -> Result<Self, String> {
        let missing = missing_files(model_dir);
        if !missing.is_empty() {
            return Err(format!("{} is missing {}", model_dir.display(), missing.join(", ")));
        }

        let extra_lexicon = write_extra_lexicon(data_dir)?;
        let dir = model_dir.display();

        let config = OfflineTtsConfig {
            model: OfflineTtsModelConfig {
                kokoro: OfflineTtsKokoroModelConfig {
                    model: Some(format!("{dir}/model.onnx")),
                    voices: Some(format!("{dir}/voices.bin")),
                    tokens: Some(format!("{dir}/tokens.txt")),
                    dict_dir: Some(format!("{dir}/dict")),
                    lexicon: Some(lexicon_list(model_dir, &extra_lexicon)),
                    length_scale: 1.0,
                    ..Default::default()
                },
                num_threads: THREADS,
                debug: false,
                ..Default::default()
            },
            ..Default::default()
        };

        let tts = OfflineTts::create(&config).ok_or("the engine could not load the model")?;
        let sink = DeviceSinkBuilder::open_default_sink().map_err(|e| format!("no audio output: {e}"))?;

        let stock_lexicon = model_dir.join("lexicon-us-en.txt");
        let phonemizer = match Lexicon::load(&[stock_lexicon.as_path(), extra_lexicon.as_path()]) {
            Ok(lexicon) => Some(Phonemizer::new(lexicon)),
            Err(e) => {
                eprintln!("speech lexicon unavailable ({e}); words missing from the model's lexicon will be skipped");
                None
            }
        };
        let unknown = UnknownWords::load(data_dir.join("tts").join("unknown-words.txt"));

        Ok(Engine {
            tts: Mutex::new(tts),
            sink,
            phonemizer,
            unknown,
        })
    }

    // Prepares a reply for the engine: markdown and numbers become words, then every word
    // becomes phonemes ourselves so nothing is skipped. None means there is nothing to say.
    fn plan(&self, raw: &str) -> Option<(String, GenerationConfig)> {
        let text = normalize(raw);
        let mut config = generation_config();

        match &self.phonemizer {
            Some(phonemizer) => {
                let result = phonemizer.phonemize(&text);
                self.unknown.record(&result.unknown);
                if result.sentences.is_empty() {
                    return None;
                }
                config.phoneme_codepoints = Some(
                    result
                        .sentences
                        .iter()
                        .map(|sentence| sentence.chars().map(|c| c as i32).collect())
                        .collect(),
                );
            }
            None if text.is_empty() => return None,
            None => {}
        }

        Some((text, config))
    }
}

fn generation_config() -> GenerationConfig {
    GenerationConfig {
        sid: SPEAKER_ID,
        speed: 1.0,
        ..Default::default()
    }
}

fn missing_files(model_dir: &Path) -> Vec<&'static str> {
    REQUIRED_FILES
        .iter()
        .copied()
        .filter(|name| !model_dir.join(name).exists())
        .collect()
}

// The engine takes several lexicon files as one comma-separated string.
fn lexicon_list(model_dir: &Path, extra_lexicon: &Path) -> String {
    format!("{},{}", model_dir.join("lexicon-us-en.txt").display(), extra_lexicon.display())
}

fn write_extra_lexicon(data_dir: &Path) -> Result<PathBuf, String> {
    let dir = data_dir.join("tts");
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;

    let path = dir.join("lexicon-extra.txt");
    fs::write(&path, EXTRA_LEXICON).map_err(|e| e.to_string())?;
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::{lexicon_list, missing_files, write_extra_lexicon, TtsState, EXTRA_LEXICON, REQUIRED_FILES};
    use std::fs;
    use std::path::{Path, PathBuf};
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_dir(label: &str) -> PathBuf {
        let nanos = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
        let dir = std::env::temp_dir().join(format!("dex_tts_{label}_{nanos}"));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn missing_files_names_everything_absent() {
        let dir = temp_dir("missing");
        assert_eq!(missing_files(&dir).len(), REQUIRED_FILES.len());

        for name in REQUIRED_FILES {
            fs::write(dir.join(name), "").unwrap();
        }
        assert!(missing_files(&dir).is_empty());
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn lexicon_list_is_comma_separated_with_the_stock_lexicon_first() {
        let list = lexicon_list(Path::new("/m"), Path::new("/x/extra.txt"));
        assert_eq!(list, "/m/lexicon-us-en.txt,/x/extra.txt");
    }

    #[test]
    fn extra_lexicon_is_written_under_the_data_dir() {
        let dir = temp_dir("lexicon");
        let path = write_extra_lexicon(&dir).unwrap();
        assert_eq!(path, dir.join("tts").join("lexicon-extra.txt"));
        assert_eq!(fs::read_to_string(&path).unwrap(), EXTRA_LEXICON);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn every_extra_lexicon_line_has_a_word_and_phonemes() {
        for line in EXTRA_LEXICON.lines().filter(|l| !l.trim().is_empty()) {
            let mut parts = line.split(' ');
            let word = parts.next().unwrap();
            assert_eq!(word, word.to_lowercase(), "words must be lowercase: {line}");
            assert!(parts.next().is_some(), "no phonemes for: {line}");
        }
    }

    #[test]
    fn unset_or_bad_model_dir_leaves_no_engine_instead_of_failing() {
        let data = temp_dir("fallback");
        assert!(!TtsState::load(None, &data).is_ready());
        assert!(!TtsState::load(Some("/definitely/not/a/model".into()), &data).is_ready());
        let _ = fs::remove_dir_all(data);
    }

    // Run with: TTS_MODEL_DIR=/path/to/kokoro-multi-lang-v1_0 cargo test --lib -- --ignored
    #[test]
    #[ignore]
    fn real_model_speaks_staten_through_the_extra_lexicon() {
        let model_dir = std::env::var("TTS_MODEL_DIR").expect("set TTS_MODEL_DIR");
        let data = temp_dir("real");
        let state = TtsState::load(Some(model_dir), &data);
        assert!(state.is_ready(), "engine failed to load");

        let (samples, rate) = state.synthesize("Staten Island is the fifth borough.").unwrap();
        let seconds = samples.len() as f32 / rate as f32;
        assert_eq!(rate, 24000);
        // Measured: 1.53 s when "Staten" is skipped, 2.01 s when it is spoken.
        assert!(seconds > 1.8, "only {seconds:.2}s of audio, so Staten was probably skipped");
        let _ = fs::remove_dir_all(data);
    }

    #[test]
    #[ignore]
    fn real_model_speaks_inflected_words_the_stock_lexicon_lacks() {
        let model_dir = std::env::var("TTS_MODEL_DIR").expect("set TTS_MODEL_DIR");
        let data = temp_dir("inflected");
        let state = TtsState::load(Some(model_dir), &data);
        assert!(state.is_ready(), "engine failed to load");

        let seconds = |text: &str| {
            let (samples, rate) = state.synthesize(text).unwrap();
            samples.len() as f32 / rate as f32
        };
        let without = seconds("The were.");
        let with = seconds("The boroughs were populated.");
        assert!(with > without + 0.8, "with {with:.2}s vs without {without:.2}s");
        let _ = fs::remove_dir_all(data);
    }

    #[test]
    #[ignore]
    fn real_model_speaks_numbers() {
        let model_dir = std::env::var("TTS_MODEL_DIR").expect("set TTS_MODEL_DIR");
        let data = temp_dir("numbers");
        let state = TtsState::load(Some(model_dir), &data);
        assert!(state.is_ready(), "engine failed to load");

        let seconds = |text: &str| {
            let (samples, rate) = state.synthesize(text).unwrap();
            samples.len() as f32 / rate as f32
        };
        let without = seconds("It takes people to finish.");
        let with = seconds("It takes 100-200 people to finish.");
        // Skipped digits would leave the two nearly the same length.
        assert!(with > without + 0.8, "with numbers {with:.2}s vs without {without:.2}s");
        let _ = fs::remove_dir_all(data);
    }
}
