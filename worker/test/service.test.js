// The whole service with a fake KV store and a fake GitHub.
import { test } from "node:test";
import assert from "node:assert/strict";
import worker from "../src/index.js";

function kv() {
  const m = new Map();
  return {
    async get(k, type) {
      const v = m.get(k);
      return v === undefined ? null : type === "json" ? JSON.parse(v) : v;
    },
    async put(k, v) {
      m.set(k, v);
    },
    async list({ prefix }) {
      return { keys: [...m.keys()].filter((k) => k.startsWith(prefix)).map((name) => ({ name })) };
    },
  };
}

const calls = [];
globalThis.fetch = async (url, init = {}) => {
  const path = new URL(url).pathname;
  calls.push(`${init.method} ${path}`);
  const reply = (data, status = 200) => new Response(JSON.stringify(data), { status });
  if (path === "/user") return reply({ login: "bobot" });
  if (path.endsWith("/forks")) return reply({}, 202);
  if (path.endsWith("/branches/main")) return reply({});
  if (path.endsWith("/merge-upstream")) return reply({});
  if (path.endsWith("/git/ref/heads/main")) return reply({ object: { sha: "abc" } });
  if (path.endsWith("/git/refs")) return reply({}, 201);
  if (path.includes("/contents/") && init.method === "GET") return reply({ message: "Not Found" }, 404);
  if (path.includes("/contents/")) return reply({}, 201);
  if (path.endsWith("/pulls") && init.method === "POST") return reply({ number: 7, html_url: "https://github.com/x/y/pull/7" }, 201);
  if (path.endsWith("/pulls/7")) return reply({ title: "Propose x", state: "open", html_url: "https://github.com/x/y/pull/7" });
  return reply({ message: "?" }, 404);
};

const env = { KEYS: kv(), REPO: "cketiel/buildorderbase", GITHUB_TOKEN: "t", ADMIN_TOKEN: "secret" };
const req = (method, path, body, auth) =>
  worker.fetch(new Request(`https://keys.test${path}`, { method, body: body && JSON.stringify(body), headers: auth ? { authorization: `Bearer ${auth}` } : {} }), env);

test("keys, a proposal and its state", async () => {
  assert.equal((await req("GET", "/admin/api/keys", undefined, "wrong")).status, 401);
  const made = await (await req("POST", "/admin/api/keys", { name: "Ana" }, "secret")).json();
  assert.match(made.key, /^[A-Z2-9]{6}(-[A-Z2-9]{6}){3}$/);

  const file = { path: "help/es/builds/pvz-gateway-fe.md", text: "# Gateway FE\n" };
  assert.equal((await req("POST", "/propose", { key: "NOPE-NOPE-NOPE", files: [file] })).status, 403);
  const bad = await req("POST", "/propose", { key: made.key, files: [{ path: "database.txt", text: "x" }] });
  assert.equal(bad.status, 422);
  const sent = await (await req("POST", "/propose", { key: made.key.toLowerCase(), files: [file], comment: "Help in Spanish" })).json();
  assert.equal(sent.url, "https://github.com/x/y/pull/7");
  assert.ok(calls.includes("POST /repos/cketiel/buildorderbase/pulls"));

  const state = await (await req("GET", `/proposals?key=${made.key}`)).json();
  assert.deepEqual(state, { name: "Ana", proposals: [{ number: 7, title: "Propose x", state: "open", url: "https://github.com/x/y/pull/7" }] });

  await req("POST", `/admin/api/keys/${made.id}/suspend`, undefined, "secret");
  assert.equal((await req("POST", "/propose", { key: made.key, files: [file] })).status, 403);
  const list = await (await req("GET", "/admin/api/keys", undefined, "secret")).json();
  assert.equal(list.keys[0].status, "suspended");
  assert.equal(list.keys[0].sent, 1);
});
