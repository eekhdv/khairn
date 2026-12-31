#![forbid(unsafe_code)]

pub mod diarizer;
pub mod fbank;
pub mod metrics;
pub mod mock_engine;
pub mod parakeet_adapter;
pub mod stabilizer;
pub mod tinyasr_adapter;
pub mod vad_gate;
pub mod whisper_cpp_adapter;

pub use diarizer::{
    discover_speaker_model, AssignedSpeaker, MockSpeakerEmbeddingExtractor,
    OnlineSpeakerClusterer, SpeakerEmbeddingExtractor, TractSpeakerEmbeddingExtractor,
    DIARIZER_WINDOW_FRAMES, DIARIZER_WINDOW_STRIDE, MIN_VALID_SPEAKER_MODEL_BYTES,
    SPEAKER_MODEL_FILENAME,
};
pub use fbank::{
    extract_kaldi_fbank_80, FBANK_FFT_SIZE, FBANK_FRAME_HOP, FBANK_FRAME_LEN, FBANK_NUM_BINS,
    FBANK_SAMPLE_RATE_HZ,
};
pub use metrics::{
    compute_cer, compute_raw_wer, compute_wer, levenshtein_distance, normalize_for_wer,
    tokenize_raw, ErrorRate,
};
pub use mock_engine::MockSttEngine;
pub use parakeet_adapter::{
    build_parakeet_cli_args, discover_parakeet_runtime, find_parakeet_model_dir,
    find_sherpa_onnx_binary, find_sherpa_onnx_binary_from, parse_parakeet_stdout,
    ParakeetBatchResult, ParakeetRuntimeConfig, ParakeetSttEngine, PARAKEET_MODEL_DIR,
};
pub use stabilizer::TranscriptStabilizer;
pub use tinyasr_adapter::{
    default_tinyasr_files, discover_tinyasr_runtime, format_tinyasr_words, resample_to_16khz,
    StreamingSegmentTracker, TinyAsrRuntimeConfig, TinyAsrStreamingSession, TinyAsrSttEngine,
    TINYASR_LID_FILENAME, TINYASR_MODEL_FILENAME, TINYASR_VAD_FILENAME,
};
pub use vad_gate::VadGate;
pub use whisper_cpp_adapter::{
    default_whisper_filename, discover_whisper_runtime, discover_whisper_runtime_for_profile,
    find_whisper_model_for_profile, find_whisper_model_in_dir, normalize_pcm_for_stt,
    parse_whisper_stdout, WhisperCppEngine, WhisperRuntimeConfig,
};
