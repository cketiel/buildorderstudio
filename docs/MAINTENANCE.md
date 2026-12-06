# Maintaining the official database

> Status: design. Stage 1 (format) is under way; the rest is to come. It builds on
> [FILE-FORMATS.md](FILE-FORMATS.md) and [STUDIES-AND-DATABASE.md](STUDIES-AND-DATABASE.md).

The official database ([buildorderbase](https://github.com/cketiel/buildorderbase)) is never finished:
the meta moves, replays show better timings, players find new answers. This document designs the tools
for that work, and the way people who are not programmers take part in it.

## Goals

1. **Edit everything** a build order holds, from Build Order Studio: every header key, the variation tree and the
   help, for the official database as well as for a user's own build orders and studies.
2. **Identify replays**: given replays, say which build order (and which variation) each player follows,
   with every close candidate when it is not clear, and filter by build order.
3. **Suggest corrections** from the replays that match a build order, as evidence a reviewer accepts or
   turns down, never applied alone.
4. **Contributors without GitHub knowledge** send corrections from Build Order Studio. The owner approves every
   change before it is published, and each contributor is credited on the build orders they improved.

## Stages

| Stage | What | Unblocks |
| --- | --- | --- |
| 1 | Format: `contributor` key, `[help <lang>]` sections | Credits and help in user files |
| 2 | Full editor: properties, help tab, variation tree, maintainer mode | Reviewing the 142 build orders |
| 3 | Replay identifier: `buildorderstudio --identify`, then a panel | Finding the replays of a build order |
| 4 | Correction suggestions | Evidence-based reviews |
| 5 | Proposals from Build Order Studio (GitHub sign-in, or a `.bop` file) | Contributors |
| 6 | Optional: collaborator keys through a small service | Contributors without a GitHub account |

## Stage 1: format

### `contributor`

A header key, one per line, on every build order someone improved:

```text
contributor = Flash | timings of variation 2 | 2026-12-05 | https://example.org/flash
```

Name (the one the contributor chose to be credited with), what they did, the date (`YYYY-MM-DD`) and an
optional link.
The original author is the first line. Build Order Studio adds the line itself when a proposal is accepted
(stage 5); the help page shows the names as "Reviewed by". In the database, `check.py` checks the shape.

### `[help <lang>]`

The help of a build order inside the `.bo`, in Markdown, one section per language:

```text
[help es]
## Misión

Dos Gateways y Zealots antes de que el muro se cierre.

[help en]
## Mission
…
```

- For a user's own build orders and studies: one file holds the build order and its explanation, and
  travels whole in a `.bosz`.
- **Not in the official database**, where the help stays in `help/<lang>/builds/<id>.md` so each
  language is translated on its own. `check.py` rejects `[help]` sections there; Build Order Studio reads the help
  from the folder for official build orders and from the section for the rest, and moves it between the
  two when a build order is proposed for the database.
- A help line that starts with `[` is written `\[` so it cannot be taken for a section head.

## Stage 2: the full editor

- **Properties panel**: every key of [the database format](https://github.com/cketiel/buildorderbase/blob/main/docs/FORMAT.md)
  (title, type, difficulty, era, creator, aliases, maps, counters, checkpoints, scouting, references,
  contributors). Counters are picked from a search of ids, not typed. Each field is checked as it is
  typed, with the rules of `check.py`.
- **Help tab**: Markdown per language, with a preview.
- **Variation tree**: add a variation or sub-variation from any step, rename it, edit its trigger and
  the opponent's steps, delete it (warning when it has children), move its branch point, and **promote**
  it to main line (swapping with the current one). Ids are renumbered and every reference follows.
- **Maintainer mode**, when the folder open is a clone of buildorderbase: change an id safely (renames the
  file and help pages and every `counters`, `counters-soft` and `parent` that names it), list missing
  help per language, run the full check.

Progress (2026-12-05): the logic under the editor is in place and tested. `variations.rs` adds, deletes,
moves and promotes variations, renumbering ids. `maintainer.rs` changes an id everywhere
(`buildorderstudio --rename-id <old> <new> --db <root>`) and lists missing help
(`--missing-help --db <root>`). The Edit menu already adds, moves, promotes and deletes variations; the editor panel edits the main database
keys and the Database menu exports and imports proposals. Weak vs is shown, worked out from the other
files, and Database → Edit help page opens the help in an external editor. Maps, checkpoints, scouting, games and credits are
edited in the panel too. Changing the id in the panel renames it everywhere after a confirmation. The Help tab of the panel previews the help. Stage 2 is complete. The steps of an
open variation are edited in its column.

## Stage 3: replay identifier

One Rust module on `rep-core`, used as `buildorderstudio --identify <folder> [--build <id>] [--min-score 0.7]`
and from a panel.

1. For each player of each replay: their orders of the first minutes (buildings, units, research), with
   frame and supply.
2. Each line of each build order of that matchup (main line, every variation and sub-variation) is
   aligned with them: an edit distance over the ordered items, with a cost for time differences and a
   higher cost for a missing key step (tech, expansions) than for a moved supply building.
3. The opponent's line in the replay is compared with each variation's `trigger` and opponent steps,
   which separates close variations.
4. Each line gets a score from 0 to 1. Every line within a margin of the best is reported: a replay
   that sits between `pvz-gateway-fe` and its variation 2 names both.
5. An index keyed by the replay's hash keeps the results, so a folder of thousands of replays is read
   once; changing a build order recomputes only that build order.

Output: a table (replay, player, build order, line, score), as text or CSV.

**Status:** the command line is done (`app/src/identify.rs`; the index is
`.buildorderstudio-identify.tsv` in the replay folder). Database → Identify replays… runs it from the app and saves `identify.csv`. Stage 3 is complete; a
results view inside the app can come with stage 4.

## Stage 4: correction suggestions

Over the replays that match a line:

- median time and supply of each step against the build order's;
- steps most replays have and the line lacks, and steps the line has that few replays do;
- frequent changes of order;
- groups of replays that leave the line the same way: candidates for a new variation.

Every suggestion shows its evidence ("14 of 20 replays", with each replay one click away). The reviewer
accepts or turns down each one and chooses where it goes: the main line, a variation, or a new one.

**Status:** the analysis is done (`app/src/corrections.rs`, `--suggest`). Database → Suggest corrections from
replays… reviews them one by one for the line being edited and applies the accepted ones (one undo
step). A suggested variation is made in one step, and Identify replays… opens its result as a study
(`identify.bos`) with each replay one click away. Stage 4 is complete.

## Stage 5: proposals from Build Order Studio

The full process (doors, organisation, Actions, supervision) is in
[CONTRIBUTION-PROCESS.md](CONTRIBUTION-PROCESS.md).

### Recommended: GitHub sign-in inside Build Order Studio

GitHub lets a desktop app sign a user in without a server (the *device flow*): Build Order Studio shows a short
code, the contributor opens github.com/login/device, types it and approves. Build Order Studio then works with
their account through GitHub's API:

1. **Propose to the official database** forks the repository for them (once), writes the changed files
   to a branch of the fork and opens a pull request with their comment. They never see git.
2. The owner reviews and merges it on GitHub (or from maintainer mode). Branch protection with the owner
   as code owner means nothing reaches `main` without that approval.
3. Build Order Studio shows each proposal's state: open, merged, or closed with the owner's comment.
4. The pull request's author is the contributor, so the credit is automatic: on merge the
   `contributor` line carries their chosen name.

What the contributor needs: a free GitHub account, created once in a browser. Nothing else.
What the project needs: an OAuth app registered under the owner's account, with the device flow enabled.
Its client id is public and goes in Build Order Studio; there is no secret to protect.

**Status:** the OAuth app *Build Order Studio* is registered under cketiel (client id
`Ov23liyygOvwYDj3YoDt`, device flow on, tokens that do not expire). Database → Propose to the official
database… does steps 1 and 4 (`app/src/github.rs`). Database → My proposals… does step 3.
Changes are put over a newer version with a three-way merge by lines (`app/src/merge.rs`), asking only
where both sides changed the same lines. Stage 5 is complete.

If the files changed since the contributor started (someone else's proposal was merged), Build Order Studio
finds out from the version they started from, opens the new version and re-applies their changes, asking
only when the same step was changed by both.

### Fallback: a proposal file

**Export proposal** writes a `.bop` file (the changed `.bo` files, the help, the base version and the
contributor's name and comment), to send by mail or Discord. Maintainer mode imports it and shows the
differences. It works from day one, with no account at all.

## Stage 6 (optional): keys without a GitHub account

For a contributor who will not create a GitHub account, a key given by the owner can stand in for it.
That needs something that holds a GitHub token, which the app cannot (anyone could take it out of the
executable). GitHub itself cannot receive an anonymous upload: Actions only start from an event that
already needs an account or a token. So it takes a small function on the internet:

| Option | Cost | Domain | Notes |
| --- | --- | --- | --- |
| Cloudflare Workers | Free up to 100 000 requests a day | Free `*.workers.dev` address | Keys in Workers KV; recommended |
| Deno Deploy | Free tier | Free `*.deno.dev` address | Same idea |
| Vercel or Netlify functions | Free tier | Free subdomain | Same idea |

The function checks the key, checks the files with the rules of `check.py`, and opens the pull request
with a bot account, naming the contributor. Keys live in its storage, with a small admin page to create,
suspend and revoke them. It is worth building only if stage 5 leaves someone out.

**Status:** built in [`worker/`](../worker/README.md) (Cloudflare Workers, keys in Workers KV, admin page
at `/admin`), with **Database → Propose with a key…** in the app. It is not deployed yet: that needs a
Cloudflare account and a bot account on GitHub (steps in the worker's README).

## Collaborators: who can do what

GitHub already keeps the register, with no tool of our own:

- **An organisation** (free) owns buildorderbase, with **teams**: `maintainers` (can merge), `reviewers`
  (can label and review, cannot merge) and `contributors` (credited, propose by pull request). Adding,
  moving or removing someone is a change on the team's page.
- **Branch protection** on `main`: pull requests only, one approval from a code owner, checks passing.
  The owner is the code owner of everything.
- **Anyone** may propose (that is how open projects work); only maintainers publish. A misbehaving
  account is blocked from the organisation.
- **`CONTRIBUTORS.txt`** in the repository maps each GitHub login to the name to credit and the role
  (`login | name | role | since`). Build Order Studio reads it to show names and to enable reviewer features.
  `scripts/stats.py` builds the credits page from it and from the `contributor` lines.

Only stage 6 would need a register of its own (the keys), kept in the function's storage.

## Contributors who know GitHub

They work as in any open project, by fork and pull request, with the rules in
[CONTRIBUTING.md](https://github.com/cketiel/buildorderbase/blob/main/CONTRIBUTING.md): one build order
per file, our own words, `check.py` and `stats.py` before sending, a `contributor` line for their work.
