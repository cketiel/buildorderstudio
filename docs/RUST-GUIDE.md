# Rust guide: architecture and naming

The rules every crate of this repository follows. [ARCHITECTURE.md](ARCHITECTURE.md) describes what each crate
does; this guide describes how the code is written.

Each rule says where it comes from:

- **[Official]**: the Rust project's own documentation.
- **[Projects]**: practice shared by large, well-kept Rust repositories.
- **[Ours]**: there are several valid options and we chose one.

## Ten rules

1. One workspace with every crate side by side in `crates/` (the application in `app/`).
2. Each crate has one responsibility, and dependencies point one way.
3. The core touches no disk, network or window: it takes bytes and returns values.
4. Modules in `foo.rs` and `foo/`, never `foo/mod.rs`.
5. Types in `UpperCamelCase`, everything else in `snake_case`, constants in `SCREAMING_SNAKE_CASE`.
6. No `get_` on getters; conversions with `as_`, `to_`, `into_` and `from_`.
7. A type of its own for every unit and identifier: no bare `u16`s, no unnamed tuples.
8. Errors are an `enum` of their own that implements `std::error::Error`, never `Result<_, String>`.
9. Private by default; `pub` only for what another crate needs, and always documented.
10. `rustfmt` and `clippy` decide the style, with the rules written in the root `Cargo.toml`.

## Projects studied

