# cargo-yml - CHANGELOG


## [Unreleased]

[Unreleased]: https://github.com/najamelan/cargo-yml/commits/dev

### Added

  - First version: generates Cargo.toml from Cargo.yml, replacing cargo-yaml.
    - Values get the type cargo expects at their key: `version: 0.8`, `edition: 2024` and `rust-version: 1.80`
      become strings, `opt-level: 3` stays an integer.
    - The layout of Cargo.toml follows Cargo.yml: inline tables for `{ … }`, sections for indented mappings.
    - Regenerates the workspace root, its members and path dependencies too.
    - Warns instead of overwriting a Cargo.toml that was edited by hand.
    - `cargo yml check [--staged]`, for CI and a pre-commit hook.
