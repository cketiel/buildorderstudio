// Build Order Studio key service: proposals to Build Order Base from
// contributors without a GitHub account (docs/MAINTENANCE.md, stage 6).
//
//   POST /propose            a proposal sent with a key -> pull request
//   GET  /proposals?key=…    the proposals sent with that key and their state
//   GET  /admin              page to create, suspend and revoke keys
//   /admin/api/…             the page's calls (Authorization: Bearer ADMIN_TOKEN)
//
// Bindings (wrangler.toml): KEYS (KV namespace), REPO ("owner/name").
// Secrets: GITHUB_TOKEN (the bot account's token, scope public_repo),
// ADMIN_TOKEN (the owner's password for /admin).

import { checkProposal } from "./check.js";
import { ADMIN_PAGE } from "./admin.js";

/** Proposals one key may send in a day. */
const DAILY = 20;

const json = (data, status = 200) =>
  new Response(JSON.stringify(data), { status, headers: { "content-type": "application/json; charset=utf-8" } });

async function sha256(text) {
  const d = await crypto.subtle.digest("SHA-256", new TextEncoder().encode(text));
  return [...new Uint8Array(d)].map((b) => b.toString(16).padStart(2, "0")).join("");
}

/** A new key: 24 letters and digits, easy to copy. */
function newKey() {
  const abc = "ABCDEFGHJKLMNPQRSTUVWXYZ23456789";
  const bytes = crypto.getRandomValues(new Uint8Array(24));
  const k = [...bytes].map((b) => abc[b % abc.length]).join("");
  return `${k.slice(0, 6)}-${k.slice(6, 12)}-${k.slice(12, 18)}-${k.slice(18)}`;
}

/** The record of a key ("k:" + its hash; the key itself is never stored). */
async function keyRecord(env, key) {
  if (typeof key !== "string" || key.length < 10) return null;
  const id = await sha256(key.trim().toUpperCase());
  const rec = await env.KEYS.get(`k:${id}`, "json");
  return rec ? { id, ...rec } : null;
}

function base64(text) {
  const bytes = new TextEncoder().encode(text);
  let s = "";
  for (const b of bytes) s += String.fromCharCode(b);
  return btoa(s);
}

/** A call to GitHub's API as the bot. */
async function gh(env, method, path, body) {
  const r = await fetch(`https://api.github.com${path}`, {
    method,
    headers: {
      authorization: `Bearer ${env.GITHUB_TOKEN}`,
      accept: "application/vnd.github+json",
      "x-github-api-version": "2022-11-28",
      "user-agent": "BuildOrderStudio-keys",
      "content-type": "application/json",
    },
    body: body === undefined ? undefined : JSON.stringify(body),
  });
  const text = await r.text();
  let data = null;
  try {
    data = text ? JSON.parse(text) : null;
  } catch {
    data = text;
  }
  return { status: r.status, data };
}

async function ok(env, method, path, body, what) {
  const r = await gh(env, method, path, body);
  if (r.status < 200 || r.status > 299) throw new Error(`${what}: HTTP ${r.status} ${r.data?.message ?? ""}`);
  return r.data;
}

/** Opens the pull request from the bot's fork, naming the contributor. */
async function openPullRequest(env, rec, p) {
  const upstream = env.REPO;
  const name = upstream.split("/")[1];
  const bot = (await ok(env, "GET", "/user", undefined, "bot")).login;
  await ok(env, "POST", `/repos/${upstream}/forks`, {}, "fork");
  const fork = `${bot}/${name}`;
  for (let i = 0; i < 15; i++) {
    if ((await gh(env, "GET", `/repos/${fork}/branches/main`)).status === 200) break;
    await new Promise((r) => setTimeout(r, 2000));
  }
  await gh(env, "POST", `/repos/${fork}/merge-upstream`, { branch: "main" });
  const sha = (await ok(env, "GET", `/repos/${upstream}/git/ref/heads/main`, undefined, "main")).object.sha;
  const branch = `key-${rec.id.slice(0, 8)}-${Date.now()}`;
  await ok(env, "POST", `/repos/${fork}/git/refs`, { ref: `refs/heads/${branch}`, sha }, "branch");
  const ids = p.files.filter((f) => f.path.endsWith(".bo")).map((f) => f.path.split("/").pop().replace(/\.bo$/, ""));
  const title = `Propose ${ids.join(", ") || "help pages"} (${rec.name})`;
  const existing = async (path) => {
    const r = await gh(env, "GET", `/repos/${fork}/contents/${path}?ref=${branch}`);
    return r.status === 200 ? r.data.sha : undefined;
  };
  for (const f of p.files) {
    const s = await existing(f.path);
    await ok(env, "PUT", `/repos/${fork}/contents/${f.path}`, { message: title, content: base64(f.text), branch, ...(s ? { sha: s } : {}) }, f.path);
  }
  for (const path of p.deleted) {
    const s = await existing(path);
    if (s) await ok(env, "DELETE", `/repos/${fork}/contents/${path}`, { message: title, sha: s, branch }, path);
  }
  const body = [
    `Proposed with a key from Build Order Studio ${p.app_version ?? ""}.`,
    "",
    `- Contributor: ${rec.name} (door: key)`,
    `- Base version: ${p.base_version ?? ""}`,
    "- Files:",
    ...p.files.map((f) => `  - \`${f.path}\``),
    ...p.deleted.map((d) => `  - deleted \`${d}\``),
    ...(p.comment ? ["", String(p.comment).slice(0, 2000)] : []),
  ].join("\n");
  const pr = await ok(env, "POST", `/repos/${upstream}/pulls`, { title, head: `${bot}:${branch}`, base: "main", body, maintainer_can_modify: true }, "pull request");
  return pr;
}

