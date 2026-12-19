# cargo-yml: design notes

Replacement for `cargo-yaml` 3.0.0 (2016, unmaintained). Generates `Cargo.toml` from `Cargo.yml`.

## 1. What is actually wrong with cargo-yaml

Read from its source (`src/main.rs`, ~250 lines):

- Uses `yaml-rust 0.3.3`. That old parser is why `"dep?/feat"` has to be quoted inside a flow list.
  `yaml-rust 0.4.5` and `yaml-rust2` already parse `[ a, async_executors?/tracing, dep:serde ]`
  correctly (tested).
- Converts the YAML tree to TOML blindly: `Yaml::Real` becomes `f64`, `Yaml::Integer` becomes `i64`.
  So `version: 0.8` → `0.8` (float), `edition: 2024` → `2024` (int), `rust-version: 1.80` → `1.8`.
- `Yaml::Null` becomes an empty table (so `dev-dependencies:` with nothing gives `[dev-dependencies]`).
- Aliases are `unimplemented!()`; a bad value `panic!()`s. Every error is a panic.
- Output goes through `toml 0.2`'s `BTreeMap`, so tables come out sorted (`[dependencies]` before `[package]`).
- Always rewrites `Cargo.toml`, even when nothing changed.
- The wrapper in `/usr/local/bin/cargo` doesn't check the exit status, so a failure goes unnoticed.

## 2. "Everything in Cargo.toml is a string" — not quite

Checked against cargo (`cargo metadata` on a test manifest):

- `opt-level = "3"` is **rejected**: "must be `0`, `1`, `2`, `3`, `s` or `z`, but found the string: "3"".
  `opt-level = 3` and `opt-level = "s"` work. So opt-level is int *or* string depending on the value.
- `rust-version = 1.80` is rejected ("floating point `1.8`"), `"1.80"` works.

And the generated `Cargo.toml` files in `/data/doc/code/*/` today contain these non-string values,
which have to stay non-strings: `optional`, `default-features`, `harness`, `autoexamples`, `lto`,
`debug`, `debug-assertions`, `incremental`, `rpath`, `overflow-checks` (bool); `codegen-units`,
`opt-level`, `lints.*.*.priority` (int); and free-form `package.metadata.*` values
(`docs.rs.all-features: true`, `leptos.reload-port: 3001`, …).

So the type of a value depends on **where** it is in the manifest, and sometimes on **the value**.

## 3. Cargo.toml fields and their types

