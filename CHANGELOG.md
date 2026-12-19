# cargo-yml - CHANGELOG


## [Unreleased]

[Unreleased]: https://github.com/najamelan/cargo-yml/compare/0.1.0...dev


## [0.1.0] - 2026-12-19

[0.1.0]: https://github.com/najamelan/cargo-yml/tree/0.1.0

### Added

  - First version: generates Cargo.toml from Cargo.yml, replacing cargo-yaml.
    - Values get the type cargo expects at their key: `version: 0.8`, `edition: 2024` and `rust-version: 1.80`
      become strings, `opt-level: 3` stays an integer.
    - The layout of Cargo.toml follows Cargo.yml: inline tables for `{ … }`, sections for indented mappings.
    - Regenerates the workspace root, its members and path dependencies too.
    - Warns instead of overwriting a Cargo.toml that was edited by hand.
    - `cargo yml check [--staged]`, for CI and a pre-commit hook.
