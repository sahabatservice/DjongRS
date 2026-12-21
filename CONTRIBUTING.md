# Contributing to DjongRS

Thank you for your interest in contributing to DjongRS.

## Core Principles

1. **Zero external crates**: DjongRS must depend exclusively on the Rust standard library (`std`). Pull requests that add entries under `[dependencies]` in `Cargo.toml` will not be accepted.
2. **Rust 2021 idiomatic safety**: Avoid `unsafe` code, document all public items with `///` doc comments, and keep functions concise and readable.
3. **Bilingual documentation**: Documentation changes should keep English (`docs/*.md`) and Bahasa Indonesia (`docs/id/*.md`) synchronized.
4. **No emojis**: Keep source code, CLI output, and documentation clean and free of emojis.

## Submitting Changes

1. Fork the repository and create a topic branch from `main`.
2. Add or update unit tests under `#[cfg(test)]` covering your changes.
3. Run `cargo test --verbose` and `cargo run --bin djongrs -- build:docs` to verify tests and documentation builds pass.
4. Open a pull request describing the motivation, behavior, and test coverage.