| Project | What we took |
| --- | --- |
| [rust-analyzer](https://github.com/rust-lang/rust-analyzer) | Flat crates, an `ARCHITECTURE` with invariants, a style guide |
| [ripgrep](https://github.com/BurntSushi/ripgrep) | A small program split into reusable libraries |
| [ruff](https://github.com/astral-sh/ruff) | Lints set once for the workspace, types of their own for positions |
| [bevy](https://github.com/bevyengine/bevy) | An engine in small crates, documentation and `SAFETY` comments required by lints |
| [tokio](https://github.com/tokio-rs/tokio), [serde](https://github.com/serde-rs/serde) | A stable public API, families of crates with a prefix |
| [cargo](https://github.com/rust-lang/cargo), [vello](https://github.com/linebender/vello) | A contrast to the practices above |

There is no single "correct" layout: good projects differ from each other and each is consistent with itself.
We copy that consistency, not a whole repository.

## 1. Architecture

### 1.1 Workspace

```
project/
├── Cargo.toml        Virtual manifest: workspace, dependencies, lints and profiles
├── Cargo.lock        Committed
├── rustfmt.toml
├── README.md  CHANGELOG.md  CONTRIBUTING.md  LICENSE
├── crates/           Every crate, side by side
│   └── name/
│       ├── Cargo.toml
│       ├── src/lib.rs
│       ├── tests/    Integration tests: public API only
│       ├── examples/
│       └── benches/
└── docs/ARCHITECTURE.md
```

- The root has no `src/`, only `[workspace]`. **[Projects]**
- A crate's folder has the crate's name. **[Projects]**
- Version, edition, license, common dependencies and lints are declared in the workspace, and each crate
  inherits them with `workspace = true`. **[Official]**
- `src/`, `tests/`, `examples/` and `benches/` are the names Cargo knows. **[Official]**

### 1.2 When to make a crate

Make one when one of these holds:

- it has a responsibility that fits in one sentence without "and";
- another project could use it as it is;
- a dependency must be **prevented** (the compiler enforces it; a comment does not).

Otherwise, a module is enough. No `utils`, `common` or `helpers` crates without a subject. **[Projects]**

### 1.3 Layers

```
application   window, menus, network, disk
    ↓
analysis      answers for the user
    ↓
domain        the game's rules, build orders
    ↓
formats       bytes → types
```

- Arrows only point down, with no cycles. **[Projects]**
- **A core without I/O:** formats take `&[u8]`; files are opened by the layer above. Everything is then tested
  without a disk or a game installation. **[Projects]**
- Only the application depends on `windows`. **[Ours]**
- Important prohibitions are written in `ARCHITECTURE.md` as **invariants** ("`replay` knows nothing about
  `.bo` files"). They are what is hardest to work out by reading code. **[Projects]**

### 1.4 Modules

- `foo.rs` plus `foo/bar.rs`, not `foo/mod.rs`. The Rust book calls it the most idiomatic path and warns that
  mixing both styles confuses. **[Official]**
- One module per concept: `path.rs`, `terrain.rs`. Not per kind of thing (`structs.rs`, `traits.rs`), nor in
  numbered parts (`orders1.rs`, `orders2.rs`). **[Projects]**
- `lib.rs` is the cover: documentation, `mod` declarations and the API's `pub use`. No logic.
- No fixed line limit. Past about 500 lines, ask whether there are two concepts inside. **[Ours]**
- In each file, what matters first: public before private, types before functions, helpers at the end.
  **[Projects]**

### 1.5 Visibility

- Private by default, `pub(crate)` when another module uses it, `pub` when another crate does. The
  `unreachable_pub` lint watches this.
- A public field when any value is valid. When there is a condition to keep: a private field, a constructor that
  checks it and a getter. No setters. **[Projects]**
- No `use module::*`, except `use super::*` in tests.

## 2. Naming

### 2.1 Case

**[Official]**, C-CASE:

| Item | Form | Example |
| --- | --- | --- |
| Crates | Lower case with hyphens | `sc-data` |
| Modules and files | `snake_case` | `short_path.rs` |
| Types, traits, variants | `UpperCamelCase` | `RegionId` |
| Functions, methods, variables | `snake_case` | `find_path` |
| Constants and statics | `SCREAMING_SNAKE_CASE` | `TILE_SIZE` |
| Type parameters | One capital letter | `T` |
| Lifetimes | Short lower case | `'a`, `'src` |

- Acronyms count as one word: `ChkReader`, `MpqArchive`, `Uuid`. Never `CHKReader`.
- The official guidelines leave hyphen or underscore open for crate names. We chose the **hyphen**, as
  rust-analyzer does. **[Ours]**
- Crate names carry no `-rs` or `-rust`. **[Official]**

### 2.2 Functions and methods

| Case | Name | Source |
| --- | --- | --- |
| Reading a field | `width()`, not `get_width()` | C-GETTER |
| Access that can fail by index or key | `get(id) -> Option<&T>` | C-GETTER |
| A free view | `as_bytes()` | C-CONV |
| A conversion with a cost | `to_tiles()` | C-CONV |
| A conversion that consumes | `into_inner()` | C-CONV |
| Main constructor | `new()`, or `Default` when it takes no data | C-CASE |
| Constructor from something else | `from_bytes()`, or the `From` trait | C-CASE |
| Iterators | `iter()`, `iter_mut()`, `into_iter()` | C-ITER |
| A yes-or-no question | `is_walkable()`, `has_creep()`, `can_reach()` | Standard library |
| An action | A verb: `find_path`, `parse` | Standard library |

### 2.3 Types, variables and constants

- Name things by what they **are**: `PathFinder`, `Terrain`. Avoid `Manager`, `Helper`, `Data`, `Info`,
  `Processor`.
- Do not repeat the module: `path::Error`, not `path::PathError`.
- Variables in whole words. Settled abbreviations (`ctx`, `acc`, `idx`) and `x`, `y`, `i` are fine.
- Error types put the verb first: `ParseMapError`. **[Official]**, C-WORD-ORDER
- The unit goes in the type; when there is no type, in the name: `speed_px_per_frame`.
- No magic numbers: `const TILE_SIZE: u32 = 32;`, with its source in the comment.
- Code and comments in English. StarCraft's vocabulary is not translated: `creep`, `natural`, `larva`.
- Boolean parameters that choose a behaviour become two functions or an `enum`: `f(a, true, false)` says
  nothing at the call.

## 3. Types

```rust
/// Pixels per side of a map tile.
const TILE_SIZE: u16 = 32;

/// A position on the map, in pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Position {
    pub x: u16,
    pub y: u16,
}

/// A position on the map, in tiles.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TilePosition {
    pub x: u16,
    pub y: u16,
}

/// Identifies a walkable region of a [`Terrain`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct RegionId(u16);

impl From<Position> for TilePosition {
    fn from(position: Position) -> Self {
        Self { x: position.x / TILE_SIZE, y: position.y / TILE_SIZE }
    }
}
```

- Tiles and pixels are different types: mixing them does not compile. **[Projects]**
- An id is a `struct` of its own, not `type UnitId = usize`: an alias protects from nothing.
- Impossible states, impossible to write: an `enum` instead of several `bool`s.
- Borrowed parameters: `&str`, `&[T]`, `&Path`; never `&String` or `&Vec<T>`. **[Projects]**
- More than two values returned: a `struct` with names, not a tuple.
- Public types derive `Debug`, and `Clone`, `PartialEq` and `Default` when they make sense. **[Official]**
- Lossless numeric conversions with `From`; possibly lossy ones with `try_from`. `as` is kept for the cases where
  truncation is meant, and explained.

## 4. Errors and panics

```rust
/// Why a map could not be read.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum ParseMapError {
    /// A required section is missing.
    MissingSection([u8; 4]),
    /// The map size is zero or larger than 256 tiles.
    InvalidSize { width: u16, height: u16 },
}

impl std::fmt::Display for ParseMapError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::MissingSection(name) => write!(f, "missing section {}", name.escape_ascii()),
            Self::InvalidSize { width, height } => write!(f, "invalid map size {width}x{height}"),
        }
    }
}

impl std::error::Error for ParseMapError {}
```

- Data from outside always gives a `Result`: a damaged file never causes a panic.
- `panic!` and `assert!` only for our own mistakes. `expect("reason")` rather than `unwrap()`.
- `?` with `From` to propagate.
- Messages in lower case, without a final full stop. **[Official]**, C-GOOD-ERR
- The application turns an error into text for the user; libraries know no languages. **[Ours]**

## 5. Documentation and tests

- `//!` in every module and `///` on every public item. First line: one sentence that says what it is.
- Standard sections when they apply: `# Errors`, `# Panics`, `# Safety`, `# Examples`. **[Official]**
- A comment explains **why**; the code says what. For the game's rules, the requirement's identifier from
  [docs/engine](engine/README.md).
- Unit tests in the same file, in `mod tests`; when they grow, in `foo/tests.rs`. Tests that only use the public
  API go in `tests/`. **[Official]**
- A test's name says the behaviour: `rejects_a_map_without_tiles`.
- Every bug fixed leaves a test behind.
- Every `unsafe` block has a `// SAFETY:` comment above it. Only the application uses `unsafe`; the other crates
  forbid it.

## 6. Tools

- `rustfmt` settles formatting. This repository uses 140 columns (`rustfmt.toml`). **[Ours]**
- No bare `#[allow]`: `#[expect(lint, reason = "…")]`, which warns when it is no longer needed.
- An exception that holds for a whole crate goes once, at its root, with its reason (for example, the casts to
  `f32` of a crate that draws).
- `unwrap()` and `expect()` are allowed in tests.
- CI runs `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, the tests and the
  minimum supported Rust version.
- New dependencies: few, and justified in an issue first.

The lints are set in the root `Cargo.toml` (`[workspace.lints]`) and each crate adds `[lints] workspace = true`.
Clippy's `pedantic` group is on, apart from a few lints that only add noise, listed there with their reason.

## Sources

- Official: [Rust API Guidelines](https://rust-lang.github.io/api-guidelines/) ·
  [Rust Style Guide](https://doc.rust-lang.org/style-guide/) ·
  [Cargo package layout](https://doc.rust-lang.org/cargo/guide/project-layout.html) ·
  [Workspaces](https://doc.rust-lang.org/cargo/reference/workspaces.html) ·
  [Separating modules into files](https://doc.rust-lang.org/book/ch07-05-separating-modules-into-different-files.html)
- matklad, rust-analyzer's original author: [Large Rust Workspaces](https://matklad.github.io/2021/08/22/large-rust-workspaces.html) ·
  [ARCHITECTURE.md](https://matklad.github.io/2021/02/06/ARCHITECTURE.md.html)
- [rust-analyzer's style guide](https://github.com/rust-lang/rust-analyzer/blob/master/docs/book/src/contributing/style.md)
- [Microsoft's Pragmatic Rust Guidelines](https://microsoft.github.io/rust-guidelines/)
