import { build } from "vite";
import { chromium } from "playwright";
import assert from "node:assert/strict";
const { output } = await build({ build: { write: false } });
const browser = await chromium.launch({ channel: "chrome" });
try {
  const page = await browser.newPage();
  page.setDefaultTimeout(12000);
  page.on("pageerror", console.error);
  await page.addInitScript(() => {
    window.isTauri = true;
    window.calls = [];
    const repositories = [];
    window.more = false;
    window.__TAURI_INTERNALS__ = {
      transformCallback: (f) => {
        queueMicrotask(() => f({ message: true, index: 0 }));
        return 1;
      },
      invoke: async (command, args) => {
        if (command === "requested_review") return null; if (command === "api") return { mode: "local", pending: [] };
        const b = args?.body;
        switch (b?.action) {
          case "account_list":
            return { accounts: [] };
          case "repo_list":
            return { repositories, spaces: [], watches: [] };
          case "repo_scan_start":
            return { job: 1 };
          case "repo_scan_poll":
            if (window.failAll) return { candidates: ["A", "B", "C", "D"], done: true };
            return !window.more
              ? { candidates: ["A", "B"] }
              : { candidates: ["A", "B", "C"], done: true };
          case "repo_import":
            window.calls.push([b.name, b.identity]);
            if (window.calls.length === 1 || window.failAll) throw Error("Indisponible");
            if (!window.omit) repositories.push({ ...b, id: window.calls.length, settings: {}, spaces: [] });
            return { id: window.calls.length };
          default:
            return { output: "" };
        }
      },
    };
  });
  await page.route("http://localhost/**", (route) => {
    const path =
      new URL(route.request().url()).pathname.slice(1) || "index.html";
    const asset = output.find((a) => a.fileName === path);
    return asset
      ? route.fulfill({
          body: asset.code ?? asset.source,
          contentType: path.endsWith("js")
            ? "application/javascript"
            : path.endsWith("css")
              ? "text/css"
              : "text/html",
        })
      : route.abort();
  });
  await page.goto("http://localhost/");
  const click = (name) =>
    page.getByRole("button", { name, exact: true }).click();
  await page.locator("button.add").click();
  await click("Importer");
  await click("Tout sélectionner");
  await page.evaluate(() => (window.more = true));
  await page.locator(".choice").nth(2).waitFor();
  await click("Importer (2)");
  await page.getByText("Import · 2/2 · 1 ajouté(s) · 0 déjà enregistré(s) · 1 échec(s)").waitFor();
  await page.locator(".choice strong").filter({ hasText: "Indisponible" }).waitFor();
  await click("Réessayer (1)");
  await page.getByText("Import · 1/1 · 1 ajouté", { exact: false }).waitFor();
  assert.deepEqual(
    await page.evaluate(() => window.calls),
    ["A", "B", "A"].map((n) => [n, "Personnel"]),
  );
  await page.reload();
  await page.evaluate(() => { window.failAll = true; });
  await page.locator("button.add").click();
  await click("Importer");
  await click("Tout sélectionner");
  await click("Importer (4)");
  await page.getByText("Import · 4/4 · 0 ajouté(s) · 0 déjà enregistré(s) · 4 échec(s)").waitFor();
  assert.equal(await page.locator(".choice strong").count(), 4);
  await page.evaluate(() => { window.failAll = false; window.omit = true; });
  await click("Réessayer (4)");
  await page.getByText("Dépôt absent du catalogue après import").first().waitFor();
} finally {
  await browser.close();
}