Source: `cargo-util-schemas 0.15.0` (`src/manifest/mod.rs`, the types cargo deserializes into).
`S` = string, `B` = bool, `I` = integer, `[S]` = list of strings, `T` = table, `*` = any name,
`any` = free-form (cargo doesn't look inside). Every `package.*` field marked (W) also accepts
`{ workspace = true }`.

### Top level

| key                                            | type                           |
|------------------------------------------------|--------------------------------|
| `cargo-features`                               | `[S]`                          |
| `package` (alias `project`)                    | T, see below                   |
| `badges.*.*`                                   | S                              |
| `features.*`                                   | `[S]` (or table `{ enables, doc }`, unstable) |
| `lib`                                          | T, target                      |
| `bin`, `example`, `test`, `bench`              | list of T, target              |
| `dependencies.*`, `dev-dependencies.*`, `build-dependencies.*` | S (version) or T, dependency |
| `target.*.{dependencies, dev-dependencies, build-dependencies}.*` | as above     |
| `lints`                                        | T, lints, or `{ workspace = true }` |
| `hints.mostly-unused`                          | any                            |
| `workspace`                                    | T, see below                   |
| `profile.*`                                    | T, profile                     |
| `patch.*.*`                                    | S or T, dependency             |
| `replace.*`                                    | S or T, dependency             |

### `[package]`

| key | type | | key | type |
|---|---|---|---|---|
| `name` | S | | `edition` | S (W) |
| `version` | S, semver (W) | | `rust-version` | S (W) |
| `authors` | `[S]` (W) | | `description` | S (W) |
| `homepage` | S (W) | | `documentation` | S (W) |
| `readme` | S or B (W) | | `keywords` | `[S]` (W) |
| `categories` | `[S]` (W) | | `license` | S (W) |
| `license-file` | S (W) | | `repository` | S (W) |
| `exclude`, `include` | `[S]` (W) | | `publish` | B or `[S]` (W) |
| `build` | B, S or `[S]` | | `links` | S |
| `workspace` | S (path) | | `default-run` | S |
| `autolib`, `autobins`, `autoexamples`, `autotests`, `autobenches` | B | | `resolver` | S |
| `metabuild` | S or `[S]` | | `default-target`, `forced-target` | S |
| `im-a-teapot` | B | | `metadata` | any |

### Dependency (detailed form)

| key | type |
|---|---|
| `version`, `registry`, `registry-index`, `path`, `base`, `git`, `branch`, `tag`, `rev`, `package`, `target` | S |
| `features` | `[S]` |
| `optional`, `default-features` (alias `default_features`), `public`, `lib`, `workspace` | B |
| `artifact` | S or `[S]` |

### Target (`lib`, `bin`, `example`, `test`, `bench`)

| key | type |
|---|---|
| `name`, `path`, `filename`, `edition` | S |
| `crate-type` (alias `crate_type`), `required-features` | `[S]` |
| `test`, `doctest`, `bench`, `doc`, `doc-scrape-examples`, `proc-macro` (alias `proc_macro`), `harness` | B |

### Profile (`profile.*`, `profile.*.package.*`, `profile.*.build-override`)

| key | type |
|---|---|
| `opt-level` | I (0–3) or S (`s`, `z`) |
| `debug` | B, I (0–2) or S (`none`, `limited`, `full`, `line-tables-only`, `line-directives-only`) |
| `lto`, `strip` | B or S |
| `codegen-units` | I |
| `debug-assertions`, `rpath`, `overflow-checks`, `incremental`, `hint-mostly-unused` | B |
| `codegen-backend`, `split-debuginfo`, `panic`, `dir-name`, `inherits` | S |
| `rustflags` | `[S]` |
| `trim-paths` | B, S or `[S]` |
| `package.*`, `build-override` | T, profile (recursive) |

### `[workspace]`

| key | type |
|---|---|
| `members`, `exclude`, `default-members` | `[S]` |
| `resolver` | S |
| `package` | T, the inheritable `package` fields above (plain values, no `workspace = true`) |
| `dependencies.*` | S or T, dependency |
| `lints` | T, lints |
| `metadata` | any |

### Lints (`lints.<tool>.<lint>`, `workspace.lints.<tool>.<lint>`)

S (`forbid`, `deny`, `warn`, `allow`) or T `{ level = S, priority = I, …any }`.

Note: cargo's own `manifest.schema.json` (shipped in cargo-util-schemas) gives `TomlOptLevel` as
`"type": "string"`, which cargo then rejects for `"3"`. So we can't generate the table from that file
blindly; it's still useful in a test to notice when cargo adds keys we don't know yet.

## 4. Where YAML goes wrong for Cargo

With a YAML 1.2 core schema (yaml-rust, yaml-rust2, saphyr), plain scalars:

| written in Cargo.yml   | YAML reads           | Cargo needs     |
|------------------------|----------------------|-----------------|
| `version: 0.8`         | float 0.8            | `"0.8"`         |
| `version: 1.10`        | float 1.1 (lossy!)   | `"1.10"`        |
| `version: 1`           | int                  | `"1"`           |
| `version: *`           | alias → parse error  | `"*"`           |
| `edition: 2024`        | int                  | `"2024"`        |
| `rust-version: 1.80`   | float 1.8 (lossy!)   | `"1.80"`        |
| `rev: 0123456`         | int 123456 (lossy!)  | `"0123456"`     |
| `rev: 5e10`            | float                | `"5e10"`        |
| `tag: 1.0`             | float                | `"1.0"`         |
| `opt-level: 3`         | int                  | `3` ✓           |
| `lto: off`             | string ✓ (1.2)       | `"off"`         |
| `lto: off` (YAML 1.1 parser) | bool false — a different setting! | `"off"` |

`*`, `&`, `!`, `%`, `@`, `` ` `` at the start of a scalar, and `: ` / ` #` inside one, are YAML
syntax: these stay the user's job to quote. No design fixes `version: *`.

## 5. Options

### A. Preprocess the text (quote values before parsing)

Regex/line-based rewriting of `key: value` lines. Breaks on flow lists, multi-line scalars, comments,
keys with colons (`'cfg(target_arch = "wasm32")'`), anchors. It's half a YAML parser. **Rejected.**

### B. Post-process the parsed value (serde-value / serde_json → fix types → TOML)

Simple, but the information is already gone: `1.10` → `1.1`, `0123456` → `123456`, `1.0` vs `1`.
You can't turn the float back into the string the user wrote. (yaml-rust's `Yaml::Real` happens to
keep the raw text, but `Yaml::Integer` doesn't.) **Rejected.**

### C. Deserialize straight into cargo's own types (`cargo_util_schemas::TomlManifest`)

Write a serde `Deserializer` over the YAML where `deserialize_str` gets the raw text and
`deserialize_bool` / `deserialize_i64` parse it: cargo's types would do the typing for us. But many
cargo types are untagged enums (`TomlDependency`, `StringOrBool`, `TomlOptLevel`, `InheritableField`)
that call `deserialize_any`, so we're back to guessing. It also drops unknown keys, reorders
everything, and ties us to a crate that breaks semver with every cargo release. **Rejected**, but cargo
is a good test oracle (see below).

### D. Keep scalars untyped, type them by position (chosen)

Goal of the tool: brevity. Cargo.yml is the short, quote-free way to write a manifest. So no YAML
extras (anchors, aliases, merge keys, tags, multiple documents): they are an error.

#### Reading: a stream of events, typed as they come

`saphyr-parser` (0.4.1) is a pull parser: it hands out events one at a time — `MappingStart`,
`Scalar(text, style, …)`, `SequenceStart`, `…End` — each with a span (line, column, byte offset).

Everything needed to type a scalar is known when its event arrives:

- the path of keys above it, kept on a stack (`dependencies` → `tokio` → `optional`);
- whether it is a key or a value (alternates inside a mapping);
- its text exactly as written, and whether it was quoted.

So there is no intermediate YAML tree: each scalar is typed on the spot and put straight into the
output document.

How a scalar is typed:

- Quoted (`'…'`, `"…"`) or block (`|`, `>`) → always a string. Quotes are the only escape hatch.
- Plain scalar, known key → the type that key expects:
  - S → the raw text, as written (`0.8`, `2024`, `1.10`, `0123456`, `true`).
  - B → `true` / `false`.
  - I → an integer.
  - B or S (`lto`, `strip`, `readme`, `publish`, `build`) → `true` / `false` become bool, the rest string.
  - I or S (`opt-level`, `debug`) → digits become an int, the rest string (bool first for `debug`).
  - `[S]` → every item as raw text.
  - dependency → a plain scalar is the version string.
- Plain scalar, free-form or unknown key (`package.metadata.*`, `workspace.metadata`, lint config,
  `hints`, keys cargo adds later) → YAML 1.2 core schema (so `all-features: true`, `reload-port: 3001`
  still work).
- If a plain scalar doesn't fit what the key expects (`optional: yes`), pass it on as a string.

Validation is cargo's job, not ours: the schema only decides how to read *plain* scalars. A wrong value
ends up in Cargo.toml and cargo reports it. A key we don't know yet gets today's behaviour.

Other rules:

- Keys: always the raw text. A YAML key with a dot (`docs.rs:`) is one key, `"docs.rs"`, not nested
  tables (docs.rs reads nested `package.metadata.docs.rs`).
- Null (`dev-dependencies:` with nothing): empty table / empty list where the schema expects one,
  otherwise an error. TOML has no null.

#### Writing: Cargo.toml as a person would write it

Build a `toml_edit::DocumentMut` and print it.

- Order: the order of `Cargo.yml`.
- Layout follows the layout of `Cargo.yml`:
  - flow mapping `{ … }` → inline table: `futures-util = { version = "^0.3", features = ["channel"] }`
  - block mapping → a `[section]` (dotted header when it has only sub-tables:
    `[package.metadata.docs.rs]`, not three headers)
  - flow list `[ … ]` → array on one line, block list (`- …`) → array, one item per line
  - a block list of block mappings (`example:`, `bin:`) → `[[example]]`

  The events don't say flow or block, but the span does: a flow collection starts at `{` or `[`
  (tested with saphyr-parser 0.4.1). cargo-yaml today writes `[dependencies.tokio]` sections for every
  dependency that isn't a bare version.
- TOML requires a table's own keys before its sub-tables. toml_edit takes care of it (tested:
  `metadata` before `version` in `[package]` still prints `version` under `[package]` and
  `[package.metadata.docs.rs]` after it).
