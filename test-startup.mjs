import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { resolve } from "node:path";
import { Client } from "@modelcontextprotocol/sdk/client/index.js";
import { StdioClientTransport } from "@modelcontextprotocol/sdk/client/stdio.js";

const sc = resolve(process.env.SystemRoot, "System32/sc.exe");
if (spawnSync(sc, ["query", "LocalGit"]).status !== 1060) {
  throw Error("Cet essai nécessite une machine sans service LocalGit installé.");
}
const root = mkdtempSync(resolve(tmpdir(), "localgit-start-"));
const env = { ...process.env, LOCALAPPDATA: root };
delete env.LOCALGIT_PROFILE;
delete env.LOCALGIT_PORTABLE;
delete env.LOCALGIT_ROOT;
const installed = process.argv.includes("--installed");
if (installed) {
  env.LOCALGIT_PORTABLE = "1";
  env.LOCALGIT_ROOT = root;
}
const command = installed
  ? resolve(process.env.LOCALAPPDATA, "Programs/LocalGit/localgit-mcp.exe")
  : resolve("target/delivery/localgit-mcp.exe");
const client = new Client({ name: "startup", version: "1" });
const status = async () => {
  const result = await client.callTool({ name: "app_status", arguments: {} });
  assert.ok(result.structuredContent, JSON.stringify(result.content));
  return result.structuredContent;
};
let pid;
function stop() {
  if (!pid) return;
  process.kill(pid);
  pid = undefined;
}
try {
  await client.connect(new StdioClientTransport({ command, cwd: root, env }));
  const first = await status();
  pid = first.pid;
  assert.equal(first.dark, false);
  const check = spawnSync(command, ["--ensure"], { env, cwd: root, encoding: "utf8", timeout: 15000 });
  assert.equal(check.status, 0, check.stderr);
  assert.ok(check.stdout.includes(`PID ${pid}`));
  await client.callTool({ name: "set_theme", arguments: { dark: true } });
  assert.equal((await status()).dark, true);
  stop();
  const next = await status();
  pid = next.pid;
  assert.notEqual(pid, first.pid);
  assert.equal(next.dark, true);
  console.log("Démarrage, réutilisation et reprise MCP validés", first.pid, pid);
} finally {
  stop();
  await client.close();
  rmSync(root, { recursive: true, force: true, maxRetries: 10 });
}
