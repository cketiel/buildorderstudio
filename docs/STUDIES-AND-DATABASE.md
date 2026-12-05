# Studies and build order databases

> Status: implemented (steps 1–5 of the order of work below); unit counters and folder editing in the
> panel are still to come. It extends the `.bos` design in [FILE-FORMATS.md](FILE-FORMATS.md).

## Two collections, two purposes

Both a study and a database are sets of `.bo` files. What sets them apart is what they are for,
the way a ChessBase repertoire differs from a ChessBase game database:

| | Study (repertoire) | Database |
| --- | --- | --- |
| Question it answers | "What do **I** play?" | "What exists?" |
| Point of view | One race: a Protoss study has PvP, PvT and PvZ | Every race and matchup |
| Size | Tens of build orders | Hundreds |
| Organisation | A tree of folders (real folders on disk) the user arranges ("vs 9 pool", "Main line") | Flat, found by search and filters (race, matchup, type, tags, counters) |
| Content | The user's choices and notes | Build orders with names, aliases, sources and counter links |
| Who writes it | The user | The official one: the Build Order Studio maintainers, with community suggestions. Local ones: the user |
| File | `.bos` plus its folder | A database folder (below) |

They work together: the user browses a database, finds "2 Hatch Muta (vs. Terran)", and adds it to their
Zerg study. Adding it **copies** the `.bo` into the study, following the rule that a study keeps its build
orders next to it. The copy remembers where it came from (`from = buildorderbase:zvt-2-hatch-muta@2026.12.04`),
so the app can later say "the database has a newer version of this build order".

## A database is a folder

```text
Build Order Base/
├── database.txt          manifest
├── builds/
│   ├── protoss/pvz/forge-fe.bo
│   ├── zerg/zvt/2-hatch-muta.bo
│   └── …
├── counters.txt          build order counters (optional, also allowed inside each .bo)
└── LICENSE
```

`database.txt`:

```text
BuildOrderBase database 1
id = buildorderbase
title = Build Order Base
version = 2026.12.04
updated = 2026-12-04
build-orders = 168
license = CC-BY-4.0
homepage = https://github.com/cketiel/buildorderbase
```

A database `.bo` is a normal `.bo` with a few more header fields:

```text
id = zvt-2-hatch-muta            stable id, never reused; also the file name
alias = 투해처리 뮤탈               names in other languages or communities, any number
type = economic                  aggressive | economic | balanced | cheese | all-in
counters = tvz-1-rax-fe          builds this one beats (hard), any number
counters-soft = …
countered-by = tvz-bbs
source = BuildOrderBase                always Build Order Studio: every text is our own
```

Plain text again: one build order per file, so a GitHub pull request that adds or fixes one build order is
a small, readable diff. Counter links are written on one side only (`counters`), and the app works out
the reverse.

## Official and local, side by side

- **Official database**: read-only in the app. Updating it replaces its folder entirely, so nothing local
  is ever lost.
- **Local databases**: created by the user (**File → New database**), same format, fully editable. The
  first one is **My build orders**.
- **Adding to the official one** really means adding to a local database shown together with it: the
  database view merges both, and local entries carry a "not official" badge. A user who edits an official
  build order gets an edited copy in their local database (`origin = edited`, `from = …`), the same idea as
  the replay → edited `.bo` rule.

Anyone can publish a database the same way the official one is published, so community databases come
for free later (**Add database from GitHub…**, `owner/repo`).

## Distribution through GitHub

The official database lives in its own repository, `cketiel/buildorderbase`, separate from the app, so it
can be updated without a new app release.

1. A merge to `main` runs CI: it parses every `.bo`, checks it with the tech tree (`rep-core::tech`),
   checks that ids are unique and that every counter link points to an existing id, and counts the build
   orders.
2. A tag `v2026.12.04` builds the release asset `buildorderbase-2026.12.04.zip` with its `.sha256`.
3. The app asks `https://api.github.com/repos/cketiel/buildorderbase/releases/latest` (only when the user
   chooses **Database → Check for updates**, or at start if they turned that on: no other network
   traffic), shows the version, date and number of build orders, downloads the zip, checks the SHA-256 and
   unpacks it to `%APPDATA%\Build Order Studio\Databases\buildorderbase\`.
4. The database view shows "Official database 2026.12.04 · 168 build orders · updated 4 Dec 2026".

The app refuses a database whose first line has a newer major version than it understands and asks the
user to update the app.

Implementation note: HTTP through WinHTTP from the `windows` crate (a new feature, no new library), and
zip reading with our own code over `miniz_oxide`, which is already a dependency.

## Suggesting a build order for the official database

No accounts and no Build Order Studio server. From a build order in a local database, **Suggest for the official
database…**:

1. checks it first (tech tree, a name, a matchup, at least one `source` or a replay);
2. opens the browser on a new GitHub issue in `buildorderbase` with an issue form pre-filled through the URL
   (title, matchup, and the `.bo` text in a code block), using its form `suggest-build-order.yml`. The user reviews it and submits it with their
   own GitHub account;
3. if the text is too long for a URL, it copies the `.bo` to the clipboard and opens the empty form.

Maintainers turn accepted issues into pull requests (or contributors send pull requests directly), CI
validates them, and the next database release ships them. `CONTRIBUTING.md` in the database repo explains
the rules: one build order per file, a source for every build order, steps written in our own words.

## Content rules

- The database repository is [cketiel/buildorderbase](https://github.com/cketiel/buildorderbase); its
  format is in its `docs/FORMAT.md`, which is the reference over this page.
- Licence: **CC BY 4.0** for build orders, unit counters and help; MIT for its scripts.
- Every note and help text is written in our own words, and every build order says `source = BuildOrderBase`.
  Facts (steps, timings, what beats what) can be checked anywhere; no text is copied, not even translated.
- No Blizzard art in the database repository.
- The help (glossary, notation, unit counters, matchups, one page per build order) lives in the same
  repository, in English, Spanish and Korean.

## Unit counters

Unit counters are not build orders and do not belong in `.bo` files. They come in two layers:

1. **Computed** from game data that `rep-core` can hold: damage type (normal, explosive, concussive) ×
   unit size (small, medium, large), air/ground targeting, range and detection. This is exact and needs no
   licence.
2. **Curated** advice in the database, `units.txt`: `hydralisk > zealot`, with a short note and a source.

The help section shows both, and a build order step can show the counters of the unit it makes.

## Order of work

1. Studies: create, open, save, add build orders (copy), virtual folders, the Study panel (already planned).
2. Database folder format, a local database, the database view with search and filters.
3. Create the `buildorderbase` repository with the format, CI checks and the first build orders.
4. Download and update the official database from the app.
5. Suggest a build order (issue form).
6. Unit counters.
