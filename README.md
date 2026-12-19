# cargo-yml

> Write your Cargo manifest in YAML: shorter, with fewer quotes.

[![standard-readme compliant](https://img.shields.io/badge/readme%20style-standard-brightgreen.svg?style=flat-square)](https://github.com/RichardLitt/standard-readme)
[![Build Status](https://github.com/najamelan/cargo-yml/workflows/ci/badge.svg?branch=release)](https://github.com/najamelan/cargo-yml/actions)
[![Docs](https://docs.rs/cargo-yml/badge.svg)](https://docs.rs/cargo-yml)
[![crates.io](https://img.shields.io/crates/v/cargo-yml.svg)](https://crates.io/crates/cargo-yml)


`cargo yml` generates `Cargo.toml` from a `Cargo.yml` next to it. You write this:

```yaml
package:

  name         : my_crate
  version      : 0.1.0
  edition      : 2024
  rust-version : 1.85

dependencies:

  futures : { version: ^0.3, features: [ executor ], optional: true }
  serde   : ^1
```

and cargo reads this:

```toml
# Generated from Cargo.yml by the cargo-yml plugin. Do not edit by hand: change Cargo.yml instead.

[package]
name = "my_crate"
version = "0.1.0"
edition = "2024"
rust-version = "1.85"

[dependencies]
futures = { version = "^0.3", features = ["executor"], optional = true }
serde = "^1"
```

It replaces [cargo-yaml](https://crates.io/crates/cargo-yaml), which is unmaintained since 2016.


## Table of Contents

- [Install](#install)
- [Usage](#usage)
  - [Types](#types)
  - [Layout](#layout)
  - [Which manifests](#which-manifests)
  - [Run it before every cargo command](#run-it-before-every-cargo-command)
  - [Check before committing](#check-before-committing)
  - [Editing Cargo.toml by hand](#editing-cargotoml-by-hand)
  - [Coming from cargo-yaml](#coming-from-cargo-yaml)
- [Contributing](#contributing)
- [License](#license)


## Install

```bash
cargo install cargo-yml
```

The minimum supported Rust version is 1.85.


## Usage

```text
cargo yml [OPTIONS]                   Regenerate every Cargo.toml older than its Cargo.yml
cargo yml check [--staged] [OPTIONS]  Check that every Cargo.toml matches its Cargo.yml

Options:
        --staged                Check the files in the git index instead (for a pre-commit hook)
        --manifest-path <PATH>  The crate's Cargo.yml or Cargo.toml, instead of searching from here
    -q, --quiet                 Only print warnings and errors
```


### Types

YAML guesses the type of a value: `0.8` is a decimal number, `2024` an integer. Cargo needs most values to
be strings, but not all: `opt-level = "3"` is an error, it must be `3`.

cargo-yml knows what type cargo expects at each key of the manifest, and reads an unquoted value as that
type:

| Cargo.yml               | Cargo.toml                                         |
|-------------------------|----------------------------------------------------|
| `version: 0.8`          | `version = "0.8"`                                  |
| `rust-version: 1.80`    | `rust-version = "1.80"` (YAML would make it `1.8`) |
| `edition: 2024`         | `edition = "2024"`                                 |
| `rev: 0123456`          | `rev = "0123456"`                                  |
| `opt-level: 3`          | `opt-level = 3`                                    |
| `opt-level: s`          | `opt-level = "s"`                                  |
| `lto: off`              | `lto = "off"`                                      |
| `optional: true`        | `optional = true`                                  |

- A quoted value (`'3'`, `"3"`) is always a string.
- Under `package.metadata`, `workspace.metadata` and keys cargo-yml doesn't know, values are read the YAML
  1.2 way: `true` is a bool, `3001` an integer. A decimal number there gives a warning, as it's usually a
  version that should be quoted.
- Weak dependency features (`dep?/feature`) and `dep:name` need no quotes.
- cargo-yml doesn't check the manifest: cargo does. A wrong value ends up in Cargo.toml for cargo to report.

Some characters mean something in YAML and still need quotes, wherever they are: a value starting with `*`
(`version: '*'`), `&`, `!`, `%`, `@` or `` ` ``, and values containing `: ` or ` #`.

Anchors and aliases (`&name`, `*name`), tags (`!!str`) and several documents in one file are not supported.


### Layout

Cargo.toml follows the layout of Cargo.yml, so it looks like what a person would write:

- a mapping on one line, `{ … }`, becomes an inline table: `serde = { version = "^1", features = ["derive"] }`;
- an indented mapping becomes a `[section]`. One that only holds sections gets no header of its own:
  `package: metadata: docs: rs:` gives `[package.metadata.docs.rs]`;
- a list on one line, `[ … ]`, stays on one line; a list with `- item` lines gets an item per line;
- a list of indented mappings (`bin:`, `example:`, …) becomes `[[bin]]` sections.

The keys keep the order of Cargo.yml. Comments in Cargo.yml are not copied.


### Which manifests

Cargo reads more than the manifest of the crate it builds. `cargo yml` handles every manifest it reads:

- the crate's own, found like cargo finds it: in the current directory or the closest one above it, or the
  one given with `--manifest-path`;
- the workspace root above it, and the members of a workspace;
- every `path` dependency, recursively, also outside the workspace. You may change `../other/Cargo.yml`
  and test it from the crate that depends on it, without ever running cargo in `other`.

A Cargo.toml is regenerated when its Cargo.yml is newer, or when it doesn't exist yet. Directories with only
a Cargo.toml are read to follow their dependencies, never written.


### Run it before every cargo command

Cargo has no hook to run something before it reads the manifest, and an alias can't replace a built-in
command. So put a small `cargo` wrapper earlier in your `PATH` than the real one, eg. in
`~/.local/bin/cargo`, where `/usr/bin/cargo` is rustup's `cargo`:

```bash
#!/bin/sh
if command -v cargo-yml > /dev/null; then cargo-yml || exit $?; fi
exec /usr/bin/cargo "$@"
```

It prints a line for each Cargo.toml it regenerates, and nothing when they are all up to date. It stops
when cargo-yml fails, instead of letting cargo carry on with an outdated Cargo.toml. Without
cargo-yml installed it just runs cargo, so `cargo install cargo-yml` still works on a new machine.

Tools that read Cargo.toml themselves before calling cargo, like `wasm-pack`, need the same first line in
a wrapper of their own.


### Check before committing

Both files are committed. `cargo yml check --staged` checks that the Cargo.toml in the git index matches what
the Cargo.yml in the index generates, for every directory where one of them is staged. Set it up once as a
pre-commit hook for all your repositories (this needs hooks in git config, see `git help hook`: git 2.56 has them; it runs next to each repository's own
hooks, unlike `core.hooksPath`):

```bash
git config set --global hook.cargo-yml.command "cargo-yml check --staged"
git config set --global --append hook.cargo-yml.event pre-commit
```

In a repository without Cargo.yml it does nothing. When they don't match, the commit is refused: run
`cargo yml` and `git add Cargo.toml`. It doesn't regenerate and stage Cargo.toml itself: with a Cargo.yml
that is only partly staged, that would commit what is in the working tree.

As every commit then holds a matching pair, it doesn't matter which of the two files looks newer after a
fresh clone.


### Editing Cargo.toml by hand

`cargo add`, `cargo remove`, `cargo upgrade` (cargo-edit), dependabot and your editor change Cargo.toml.
When a Cargo.toml is newer than its Cargo.yml and doesn't hold the same data as what Cargo.yml generates,
`cargo yml` leaves it alone and warns, with the difference: carry the change over to Cargo.yml.

It can't tell when Cargo.yml is changed again after that: then Cargo.yml is newer, and the edit in Cargo.toml
is overwritten.

`cargo update` only writes Cargo.lock, so it's fine.


### Coming from cargo-yaml

- cargo-yaml used an old YAML parser that let some things through that YAML 1.2 doesn't allow. One is a
  flow list or mapping indented no deeper than its key:

  ```yaml
  features :
  [         # error: `[` must be indented more than `features`
    one ,
  ]
  ```
- Cargo.toml comes out with another layout. As long as it holds the same data, it isn't rewritten: the
  new layout comes with the next change to Cargo.yml.
- cargo-yaml also read `Cargo.yaml`. cargo-yml only reads `Cargo.yml`.


## Contributing

Please check out the [contribution guidelines](https://github.com/najamelan/cargo-yml/blob/release/CONTRIBUTING.md).


### Testing

`cargo test`. To convert a directory full of crates and compare with their Cargo.toml:

```bash
CARGO_YML_CORPUS=/path/to/crates cargo test --test corpus -- --nocapture
```


### Code of conduct

Any of the behaviors described in [point 4 "Unacceptable Behavior" of the Citizens Code of Conduct](https://github.com/stumpsyn/policies/blob/master/citizen_code_of_conduct.md#4-unacceptable-behavior) are not welcome here and might get you banned. If anyone, including maintainers and moderators of the project, fail to respect these/your limits, you are entitled to call them out.


## License

[Unlicence](https://unlicense.org/)
