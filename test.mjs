import fs from "node:fs";
import { PNG } from "pngjs";
import { Client } from "@modelcontextprotocol/sdk/client/index.js";
import { StdioClientTransport } from "@modelcontextprotocol/sdk/client/stdio.js";
import { chromium } from "playwright";
import { spawn, execFileSync } from "node:child_process";
import { mkdtempSync, readFileSync, rmSync, mkdirSync } from "node:fs";
import { tmpdir } from "node:os";
import { resolve } from "node:path";
import { pathToFileURL } from "node:url";
import { once } from "node:events";
import { setTimeout as delay } from "node:timers/promises";
import assert from "node:assert/strict";
import WebSocket from "ws";
import net from "node:net";
const profile = mkdtempSync(resolve(tmpdir(), "localgit-"));
const env = {
  ...process.env,
  LOCALGIT_PROFILE: profile,
  WEBVIEW2_USER_DATA_FOLDER: resolve(profile, "webview"),
};
delete env.LOCALGIT_ROOT;
const bin = (n) => resolve("target/delivery/localgit-" + n + ".exe");
const mcp = new Client({ name: "test", version: "1" });
const call = (name, args = {}) => mcp.callTool({ name, arguments: args });
async function wait(fn) {
  for (let i = 0; i < 100; i++) {
    try {
      const v = await fn();
      if (v) return v;
    } catch {}
    await delay(100);
  }
  throw Error("Délai dépassé " + fn);
}
let service, app, browser, reference, ws;
function start() {
  service = spawn(bin("service"), ["--console"], { env, windowsHide: true });
  service.stderr.pipe(process.stderr);
  return wait(() =>
    readFileSync(resolve(profile, "session"), "utf8").split("\n"),
  );
}
async function stop(p) {
  if (p?.exitCode === null && !p.killed) {
    const done = once(p, "exit");
    p.kill();
    await done;
  }
}
try {
  mkdirSync("captures", { recursive: true });
  const [port, Authorization] = await start();
  const url = "http://127.0.0.1:" + port + "/v1";
  assert.equal((await fetch(url + "/state")).status, 401);
  await mcp.connect(new StdioClientTransport({ command: bin("mcp"), env }));
  console.log((await mcp.listTools()).tools.map((t) => t.name));
  const state = async () => (await call("app_status")).structuredContent;
  console.log(await state());
  assert.equal((await state()).dark, false);
  assert.equal((await call("set_theme", { dark: "invalid" })).isError, true);
  assert.equal((await state()).dark, false);
  ws = new WebSocket(url.replace("http", "ws") + "/events", {
    headers: { Authorization },
  });
  await once(ws, "open");
  const msg = once(ws, "message", { signal: AbortSignal.timeout(4000) });
  await call("set_theme", { dark: true });
  assert.equal(JSON.parse((await msg)[0]).event, "settings.changed");
  ws.close();
  await stop(service);
  rmSync(resolve(profile, "session"));
  assert.equal((await call("app_status")).isError, true);
  assert.equal(fs.existsSync(resolve(profile, "session")), false);
  await start();
  assert.equal((await state()).pid, service.pid);
  assert.equal((await state()).dark, true);
  await call("set_theme", { dark: false });
  const socket = net.createServer().listen(0, "127.0.0.1");
  await once(socket, "listening");
  const debug = socket.address().port;
  socket.close();
  const t = Date.now();
  app = spawn(bin("desktop"), [], {
    env: {
      ...env,
      WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: "--remote-debugging-port=" + debug,
    },
  });
  const endpoint = "http://127.0.0.1:" + debug;
  await wait(async () =>
    (await (await fetch(endpoint + "/json/list")).json()).find(
      (x) => x.type === "page",
    ),
  );
  browser = await chromium.connectOverCDP(endpoint);
  const page = browser.contexts()[0].pages()[0];
  const errors = [];
  page.on("console", (m) => {
    if (m.type() === "error") console.log(m.text().slice(0, 160));
  });
  page.on("pageerror", (e) => errors.push(e.message));
  console.log(page.url());
  await page.waitForSelector("#q", { timeout: 5000 });
  assert.equal(await page.locator("nav > .cap, nav > button").count(), 0);
  console.log("Ouverture observée ms", Date.now() - t);
  const size = await page.evaluate(() => ({
    width: innerWidth,
    height: innerHeight,
  }));
  console.log(size);
  reference = await chromium.launch({ channel: "msedge" });
  const ref = await reference.newPage({ viewport: size });
  await ref.goto(pathToFileURL(resolve("design/Bureau.html")).href);
  for (const [name, p] of [
    ["reference", ref],
    ["desktop", page],
  ]) {
    await p.screenshot({ animations: "disabled", path: "captures/" + name + ".png" });
    await p.locator("#tab1").click();
    await p.screenshot({ animations: "disabled", path: "captures/" + name + "-history.png" });
    await p.locator("#tab0").click();
  }
  for (const suffix of ["", "-history"]) {
    const [a, b] = ["reference", "desktop"].map((n) =>
      PNG.sync.read(readFileSync("captures/" + n + suffix + ".png")),
    );
    assert.equal(a.width, b.width);
    const comparison = new PNG({ width: a.width, height: a.height / 2 });
    let changed = 0;
    for (let y = 0; y < a.height; y++)
      for (let x = 0; x < a.width; x++) {
        const i = (y * a.width + x) * 4;
        if (a.data.readUInt32LE(i) !== b.data.readUInt32LE(i)) changed++;
        for (const [j, img] of [a, b].entries())
          if (!(y % 2 || x % 2))
            comparison.data.writeUInt32LE(
              img.data.readUInt32LE(i),
              4 * ((y / 2) * a.width + x / 2 + (j * a.width) / 2),
            );
      }
    fs.writeFileSync(
      "captures/comparison" + suffix + ".png",
      PNG.sync.write(comparison),
    );
    console.log(suffix, "pixels modifiés", changed);
  }
  for (const pane of ["sidebar", "files"]) {
    const handle = page.locator('[data-pane="' + pane + '"]');
    const width = async () => Number(await handle.getAttribute("aria-valuenow"));
    const initial = await width();
    const box = await handle.boundingBox();
    await page.mouse.move(box.x + 4, box.y + 60);
    await page.mouse.down();
    await page.mouse.move(box.x + 84, box.y + 60, {steps: 6});
    // WebView2 peut regrouper les déplacements avant le prochain rendu.
    await wait(async () => (await width()) === initial + 80);
    await page.mouse.up();
    assert.equal(await width(),initial + 80);
    await handle.press("ArrowLeft");
    assert.equal(await width(),initial + 70);
    await page.locator("#tab1").click();
    assert.equal(await width(),initial + 70);
    await page.screenshot({path:"captures/resize-"+pane+".png",animations:"disabled"});
    await handle.dblclick();
    assert.equal(await width(),initial);
    await page.locator("#tab0").click();
  }
  for (const reducedMotion of ["no-preference", "reduce"]) {
    await page.emulateMedia({ reducedMotion });
    const toggle = page.locator("#toggleRepos");
    const moving = await toggle.evaluate(el=>{
      el.click();
      return document.querySelector(".grid").getAnimations().some(a=>a.transitionProperty==="grid-template-columns");
    });
    assert.equal(moving, reducedMotion !== "reduce");
    await page.locator(".grid").evaluate(el=>Promise.all(el.getAnimations().map(a=>a.finished)));
    assert.equal(await page.locator(".rail").evaluate(el=>el.offsetWidth),42);
    assert.equal(await page.locator("#directory").evaluate(el=>el.inert),true);
    await page.screenshot({path:"captures/folded.png"});
    await page.locator("#tab1").click();
    assert.equal(await toggle.getAttribute("aria-expanded"),"false");
    if(reducedMotion==="reduce") await page.keyboard.press("Control+k");
    else await toggle.click();
    assert.equal(await toggle.getAttribute("aria-expanded"),"true");
    await page.locator("#tab0").click();
    const animations = () => document.getAnimations().map(a =>
      a.transitionProperty ?? a.effect.pseudoElement);
    const menu = await page.evaluate(() => {
      document.querySelector("#branchTrigger").click();
      return document.querySelector("#branchMenu").getAnimations().map(a=>a.transitionProperty);
    });
    assert.equal(menu.includes("clip-path"), reducedMotion !== "reduce");
    await page.keyboard.press("Escape");
    await page.locator("#branchMenu").waitFor({state:"hidden"});
    const dialog = await page.evaluate(() => {
      document.querySelector(".add").click();
      return document.querySelector("dialog").getAnimations().map(a=>a.transitionProperty);
    });
    assert.equal(dialog.includes("opacity"), reducedMotion !== "reduce");
    await page.keyboard.press("Escape");
    await page.locator("dialog").waitFor({state:"hidden"});
    await page.locator("#tab1").evaluate(el=>el.click());
    assert.equal((await page.evaluate(animations)).includes("::after"), reducedMotion !== "reduce");
    assert.equal(await page.locator(".diff").evaluate(el=>el.getAnimations().length),0);
    await page.locator("#tab0").click();
  }
  await page.emulateMedia({ reducedMotion: "no-preference" });
  await page.locator("#q").fill("zzzz");
  assert.equal(await page.locator(".repoRow").count(), 0);
  await page.locator("#q").fill("");
  await page.locator(".repoRow button").nth(2).click();
  await page.getByRole("button", { name: "Thème" }).click();
  await wait(async () => (await state()).dark);
  await call("set_theme", { dark: false });
  await page.waitForFunction(
    () => !document.body.classList.contains("dark"),
    null,
    { timeout: 6000 },
  );
  await stop(service);
  await page.getByRole("status").waitFor({ timeout: 6000 });
  rmSync(resolve(profile, "session"));
  await start();
  await page.getByRole("status").waitFor({ state: "detached", timeout: 8000 });
  console.log(
    execFileSync(
      "powershell.exe",
      [
        "-NoProfile",
        "-Command",
        `$ids=@(${service.pid},${app.pid}); $all=Get-CimInstance Win32_Process; 1..4 | ForEach-Object {$ids+=@($all|Where-Object {$_.ParentProcessId -in $ids}|Select-Object -ExpandProperty ProcessId)}; Get-Process -Id ($ids|Sort-Object -Unique) -ErrorAction SilentlyContinue | Select-Object Name,WorkingSet64,PrivateMemorySize64,CPU`,
      ],
      { encoding: "utf8" },
    ),
  );
  assert.deepEqual(errors, []);
  await stop(app);
  assert.equal((await state()).pid, service.pid);
  console.log("OK");
} finally {
  ws?.terminate();
  await reference?.close();
  await stop(app);
  await mcp.close();
  await stop(service);
  rmSync(profile, {
    recursive: true,
    force: true,
    maxRetries: 10,
    retryDelay: 200,
  });
}
