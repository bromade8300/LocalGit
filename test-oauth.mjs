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
            return {accounts:[{login:'example',identity:'GitHub:11',provider:'GitHub'}]};
          case 'account_check': if(!window.saved)throw Error('HTTP 401');return {verified:true}
          case 'account_start': window.method=b.method;return {state:'pending',code:'TEST',uri:'https://github.com/login/device',flow:'test'}
          case 'account_poll': return {state:'ready',profile:{login:'example',identity:'GitHub:11',provider:'GitHub'}}
          case 'account_confirm': window.saved=b.expected;return {}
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
  const acct=page.locator('.tools button').last()
  await acct.click()
  await page.getByText('Identifiant refusé (401)').waitFor()
  await page.getByText('Reconnecter via OAuth').click()
  await page.getByText('TEST',{exact:true}).waitFor()
  assert.equal(await page.evaluate(()=>window.method),'oauth')
  await page.getByText('Enregistrer ce compte').click()
  await page.locator('dialog[open]').waitFor({state:'hidden'})
  assert.equal(await page.evaluate(()=>window.saved),'GitHub:11')
  await acct.click()
  await page.getByText('Connexion vérifiée').waitFor()
  console.log('OK 401, OAuth, identité et reconnexion')
} finally { await browser.close() }