- Header, first line:
  `# Generated from Cargo.yml by the cargo-yml plugin. Do not edit by hand: change Cargo.yml instead.`

## 6. The tool around it

- Binary `cargo-yml`, so `cargo yml`. (`cargo-yml` is free on crates.io: checked 2026-12-19.)
- Errors are messages with file:line:column and a non-zero exit, never panics.
- The generator is a pure function: Cargo.yml text in, Cargo.toml text out. Both modes below use it.

### `cargo yml` (sync): regenerate what cargo is about to read

Regenerate a `Cargo.toml` when its `Cargo.yml` is newer (or `Cargo.toml` is missing). No hash.
Which manifests:

- the one cargo would use: found the way cargo finds it (walk up from the current directory, or
  `--manifest-path`), not only the current directory;
- the workspace root above it, if any, and in a workspace root every member
  (`workspace.members` / `exclude` globs);
- every `path` dependency, recursively, including ones outside the workspace (`path: ../pharos`), in
  `dependencies`, `dev-`, `build-`, `target.*.…`, `workspace.dependencies` and `patch`. Someone may edit
  `../pharos/Cargo.yml` and test straight from the dependent crate without ever running cargo in pharos.

Path deps are read from the freshly generated manifests, so the walk follows the current Cargo.yml.

### `cargo yml check`: is the committed pair consistent?