async function propose(request, env) {
  let p;
  try {
    p = await request.json();
  } catch {
    return json({ error: "the body must be JSON" }, 400);
  }
  const rec = await keyRecord(env, p.key);
  if (!rec || rec.status === "revoked") return json({ error: "unknown key" }, 403);
  if (rec.status !== "active") return json({ error: "this key is suspended" }, 403);
  p.files ??= [];
  p.deleted ??= [];
  const problems = checkProposal(p.files, p.deleted);
  if (problems.length) return json({ error: "the files do not follow the rules", problems }, 422);
  const day = new Date().toISOString().slice(0, 10);
  const counter = `c:${rec.id}:${day}`;
  const used = Number((await env.KEYS.get(counter)) ?? 0);
  if (used >= DAILY) return json({ error: `at most ${DAILY} proposals a day` }, 429);
  await env.KEYS.put(counter, String(used + 1), { expirationTtl: 2 * 86400 });
  try {
    const pr = await openPullRequest(env, rec, p);
    const sent = rec.sent ?? [];
    sent.unshift(pr.number);
    await env.KEYS.put(`k:${rec.id}`, JSON.stringify({ ...rec, id: undefined, sent: sent.slice(0, 100), last: day }));
    return json({ url: pr.html_url, number: pr.number });
  } catch (e) {
    return json({ error: String(e.message ?? e) }, 502);
  }
}

async function proposals(url, env) {
  const rec = await keyRecord(env, url.searchParams.get("key"));
  if (!rec || rec.status === "revoked") return json({ error: "unknown key" }, 403);
  const out = [];
  for (const n of (rec.sent ?? []).slice(0, 15)) {
    const r = await gh(env, "GET", `/repos/${env.REPO}/pulls/${n}`);
    if (r.status !== 200) continue;
    const state = r.data.state === "open" ? "open" : r.data.merged_at ? "merged" : "closed";
    out.push({ number: n, title: r.data.title, state, url: r.data.html_url });
  }
  return json({ name: rec.name, proposals: out });
}

async function admin(request, env, url) {
  const auth = request.headers.get("authorization") ?? "";
  if (!env.ADMIN_TOKEN || auth !== `Bearer ${env.ADMIN_TOKEN}`) return json({ error: "not allowed" }, 401);
  const path = url.pathname.replace("/admin/api", "");
  if (request.method === "GET" && path === "/keys") {
    const list = await env.KEYS.list({ prefix: "k:" });
    const keys = [];
    for (const k of list.keys) {
      const rec = await env.KEYS.get(k.name, "json");
      keys.push({ id: k.name.slice(2), name: rec.name, status: rec.status, created: rec.created, last: rec.last ?? "", sent: (rec.sent ?? []).length });
    }
    return json({ keys });
  }
  if (request.method === "POST" && path === "/keys") {
    const { name } = await request.json();
    if (!name || typeof name !== "string" || name.length > 60 || name.includes("|")) return json({ error: "a name to credit, without |" }, 400);
    const key = newKey();
    const id = await sha256(key);
    await env.KEYS.put(`k:${id}`, JSON.stringify({ name: name.trim(), status: "active", created: new Date().toISOString().slice(0, 10) }));
    return json({ key, id });
  }
  const m = path.match(/^\/keys\/([0-9a-f]{64})\/(suspend|activate|revoke)$/);
  if (request.method === "POST" && m) {
    const rec = await env.KEYS.get(`k:${m[1]}`, "json");
    if (!rec) return json({ error: "no such key" }, 404);
    rec.status = { suspend: "suspended", activate: "active", revoke: "revoked" }[m[2]];
    await env.KEYS.put(`k:${m[1]}`, JSON.stringify(rec));
    return json({ ok: true });
  }
  return json({ error: "not found" }, 404);
}

export default {
  async fetch(request, env) {
    const url = new URL(request.url);
    if (request.method === "POST" && url.pathname === "/propose") return propose(request, env);
    if (request.method === "GET" && url.pathname === "/proposals") return proposals(url, env);
    if (request.method === "GET" && url.pathname === "/admin") {
      return new Response(ADMIN_PAGE, { headers: { "content-type": "text/html; charset=utf-8" } });
    }
    if (url.pathname.startsWith("/admin/api/")) return admin(request, env, url);
    return json({ service: "Build Order Studio keys" }, url.pathname === "/" ? 200 : 404);
  },
};
