// node --test worker/test
import { test } from "node:test";
import assert from "node:assert/strict";
import { checkBuildOrder, checkProposal } from "../src/check.js";

const good = `BuildOrderStudio build-order 1
origin = scratch
title = Gateway FE
race = Protoss
matchup = PvZ
id = pvz-gateway-fe
type = economic
difficulty = intermediate
era = both
source = BuildOrderBase
checkpoint = 3:30 | Two Gateways
contributor = Ana | timings | 2026-12-05
counters = zvp-12-hatch

[steps]
0:00    0      4/9     Probe
`;

test("a good build order passes", () => {
  assert.deepEqual(checkBuildOrder("builds/protoss/pvz/pvz-gateway-fe.bo", good), []);
});

test("rules of check.py", () => {
  const p = "builds/protoss/pvz/pvz-gateway-fe.bo";
  assert.match(checkBuildOrder(p, good.replace("type = economic", "type = fast")).join(), /type must be/);
  assert.match(checkBuildOrder(p, good.replace("3:30 | Two", "3:75 | Two")).join(), /checkpoint/);
  assert.match(checkBuildOrder("builds/protoss/pvz/other.bo", good).join(), /must be named/);
  assert.match(checkBuildOrder("builds/zerg/pvz/pvz-gateway-fe.bo", good).join(), /under builds/);
  assert.match(checkBuildOrder(p, good + "\n[help es]\nhola\n").join(), /\[help\]/);
  assert.match(checkBuildOrder(p, "hello").join(), /not a build order/);
});

test("proposals touch only build orders and help pages", () => {
  assert.deepEqual(checkProposal([{ path: "help/es/builds/pvz-gateway-fe.md", text: "# Hola" }], []), []);
  assert.match(checkProposal([{ path: ".github/workflows/x.yml", text: "x" }], []).join(), /may write/);
  assert.match(checkProposal([], ["database.txt"]).join(), /may delete/);
  assert.match(checkProposal([], []).join(), /empty/);
  const big = { path: "help/es/builds/a.md", text: "x".repeat(300 * 1024) };
  assert.match(checkProposal([big], []).join(), /larger/);
});
