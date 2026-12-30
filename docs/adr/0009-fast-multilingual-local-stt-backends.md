# ADR-0009: Fast multilingual local STT backends (EN/RU benchmark)

**Date**: 2026-12-30
**Status**: proposed
**Deciders**: Khairn maintainer

## Context

Khairn v0.4.0 runs live speech-to-text exclusively through `whisper.cpp` subprocess calls (`ggml-base.bin` on Lite, `ggml-large-v3-turbo-q5_0.bin` on Balanced, and `ggml-large-v3-turbo-q8_0.bin` on Pro). That requires users to install `whisper-cli` externally (via Homebrew on macOS or a package manager on Linux), blocks true streaming partial captions, and spawns a fresh model load per utterance. On an 8 GB Apple M1, `ggml-large-v3-turbo-q5_0.bin` takes over 4 seconds per clip and spikes above 750 MB RSS.

GitHub issue #4 tracks benchmarking `dkaraush/tinyasr` (`en-ru-uk.tzf`, Apache-2.0, pure Rust) and `Parakeet TDT 0.6B v3` INT8 (`sherpa-onnx` v2.0.4, `CC-BY-4.0`) against `whisper.cpp` across English, Russian, and mixed EN/RU code-switching audio before changing the default hardware packs in issue #5.

## Decision

