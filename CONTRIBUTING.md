# Contributing to Build Order Studio

Thanks for your interest in improving Build Order Studio. Bug reports, problem replays, translations and code
are all welcome. Issues and pull requests can be written in English or Spanish.

## Reporting a problem

Open an [issue](https://github.com/cketiel/buildorderstudio/issues/new/choose). If a replay is read
incorrectly, attach it: a real file is worth more than any description.

## Development setup

The requirements and the recommended tools are in the README, under
[Building from source](README.md#building-from-source) and [Development tools](README.md#development-tools).
In short: Windows 10/11, Rust 1.88+ through `rustup`, and the Visual Studio Build Tools with the C++
workload.

[docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) explains how the code is organised, and
[docs/RUST-GUIDE.md](docs/RUST-GUIDE.md) the rules it is written by; reading both first will save time.

## Workflow

1. Fork the repository and create a branch from `main` (`fix/supply-estimate`, `feat/korean`…).
2. Make one logical change per commit.
3. Run the checks before pushing:

   ```powershell
   cargo fmt --check
   cargo clippy --workspace --all-targets -- -D warnings
   cargo test --workspace
   ```

4. Open a pull request and fill in its checklist.

### Commit messages

Commits follow [gitmoji](https://gitmoji.dev): an emoji for the kind of change, an optional type, and a
short description in English, in the imperative mood.

```
✨ feat: add the Korean interface
🐛 fix: keep cancelled orders when filtering by player
📝 docs: describe the timeline layout
```

## Coding conventions

The full rules are in [docs/RUST-GUIDE.md](docs/RUST-GUIDE.md). In short:

- **Language**: identifiers, comments and documentation in English.
- **Comments**: every module and public item has a `//!` or `///` comment explaining what it is and,
  where it is not obvious, why it is done that way.
- **Formatting**: `rustfmt` with the repository's `rustfmt.toml` (140 columns).
- **No panics on input**: the reader returns a typed `Error` for any file, however damaged.
- **Dependencies**: StarCraft-specific logic is written in this repository. Discuss any new dependency in
  an issue first.
- **Performance**: keep work out of the per-frame path. `scripts\bench-render.ps1` and
  `scripts\measure.ps1` measure the effect of a change; the current figures are in
  [docs/METRICS.md](docs/METRICS.md).
- **Text**: the interface never contains literal text. Every message goes into the catalogs (see below).

## Adding a language

The interface text lives in `app/src/i18n/`, one file per language. English (`en.rs`) is the reference.

1. Copy `app/src/i18n/en.rs` to `app/src/i18n/<code>.rs`, using the
   [ISO 639-1](https://en.wikipedia.org/wiki/List_of_ISO_639-1_codes) code (`ko` for Korean).
2. Translate every field. Keep the placeholders (`{0}`, `{1}`…): you may move them within the sentence,
   but not drop or rename them.
3. In `app/src/i18n.rs`, add the module, a variant to `Lang`, and its arms in `code`, `locale` (`ko-kr`),
   `catalog` and `from_primary_langid` (the Windows primary language ID, for example `0x12` for Korean).
4. Run `cargo test -p buildorderstudio`: it fails if a message is empty or its placeholders differ from
   English.
5. Try it with `buildorderstudio.exe --lang <code>` and check that no text is cut off.

### Translating the README

The README exists in several languages, all in the repository root:

| File | Language |
| --- | --- |
| `README.md` | English (reference) |
| `README.es.md` | Spanish |

To add one, copy `README.md` to `README.<code>.md`, translate it keeping the same sections, links and
commands, and add the language to the switcher line at the top of **every** README.

## Keeping the documentation current

The README describes what the application can do today, so it changes with it. A pull request that adds
or changes a feature, a shortcut, a command-line option or a build step must update `README.md` and
every translation of it in the same change. If you cannot translate a section, write it in English and
say so in the pull request; someone else can finish it.

Notable changes also get a line in [CHANGELOG.md](CHANGELOG.md), under "Unreleased".

## License

By contributing, you agree that your contributions are licensed under the [MIT License](LICENSE).
