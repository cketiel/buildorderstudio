// The rules of Build Order Base's scripts/check.py that can be checked on
// one file at a time. The pull request still runs check.py in full (links
// between build orders, CONTRIBUTORS.txt, STATS.md).

const RACES = { protoss: "p", terran: "t", zerg: "z" };
const TYPES = new Set(["cheese", "aggressive", "all-in", "balanced", "economic", "defensive"]);
const ORIGINS = new Set(["scratch", "edited"]);
const DIFFICULTIES = new Set(["beginner", "intermediate", "advanced"]);
const ERAS = new Set(["classic", "modern", "both"]);
const TIMED = /^\d+:[0-5]\d \| \S/;
const CONTRIBUTOR = /^[^|]*\S[^|]* \| [^|]+ \| \d{4}-\d{2}-\d{2}( \| https:\/\/\S+)?$/;
const ID = /^[a-z]v[a-z](-[a-z0-9]+)+$/;

/** Largest file accepted, and most files in one proposal. */
export const MAX_FILE = 200 * 1024;
export const MAX_FILES = 20;

/** Header keys of a file (before its first [section]): first line and pairs. */
export function header(text) {
  const lines = text.split(/\r?\n/);
  const pairs = [];
  for (const raw of lines.slice(1)) {
    const line = raw.trim();
    if (line.startsWith("[")) break;
    if (!line || line.startsWith("#") || !line.includes("=")) continue;
    const i = line.indexOf("=");
    pairs.push([line.slice(0, i).trim(), line.slice(i + 1).trim()]);
  }
  return { first: (lines[0] || "").trim(), pairs };
}

/** Problems of a build order file at `path` (relative to the database root). */
export function checkBuildOrder(path, text) {
  const errors = [];
  const err = (m) => errors.push(`${path}: ${m}`);
  const parts = path.split("/");
  if (parts.length !== 4 || parts[0] !== "builds" || !(parts[1] in RACES)) {
    return [`${path}: must be under builds/<race>/<matchup>/`];
  }
  const [, race, matchup, file] = parts;
  if (!/^[ptz]v[ptz]$/.test(matchup) || matchup[0] !== RACES[race]) {
    return [`${path}: must be under builds/<race>/<matchup>/`];
  }
  const { first, pairs } = header(text);
  if (!first.startsWith("BuildOrderStudio build-order ")) return [`${path}: not a build order`];
  const keys = {};
  for (const [k, v] of pairs) (keys[k] ||= []).push(v);
  const one = (k) => (keys[k] || [""])[0];
  for (const k of ["id", "title", "race", "matchup", "origin", "source", "type", "difficulty", "era"]) {
    if (!one(k)) err(`'${k}' is missing`);
  }
  const id = one("id");
  if (id && !ID.test(id)) err(`id '${id}' must look like zvt-2-hatch-muta`);
  if (id && file !== `${id}.bo`) err(`the file must be named ${id}.bo`);
  if (id && !id.startsWith(matchup + "-")) err(`the id must start with '${matchup}-'`);
  if (one("race").toLowerCase() !== race) err(`race '${one("race")}' does not match the folder`);
  if (one("matchup").toLowerCase() !== matchup) err(`matchup '${one("matchup")}' does not match the folder`);
  if (one("source") !== "BuildOrderBase") err("source must be BuildOrderBase");
  if (one("type") && !TYPES.has(one("type"))) err(`type must be one of ${[...TYPES].sort().join(", ")}`);
  if (one("origin") && !ORIGINS.has(one("origin"))) err("origin must be scratch or edited");
  if (one("difficulty") && !DIFFICULTIES.has(one("difficulty"))) err("difficulty must be beginner, intermediate or advanced");
  if (one("era") && !ERAS.has(one("era"))) err("era must be classic, modern or both");
  for (const k of ["checkpoint", "scout"]) {
    for (const v of keys[k] || []) if (!TIMED.test(v)) err(`${k} = ${v} must look like '3:30 | text'`);
  }
  for (const v of keys.contributor || []) {
    if (!CONTRIBUTOR.test(v)) err(`contributor = ${v} must look like 'name | what | YYYY-MM-DD' or '… | https://link'`);
  }
  if (/^\s*\[help[ \]]/m.test(text)) err("[help] sections are not used in the database: the help goes in help/<lang>/builds/");
  for (const v of keys.reference || []) {
    if (!v.startsWith("https://") || !v.includes(" | ")) err(`reference = ${v} must look like 'https://… | description'`);
  }
  for (const k of ["counters", "counters-soft", "parent"]) {
    for (const v of keys[k] || []) if (!ID.test(v)) err(`${k} = ${v} must be an id like zvt-2-hatch-muta`);
  }
  return errors;
}

/** Problems of a whole proposal: which paths it may touch, sizes, and each file. */
export function checkProposal(files, deleted) {
  const errors = [];
  if (!Array.isArray(files) || !Array.isArray(deleted)) return ["files and deleted must be lists"];
  if (files.length + deleted.length === 0) return ["the proposal is empty"];
  if (files.length + deleted.length > MAX_FILES) return [`at most ${MAX_FILES} files in one proposal`];
  const allowed = (p) => /^builds\/[a-z]+\/[a-z]v[a-z]\/[a-z0-9-]+\.bo$/.test(p) || /^help\/[a-z]{2}\/builds\/[a-z0-9-]+\.md$/.test(p);
  for (const p of deleted) if (typeof p !== "string" || !allowed(p)) errors.push(`${p}: not a path a proposal may delete`);
  for (const f of files) {
    if (typeof f?.path !== "string" || typeof f?.text !== "string") {
      errors.push("each file needs a path and a text");
      continue;
    }
    if (!allowed(f.path)) errors.push(`${f.path}: not a path a proposal may write`);
    else if (new TextEncoder().encode(f.text).length > MAX_FILE) errors.push(`${f.path}: larger than ${MAX_FILE / 1024} KB`);
    else if (f.path.endsWith(".bo")) errors.push(...checkBuildOrder(f.path, f.text));
  }
  return errors;
}
