# Contribution process for the official database

> Status: proposal, accepted as the plan. It details stage 5 and 6 of [MAINTENANCE.md](MAINTENANCE.md):
> how corrections reach the official database ([buildorderbase](https://github.com/cketiel/buildorderbase)),
> who may send them, how the owner supervises and approves them, and how contributors are credited.

## Principles

1. **Every change is a pull request** into `main`, and **only the owner (or a maintainer) merges it**.
   No channel writes to `main` directly.
2. **One process, several doors.** However a correction arrives (pull request, Build Order Studio, a file, a key),
   it ends as a pull request with the same checks, labels and review.
3. **The contributor needs to know the game, not GitHub.**
4. **Credit is automatic**: the `contributor` line is written by the tool, not remembered by people.

## Who contributes, and through which door

| Case | Door | What the contributor does | When |
| --- | --- | --- | --- |
| 1a. Has GitHub and knows it | **Fork and pull request** | Follows CONTRIBUTING.md | Now |
| 1b. Has GitHub, does not know it | **Build Order Studio, GitHub sign-in** | Edits in Build Order Studio, *Propose to the official database*, types a code on github.com once | Stage 5 |
| 2. No GitHub account | **Plan B: proposal file (`.bop`)** | Edits in Build Order Studio, *Export proposal*, sends the file by mail or Discord | First, from the start |
| 2, later | **Collaborator key (Worker)** | Edits in Build Order Studio, *Propose*, the key does the rest | Stage 6, if Plan B falls short |

### 1a. Fork and pull request

Described in [CONTRIBUTING.md](https://github.com/cketiel/buildorderbase/blob/main/CONTRIBUTING.md).
The contributor adds their own `contributor` line; CI checks it is there.

### 1b. Build Order Studio with GitHub sign-in (device flow)

1. **Account → Sign in with GitHub**: Build Order Studio shows an 8-character code and opens
   github.com/login/device; the contributor types it and approves. Build Order Studio keeps the token in the
   Windows credential store.
2. **Propose to the official database**, with a comment ("timings from 12 ASL replays"). Build Order Studio:
   forks buildorderbase into their account (once), creates a branch `proposal/<id>-<date>`, writes the
   changed files with their `contributor` line, and opens a pull request labelled `via:app`.
3. **My proposals** shows each one: open, changes requested (with the comment), merged, closed.
   Answering a request for changes edits the same pull request.

Needed once, by the owner: an **OAuth App** (Settings → Developer settings → OAuth Apps) with
*Enable Device Flow* on. Scope `public_repo`. Its client id goes in Build Order Studio; there is no secret.

### 2. Plan B: the proposal file

**File → Export proposal** writes `name-date.bop`, a zip:

```text
proposal.txt          format version, contributor name, optional contact, comment,
                      database version it started from, Build Order Studio version, date
builds/…/<id>.bo      every changed or new build order, at its path in the repository
help/<lang>/builds/…  every changed help page
deleted.txt           optional: paths to remove
```

The contributor sends it by mail, Discord or WhatsApp. The owner, in maintainer mode, **Proposals →
Import file**: Build Order Studio shows the differences against the current database, then **Open pull request**
creates it from the owner's account, labelled `via:file`, with "Proposed by <name>" in its description and
the contributor's `contributor` line in the files. From there it is reviewed like any other.

It needs no account, no server and no setup, so it is how the project starts.

Implemented (2026-12-05) as `buildorderstudio --export-proposal` and `--import-proposal`
([FILE-FORMATS.md](FILE-FORMATS.md)) and in the Database menu (**Export proposal…**, **Import proposal…**).
The *Open pull request* button is still to come: after importing, the maintainer commits and opens it with git.

### 2, later: collaborator keys through a Worker

A key replaces the GitHub account. The owner creates it, gives it to the contributor, who pastes it in
**Account → Collaborator key**. **Propose** then sends the same package as a `.bop` to a small web
function, which opens the pull request. A key can be suspended or revoked at any time.

#### Why a function and not GitHub alone

Opening a pull request takes a GitHub credential. The app cannot carry one (anyone could take it out of
the executable), and GitHub has no anonymous upload: Actions only start on events that already need an
account or a token. So something on the internet must hold the credential and check the key.

#### Design (Cloudflare Workers)

- **Cloudflare Worker**: free up to 100 000 requests a day; free address
  `buildorderstudio-proposals.<account>.workers.dev`, no server, no domain.
- **GitHub App** `buildorderstudio-bot`, installed only on buildorderbase with *Contents* and *Pull requests*
  write permission. Its private key is a Worker secret. Better than a personal token: limited to one
  repository, short-lived tokens, and pull requests show the bot as author.
- **Workers KV** holds the keys, stored as hashes: `{ name, credit name, status, created, last used }`.
- `POST /proposals` (key in the `Authorization` header, `.bop` in the body):
  1. key valid and active, at most 10 proposals a day, at most 2 MB;
  2. only paths under `builds/` and `help/`, text files, `.bo` files that parse, the checks of
     `check.py` that need no other file;
  3. branch `proposal/key-<id>/<date>`, one commit, pull request labelled `via:key`, "Proposed by
     <credit name>" in the description.
- `GET /proposals`: the state of that key's proposals, for **My proposals** in Build Order Studio.
- **Admin page** `/admin`, behind **Cloudflare Access** (free up to 50 users, sign-in with the owner's
  email): create a key (shown once), suspend, revoke, see usage.

#### Alternatives, if ever needed

| Option | Holds keys in | Notes |
| --- | --- | --- |
| Deno Deploy | Deno KV | Same design in TypeScript; free tier; `*.deno.dev` |
| Vercel or Netlify Functions | Upstash Redis or Netlify Blobs | Free tiers; `*.vercel.app`, `*.netlify.app` |
| Supabase Edge Functions | Postgres table | Free tier; a database if the register grows |
| Google Apps Script | A Google Sheet | The register is a spreadsheet the owner edits by hand; slower, quotas |
| A small VPS | A file or SQLite | Full control, costs a few dollars a month and maintenance |
| Mail or form automation (Zapier, Make) | Their storage | No code, but file handling needs paid plans |

## The GitHub organisation

> **Decision (2026-12-05):** the organisation `buildorderstudio` is created now, empty. The repositories
> `cketiel/buildorderstudio` and `cketiel/buildorderbase` stay in the owner's account and are transferred
> to it only when the first collaborators arrive. GitHub redirects the old URLs after a transfer.

An organisation is a shared GitHub account for a project, free for public repositories. It gives teams,
permissions and one place to manage people.

### Setting it up

1. github.com → **+ → New organization → Free**. Name: the project's (for example `buildorderstudio`, or
   `buildorderbase` if the project is renamed). The owner's account is its owner.
2. **Transfer** `cketiel/buildorderstudio` and `cketiel/buildorderbase` to it (repository Settings → Transfer).
   GitHub redirects the old addresses, so links and clones keep working.
3. **Settings → Authentication security**: require two-factor authentication for members.
4. **Settings → Member privileges**: base permission *Read*; members cannot create repositories.

### Teams

| Team | Repository permission on buildorderbase | Who |
| --- | --- | --- |
| `maintainers` | **Maintain** (merge, manage labels and issues; not settings) | The owner, and later trusted people |
| `reviewers` | **Triage** (label, assign, review; cannot merge or push) | Experienced players who review proposals |
| `contributors` | **Read** | Regular contributors, for recognition and mentions (`@buildorderstudio/contributors`) |

Anyone can still propose from a fork; teams are about responsibility, not about who may send.
Adding, moving or removing a person is done on the team's page; blocking an abusive account is
**Settings → Blocked users**.

### Protecting `main`

**Settings → Rules → New branch ruleset**, target `main`:

- require a pull request, with **1 approval** and **review from code owners**;
- dismiss approvals when new commits are pushed;
- require the status check `check` (the CI job) to pass;
- block force pushes and deletions.

`.github/CODEOWNERS`:

```text
*  @cketiel
```

So nothing merges without the owner's approval, even from a maintainer, until the file names more
owners (for example `help/ko/ @korean-reviewer`).

### The register of contributors

`CONTRIBUTORS.txt` in buildorderbase, one line per person, edited by maintainers:

```text
# login | credit name | role | since | door
cketiel | Build Order Studio | maintainer | 2026-12-05 | github
some-pro | SomePro | reviewer | 2027-01-10 | app
file:Jaedong-fan | JaedongFan | contributor | 2027-01-12 | file
key:7f3a | KoreanPro | contributor | 2027-02-01 | key
```

GitHub teams decide permissions; this file decides names and roles in credits, and covers people with no
GitHub login (`file:` and `key:`). CI checks that every `contributor` line of a pull request names a
person in it (or adds them), and `scripts/stats.py` builds the credits page from it.

## GitHub Actions

| Workflow | On | Does |
| --- | --- | --- |
| `check.yml` | every pull request and push | `check.py` and `stats.py` up to date; required to merge |
| `review-summary.yml` | pull request opened or updated | Posts one comment with a readable summary per build order: steps added, removed or moved, times changed, variations touched, help pages changed, contributor lines added |
| `triage.yml` | pull request opened | Labels by matchup (`zvt`, `pvp`…), by kind (`new-build`, `correction`, `help`, `translation`) and by door (`via:pr`, `via:app`, `via:file`, `via:key`); welcomes first-time contributors |
| `notify.yml` | pull request opened, review requested | Optional: a message to a private Discord channel through a webhook (a repository secret) |
| `digest.yml` | every Monday | Optional: an issue (or Discord message) listing open proposals, their age and state |
| `release.yml` | tag `v*` | Already planned: checks and builds the zip Build Order Studio downloads |

Actions never merge: approval stays with a person.

## Supervising and approving

### Being told

- **GitHub notifications**: *Watch → All activity* on buildorderbase, and the **GitHub Mobile** app for
  push notifications of new pull requests.
- **Discord** (optional, `notify.yml`) for one place that also gathers Plan B files.
- **Build Order Studio**, maintainer mode: a badge on **Proposals** when something new is waiting.

### The control panel

Two views of the same data, both free:

1. **A GitHub Project** (organisation → Projects → New, *Board*). Its built-in workflows add every new
   pull request and move it by state: **New → In review → Changes requested → Accepted → Rejected**.
   Columns show date, author, labels and linked files; filters by matchup or door.
2. **Build Order Studio → Proposals** (maintainer mode), signed in with the owner's account:
   - one list for pull requests and imported `.bop` files: date, contributor, door, build orders touched,
     check result, state;
   - opening one shows the **visual difference**: the build order before and after side by side on the
     timeline, variations, help, credits;
   - **Approve and merge**, **Request changes** (with a comment the contributor sees in Build Order Studio), **Close**.

### Reviewing

For each proposal:

1. the checks passed;
2. the summary comment matches what the description claims;
3. the evidence: replays named, and (with stage 3) the replays that match the build order;
4. the help still says the truth, and the other languages are noted if they must follow;
5. the `contributor` line is right.

Then approve and merge (squash, so each proposal is one commit), or request changes. Released with the
next database version.

## Credits

- Every accepted change carries a `contributor = name | what | YYYY-MM-DD | link` line on each build
  order it touched. The link is optional: a GitHub profile, a channel, a site.
- The help page shows "Reviewed by" with those names; the database's credits page lists everyone with
  the build orders they improved.
- The 142 first build orders are signed by Build Order Studio, with the link to its repository.

## Order of implementation

1. **Now**: organisation, teams, ruleset, CODEOWNERS, `CONTRIBUTORS.txt`, `check.yml` as required.
2. **Plan B**: `.bop` export in Build Order Studio, import and *Open pull request* in maintainer mode.
3. `triage.yml`, `review-summary.yml`, the GitHub Project board, optional Discord notifications.
4. **Proposals** panel in Build Order Studio.
5. GitHub sign-in (device flow) and **My proposals**.
6. If needed: the Worker and collaborator keys.