Compares content, not mtimes: generate from `Cargo.yml` and compare with `Cargo.toml`, exit 1 and name
the files that differ. `--staged` reads both from the git index (`git show :path`), so a partly staged
change is checked as it will be committed.

## 6b. Hooking it in

### Before cargo runs: the PATH wrapper stays

Cargo has no hook that runs before it reads the manifest (build.rs runs after), and an alias can't
replace a built-in command (tested: "user-defined alias `metadata` is ignored, because it is shadowed
by a built-in command"). So a wrapper earlier in `PATH` than rustup's `/usr/bin/cargo` is the only way
to catch every cargo command. Keep it, but move all logic into the binary:

```fish
#!/usr/bin/fish
/usr/bin/cargo yml --quiet; or exit $status
exec /usr/bin/cargo $argv
```

(Or a tiny `sh` script: starting fish for every cargo call, including rust-analyzer's, costs more.)

The current wrapper only looks at `./Cargo.yml`: it misses runs from a subdirectory, `--manifest-path`,
the workspace root, members and path deps, and it carries on when cargo-yaml fails. All of that moves
into `cargo yml`. The `Cargo.yaml` → `Cargo.yml` rename it does can go too, or into `cargo yml`.

Tools that read Cargo.toml themselves before calling cargo (wasm-pack, hence the `wasm-pack` function
in `~/.config/fish/config.fish`) still need their own wrapper; it becomes one line: `cargo yml --quiet`.

### Before committing: a user-level git hook

Git 2.56 (installed) has hooks defined in config (`git help hook`): set once in `~/.gitconfig`, they run
in every repository, *next to* each repository's own `.git/hooks`. `core.hooksPath` would replace those
instead.

```
git config set --global hook.cargo-yml.command "cargo-yml check --staged"
git config set --global --append hook.cargo-yml.event pre-commit
```

With nothing staged it exits 0 straight away, so repositories without Cargo.yml (third-party clones
in `RUST/`) aren't affected. When they don't match: refuse the commit and
say "run `cargo yml` and `git add Cargo.toml`". Not silently regenerating and `git add`ing: with a partly
staged Cargo.yml, that would commit what's in the working tree.

This also covers the fresh checkout: if every commit holds a matching pair, it doesn't matter which file
looks newer after a clone.

## 7. Testing

- Round trip every `/data/doc/code/*/Cargo.yml`: the new output must parse to the same TOML values as
  the current `Cargo.toml` (except where the old one was wrong).
- Feed the output to `cargo metadata` to check cargo accepts it.
- A table test for every row of §4.
- A test that lists the keys in cargo-util-schemas' `manifest.schema.json` that our schema doesn't
  know, so a new cargo field gets noticed when we bump the dev-dependency.

## 7b. Commands that edit Cargo.toml

`cargo update` only writes `Cargo.lock` (its help: "Update dependencies as recorded in the local lock
file"; `--dry-run`: "Don't actually write the lockfile"). The `--breaking` flag that would edit
Cargo.toml isn't in stable 1.x or nightly 1.102 here ("unexpected argument").

Installed commands that do write Cargo.toml: `add`, `remove` / `rm`, `new` / `init` (create one),
cargo-edit's `upgrade` and `set-version`. (`fix --edition` may touch the manifest: not checked.)

Detecting an edit, without a hash:

- Generic, in the wrapper: hash the manifests before running cargo, compare after. Any change was made
  by that cargo command, whatever its name or alias (`rm`, user aliases, plugins).
- Anywhere, in `cargo yml` sync: when `Cargo.toml` is newer than `Cargo.yml` but differs from what
  `Cargo.yml` generates, someone edited it (dependabot, an editor, cargo without the wrapper).
  Generating is cheap, so this costs little.
- Gap: if `Cargo.yml` was *also* changed after the edit, `Cargo.yml` is newer and it looks like a
  normal regeneration, so the edit is overwritten. Only the wrapper check (or a hash of the last
  output) catches that. Accepted for the first version.

What to do about it (decided for the first version): warn. Name the file, say it differs from what
Cargo.yml generates, show the difference, and say to carry the change over to Cargo.yml. Don't
overwrite that Cargo.toml.

Later, maybe: write changed values back into Cargo.yml in place (the parser gives every scalar's span),
for `upgrade` / `set-version`.

## 8. Found while implementing (v0.1.0)

- Corpus: of the 35 `/data/doc/code/*/Cargo.yml`, 34 give the same data as their current Cargo.toml.
  `tracing_prism/Cargo.yml` doesn't parse: a flow list on the line after its key, indented no deeper
  than the key (`features :` / `[` at the same column). yaml-rust 0.3 let it through, YAML 1.2 doesn't.
  (Its Cargo.toml is also stale: Cargo.yml has an uncommitted `keke_dom` dependency.)
- Hand edits are detected by comparing data (`toml::Table`), not text: a new layout of Cargo.toml (eg.
  the one cargo-yaml wrote) isn't taken for an edit. The new layout is written with the next change.
- Items of an array on several lines are indented with a tab (smart tabs).
- `check --staged` needs no `--hook` flag: with nothing staged it reports nothing.
- A config hook runs next to the repository's own: `git help hook`, "The default <hook-name> from the
  hookdir is run last".

## 9. Open questions

None at the moment.
