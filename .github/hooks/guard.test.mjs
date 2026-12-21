// node --test .github/hooks/guard.test.mjs
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { test } from "node:test";
import { refusal } from "./guard.mjs";

const sh = (command) => refusal("bash", { command });

test("refuses what no agent runs here", () => {
  for (const c of [
    "git push origin main",
    "git push -u origin HEAD:main",
    "git push origin copilot/x:refs/heads/main",
    "git push --force origin copilot/x",
    "git push -f",
    "git push --force-with-lease origin copilot/x",
    "git push origin +copilot/x",
    "gh pr merge 12 --squash",
    "gh workflow run accuracy-gate.yml",
    "gh release create v1",
    "CT_ALCHEMY_KEY=abc cargo run -p ct-cli -- eth tx 0x1",
    "echo $CT_INFURA_KEY",
    "echo $env:CT_TRONGRID_KEY",
    "cargo test --workspace -- --ignored",
    "cat .env",
    "type C:\\Users\\x\\AppData\\Roaming\\org.chaintrail.desktop\\settings.json",
  ]) assert.ok(sh(c), c);
});

test("lets ordinary work through", () => {
  for (const c of [
    "git push -u origin copilot/route-table-tests",
    "git push origin copilot/main-routes",
    "git fetch origin main && git merge origin/main",
    "git log --format=%s main..HEAD",
    "cargo test --workspace",
    "cargo fmt --all",
    "grep -rn CT_ALCHEMY_KEY crates",
    "gh pr create --draft --title x",
    "gh pr view 81",
    "cat app/ui/.oxlintrc.json",
    "ls crates/ct-providers/src/environment.rs",
  ]) assert.equal(sh(c), null, c);
});

test("files, a string of arguments, and unknown tools", () => {
  assert.ok(refusal("view", { path: "/home/u/repo/.env" }));
  assert.ok(refusal("create", { path: ".env.local", file_text: "x" }));
  assert.equal(refusal("view", { path: "docs/ROADMAP.md" }), null);
  assert.equal(refusal("edit", { path: "CLAUDE.md", new_str: "run git push origin main never" }), null);
  assert.ok(refusal("powershell", '{"command":"git push origin main"}'));
  assert.equal(refusal("bash", undefined), null);
});

test("as the hook runs it: one deny object, or silence", () => {
  const run = (input) => spawnSync("node", [".github/hooks/guard.mjs"], { input, encoding: "utf8" });
  const denied = run(JSON.stringify({ toolName: "bash", toolArgs: { command: "git push origin main" } }));
  assert.equal(denied.status, 0);
  assert.equal(JSON.parse(denied.stdout).permissionDecision, "deny");
  for (const input of [JSON.stringify({ toolName: "bash", toolArgs: { command: "ls" } }), "not json", ""]) {
    const r = run(input);
    assert.equal(r.status, 0);
    assert.equal(r.stdout, "");
  }
});
