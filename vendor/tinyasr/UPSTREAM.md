# Vendored `tinyasr` source

Khairn vendors the pure-Rust source of [`dkaraush/tinyasr`](https://github.com/dkaraush/tinyasr) from a single pinned commit so local builds and CI stay offline and MIT-compatible.

- Upstream repository: `https://github.com/dkaraush/tinyasr`
- Pinned commit: `c2e03f26442ab2e4b9e14c3919a85eede2f86d84` (2026-12-29)
- License: `Apache-2.0` (see `LICENSE` in this directory)
- Dependencies: none (`[dependencies]` is empty)

## Why vendored instead of crates.io or a git dependency

1. `tinyasr = "0.1.0"` on crates.io (published 2026-12-16) is licensed `GPL-3.0-or-later` and predates both the v10 API and context biasing (`set_context`). Upstream relicensed to `Apache-2.0` on 2026-12-29 (`ded454fb`).
2. The upstream git repository commits 35 model files (`models/*.tzf.gz`, about 1.25 GB) without Git LFS. A Cargo `git = ...` dependency downloads that full weight archive on every uncached CI build and breaks `--offline` checks.

## Local changes

All files under `src/` match upstream commit `c2e03f26442ab2e4b9e14c3919a85eede2f86d84` byte for byte. `Cargo.toml` carries two packaging trims:

- Removed `[profile.release]` to avoid Cargo warnings when included as a path dependency.
- Changed `crate-type` from `["rlib", "staticlib"]` to `["rlib"]` to skip building an unused C static library.

Root `Cargo.toml` lists `"vendor/tinyasr"` in `exclude` so workspace `rustfmt` and `clippy -D warnings` leave upstream code untouched. Model weights (`en-ru-uk.tzf`, `silero_vad.onnx`, `tinylid.bin`) are never committed here.