Proposed tier mapping for v0.5.0 (pending maintainer sign-off before implementing issue #5):

1. Use `tinyasr` (`en-ru-uk.tzf` + `silero_vad.onnx` + `tinylid.bin`) as the default local STT backend for `Lite` and `Balanced`, compiled directly into Khairn with `set_context` biasing fed from the meeting title and rolling transcript prompt.
2. Keep `whisper-large-v3-turbo-q8_0.bin` as the `Pro` default for unhinted intra-sentence EN/RU code-switching, where it scored the lowest mixed WER (`3.3%`). Keep existing installed `whisper.cpp` models recognized as valid fallbacks so v0.4.0 users do not lose working setups.
3. Do not ship `Parakeet TDT 0.6B v3` (`sherpa-onnx-offline`) inside default mode packs. Keep `ParakeetSttEngine` in `crates/khairn-stt` for discovery when a user installs `sherpa-onnx-offline` manually.

## Benchmark setup

- Host: Apple M1, 8 GB RAM, 8 logical CPUs, macOS 27.4 (`26D5036l`)
- Command: `./target/release/khairn bench-stt <manifest.json> --models-dir <dir> --threads 4 --format json`
- Runtimes: `whisper.cpp 1.9.6` (`whisper-cli`), `tinyasr` vendored at commit `c2e03f26442ab2e4b9e14c3919a85eede2f86d84` (`Apache-2.0`), `sherpa-onnx-offline v2.0.4` (`osx-arm64-static-no-tts`)
- Corpus: 14 deterministic 16 kHz mono PCM16 WAV clips totaling 84.87 s (ephemeral, outside git):
  - `en` (3 clips, 20.78 s): macOS `say -v Samantha`
  - `ru` (3 clips, 20.88 s): macOS `say -v Milena`
  - `mixed_en_ru` (3 clips, 17.99 s): spliced `Milena` Russian phrases with `Samantha` English engineering terms (`SQLite migration`, `staging deploy`, `PipeWire audio pipeline`, `latency in production`, `Kubernetes monitoring`, `release notes`), each carrying a matching `contextHint`
  - `auto_switch` (3 clips, 17.23 s): alternating EN, RU, EN clips evaluated in automatic language mode
  - `silence` (2 clips, 8.00 s): 4 s digital silence and 4 s Gaussian noise (`RMS 0.002`)
- Plus one real human-voice sanity check: `test_wavs/en.wav` from `csukuangfj/sherpa-onnx-nemo-parakeet-tdt-0.6b-v3-int8` (3.85 s, JFK quote).

Note on RSS measurement: `whisper.cpp` and `sherpa-onnx` peak RSS come from `/usr/bin/time -l`. `tinyasr` runs in-process, so its RSS comes from `/bin/ps -o rss=` of the `khairn` CLI process after decoding. Subprocess `Load ms` reads `0` because `whisper-cli` and `sherpa-onnx-offline` reload weights inside each invocation; `Warm Init ms` reports `sherpa-onnx`'s `recognizer created in` stderr timer.

## Measured results

| Backend | Disk size | Load ms | Cold RTF | Warm RTF | Warm Init ms | p50 ms | p95 ms | Peak RSS MB | EN WER | RU WER | Mixed WER | Auto WER | LID acc | Silence hall. |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `whisper:ggml-base.bin` | 141 MiB | 0 | 0.113x | - | - | 581 | 687 | 369.3 | 13.8% | 8.3% | 23.3% | 4.7% | - | 1 |
| `whisper:ggml-small.bin` | 465 MiB | 0 | 0.291x | - | - | 1661 | 1878 | 806.7 | 10.3% | 10.4% | 26.7% | 2.3% | - | 2 |
| `whisper:ggml-large-v3-turbo-q5_0.bin` | 547 MiB | 0 | 0.730x | - | - | 4382 | 4942 | 750.4 | 10.3% | 10.4% | 3.3% | 0.0% | - | 1 |
| `tinyasr:fixed` | 37.4 MiB gz | 183 | 0.014x | - | 183 | 101 | 109 | 115.8 | 8.6% | 10.4% | 20.0% | 2.3% | 100.0% | 0 |
| `tinyasr:auto` | 37.4 MiB gz | 183 | 0.016x | - | 183 | 119 | 134 | 118.0 | 8.6% | 10.4% | 20.0% | 2.3% | 100.0% | 0 |
| `tinyasr:auto+context` | 37.4 MiB gz | 183 | 0.017x | - | 183 | 120 | 133 | 118.1 | 8.6% | 10.4% | 6.7% | 2.3% | 100.0% | 0 |
| `parakeet-v3:cpu` | 640.5 MiB | 0 | 0.238x | 0.106x | 888 | 1467 | 1549 | 1130.9 | 12.1% | 12.5% | 16.7% | 0.0% | - | 0 |
| `parakeet-v3:coreml` | 640.5 MiB | 0 | 0.232x | 0.103x | 865 | 1453 | 1510 | 1150.8 | 12.1% | 12.5% | 16.7% | 0.0% | - | 0 |

### Real human speech sanity check (`en.wav`, 3.85 s)

- `whisper:ggml-base.bin` (552 ms): `"Ask not what your country can do for you. Ask what you can do for your country."`
- `whisper:ggml-small.bin` (1271 ms): `"Ask not what your country can do for you. Ask what you can do for your country."`
- `whisper:ggml-large-v3-turbo-q5_0.bin` (4224 ms, slower than real time): `"Ask not what your country can do for you. Ask what you can do for your country."`
- `tinyasr:fixed` (61 ms, `en`) / `tinyasr:auto` (70 ms, `en`): `"Ask not what your country can do for you, ask what you can do for your country."`
- `parakeet-v3:cpu` (1220 ms) / `parakeet-v3:coreml` (1249 ms): `"Ask not what your country can do for you, ask what you can do for your country."`

### Why clean EN and RU WER sit near 8% to 12%

Almost every error on `en` and `ru` came from inverse text normalization rather than misheard words:

- Reference `"forty percent"` vs hypothesis `"40%"` (`en_3`)
- Reference `"SHA256"` vs hypothesis `"SHA-256"` or `"SHA 256"` (`en_2`)
- Reference `"ноль пять ноль"` vs hypothesis `"0.5.0"` or `"050"` (`ru_2`)
- Reference `"сорок процентов"` vs hypothesis `"40%"` (`ru_3`)

Parakeet also split `"SQLite"` into `"SQ Lite"`, inserted `"the"` for `"a"` (`"the lock free ring buffer"`), and dropped `"и"` in `ru_2`.

### Verbatim mixed EN/RU and silence outputs

| Clip | `whisper-large-v3-turbo-q5_0` | `tinyasr:auto` (no hint) | `tinyasr:auto+context` | `parakeet-v3:cpu` |
| --- | --- | --- | --- | --- |
| `mixed_1` | `"Давайте проверим. SQLite migration. И запустим. Staging deploy. До пятницы."` | `"Давайте проверим SQLite Migration и запустим. До пятницы..."` | `"Давайте проверим SQLite Migration и запустим Staging Deploy до пятницы..."` | `"Давайте проверим SQ Light Migration и запустим. Staging deploy до пятницы."` |
| `mixed_2` | `"Нам нужно обновить Pipewire Audio Pipeline и проверить Latency and Production."` | `"Нам нужно обновить pipewire audio pipeline и проверить latency and production."` | `"Нам нужно обновить pipewire audio pipeline и проверить latency and production."` | `"Нам нужно обновить Пай Аудио Папилайн и проверить Latency in Production."` |
| `mixed_3` | `"После релиза добавим Kubernetes Monitoring и обновим Release Notes."` | `"После релиза добавим Cubernetes monitoring и обновим."` | `"После релиза добавим Kubernetes monitoring и обновим Release Nodes."` | `"После релиза добавим Kubernetes Monitoring и обновим Release Notes."` |
| `silence_pure` | `"you"` | `""` | `""` | `""` |
| `silence_noise` | `"."` | `""` | `""` | `""` |

Without context hints, `tinyasr` dropped `"Staging deploy"` and `"release notes"` because each session runs in one fixed language (`ru`). Passing `contextHint` via `Transcription::set_context` recovered `"Staging Deploy"` and `"Kubernetes"`, cutting mixed WER from `20.0%` to `6.7%` (CER from `15.1%` to `1.4%`) while adding only 32 ms across the whole 14-clip run. `whisper-small` hallucinated `"you"` and `"ლლლლლლლლლ"` on silence and noise; `tinyasr` and Parakeet stayed completely silent.

## Packaging, license, and vendoring trade-offs

| Backend | License | External runtime | macOS `arm64` / Linux `x86_64` install path |
| --- | --- | --- | --- |
| `tinyasr` | `Apache-2.0` (commit `c2e03f26`) | None (in-process Rust) | Direct `.gz` download from `TelegramMessenger/TinyASR` (37.4 MiB) |
| `whisper.cpp` | `MIT` | `whisper-cli` | Homebrew on macOS; distro package on Linux |
| `Parakeet v3` (`sherpa-onnx`) | `CC-BY-4.0` weights, `Apache-2.0` runtime | `sherpa-onnx-offline` (32 MiB) | No Homebrew formula or Ubuntu/Debian `apt` package; requires GitHub release tarball |

### Vendoring pure-Rust `tinyasr` (`vendor/tinyasr/`)

- **Pros**: Zero Cargo dependencies; avoids `crates.io` `tinyasr 0.1.0` (which is still `GPL-3.0-or-later` and predates v10 and `set_context`); avoids pulling 1.25 GB of raw `.tzf.gz` weights from the upstream git repo; keeps `cargo test --workspace --offline` working in CI; removes the Homebrew/package-manager prerequisite for STT.
- **Cons**: Adds 796 KB of upstream Rust source to this repository; pulling upstream updates requires manual commit bumps and re-verification; `vendor/tinyasr` isolates localized `unsafe` blocks for SIMD and threading (`kernels.rs`, `lid/gemm.rs`, `par.rs`) alongside unused `no_std`/C-API files (`compat.rs`, `ffi.rs`, `lid/ffi.rs`, `no_std_runtime.rs`), while `khairn-stt` stays `#![forbid(unsafe_code)]`; `cargo fmt --all` recurses into local path dependencies even when excluded, so `Makefile` and `.github/workflows/ci.yml` must use `cargo fmt` without `--all`; upstream currently emits 1 `dead_code` warning (`LangInfo::code0`).

## Alternatives considered

### Alternative 1: Ship `Parakeet TDT 0.6B v3` on Balanced and Pro
- **Pros**: Zero silence hallucinations, `0.0%` auto-switch WER without a separate LID model, built-in punctuation.
- **Cons**: Uses `1,130.9 MB` to `1,150.8 MB` peak RSS (nearly 10x `tinyasr` and 1.5x Whisper Turbo), downloads `640.5 MiB` plus a `32 MiB` external binary with no Homebrew or `apt` package, runs 6.5x slower warm (`0.106x` vs `0.016x`) than `tinyasr`, and scored `16.7%` on mixed EN/RU because it transliterated `"PipeWire audio pipeline"` into Cyrillic (`"Пай Аудио Папилайн"`). `--provider=coreml` gave no real speedup over `--provider=cpu` on the static v2.0.4 build (`0.103x` vs `0.106x`).
- **Why not**: On an 8 GB desktop running an LLM alongside STT, a 1.13 GB speech process with worse code-switching than Whisper Turbo is hard to justify.

### Alternative 2: Keep `whisper-large-v3-turbo-q5_0.bin` on Balanced (Option B)
- **Pros**: Keeps `3.3%` unhinted mixed EN/RU WER on Balanced without relying on context hints.
- **Cons**: Runs at `0.730x` RTF (p50 `4,382 ms`) and `750 MB` RSS on Apple M1, hallucinates `"you"` on silence, still requires external `whisper-cli`, and lacks live streaming partials.
- **Why not**: The maintainer can choose Option B when reviewing this ADR if unhinted code-switching on Balanced matters more than speed, RAM, and zero-dependency streaming.

## Consequences

### Positive
- Lite and Balanced gain live streaming partials (`isFinal: false` updates already supported by the React UI), 183 ms load time, ~118 MB RSS, ~62x realtime speed on M1, zero silence hallucinations, and zero external CLI setup.
- Pro keeps `whisper-large-v3-turbo-q8_0.bin` for heavy bilingual calls with unpredicted English jargon.
- `ParakeetSttEngine` stays usable if a user explicitly installs `sherpa-onnx-offline`.

### Negative
- Unhinted mid-sentence code-switching on `tinyasr` drops English words when the speaker is in Russian mode; prompt/hotword biasing (`set_context`) closes most of that gap but depends on relevant vocabulary being present in the meeting title, notes, or prior lines.
- Benchmark numbers come from a single Apple M1 (8 GB) host and primarily synthetic TTS clips (plus one 3.85 s human-voice clip). Real noisy meeting rooms and Linux `x86_64` CPUs will differ.

### Risks
- Upstream `tinyasr` is young (`v0.1.0`, file format v10). Mitigation: pin to commit `c2e03f26442ab2e4b9e14c3919a85eede2f86d84` and verify downloaded weight headers before swapping `.part` files into place during issue #5.
- `tinyasr` emits no native multi-language decoding within one session. Mitigation: keep `SelfUser` and `RemoteParticipants` on separate `tinyasr::Session` instances so each channel detects its own language independently, and let users override language to `en` or `ru` in Settings.
