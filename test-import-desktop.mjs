import { Client } from "@modelcontextprotocol/sdk/client/index.js";
import { StdioClientTransport } from "@modelcontextprotocol/sdk/client/stdio.js";
import {
  mkdtempSync,
  writeFileSync,
  rmSync,
  readFileSync,
  cpSync,
  realpathSync,
} from "node:fs";
import { spawn } from "node:child_process";
import { once } from "node:events";
import { tmpdir } from "node:os";
import { resolve } from "node:path";
import assert from "node:assert/strict";
const root = realpathSync.native(mkdtempSync(resolve(tmpdir(), "localgit-repos-")));
const outside = realpathSync.native(mkdtempSync(resolve(tmpdir(), "localgit-outside-")));
const env = { ...process.env, LOCALGIT_PROFILE: root, LOCALGIT_ROOT: root };
const exe = (n) => resolve("target/delivery/localgit-" + n + ".exe");
const client = new Client({ name: "localgit-test", version: "1" });
let service;
async function start() {
  service = spawn(exe("service"), ["--console"], {
    env,
    windowsHide: true,
    stdio: ["ignore", "pipe", "inherit"],
  });
  await once(service.stdout, "data", { signal: AbortSignal.timeout(6000) });
}
async function stop() {
  if (service?.exitCode === null && !service.signalCode) {
    const done = once(service, "exit");
    service.kill();
    await done;
  }
}
async function run(name, args = {}, fail = false) {
  const r = await client.callTool({ name, arguments: args });
  assert.equal(!!r.isError, fail, JSON.stringify(r.content));
  return r.structuredContent;
}
try {
  await start();
  const port = readFileSync(resolve(root, "session"), "utf8").split("\n")[0];
  assert.equal(
    (
      await fetch("http://127.0.0.1:" + port + "/v1/repositories", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: "{}",
      })
    ).status,
    401,
  );
  await client.connect(new StdioClientTransport({ command: exe("mcp"), env }));
  assert.ok((await client.listTools()).tools.some(t=>t.name==="repo_scan"));
await run("repo_create",{name:"Source",identity:"Personnel",branch:"main"})
for(let i=1;i<=4;i++)cpSync(resolve(root,"Source"),resolve(outside,"Projet "+i),{recursive:true})
await desktop(env,exe,run)
await stop()
await start()
assert.equal((await run("repo_list")).repositories.length,5)
console.log("OK persistance après redémarrage")
} finally {
  await client.close();
  await stop();
  rmSync(root, { recursive: true, force: true, maxRetries: 12,retryDelay:200 });
  rmSync(outside, { recursive: true, force: true, maxRetries: 12,retryDelay:200 });
}
import {chromium} from 'playwright'
import net from 'node:net'
import {setTimeout as delay} from 'node:timers/promises'
export async function desktop(env,exe,run,id,restart){
 const socket=net.createServer().listen(0,'127.0.0.1')
 await once(socket,'listening')
 const port=socket.address().port
 socket.close()
 const endpoint='http://127.0.0.1:'+port
 const app=spawn(exe('desktop'),[],{env:{...env,WEBVIEW2_USER_DATA_FOLDER:resolve(env.LOCALGIT_PROFILE,'webview'),WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS:'--remote-debugging-port='+port}})
 let browser,page
 try{
 for(let i=0;i<100;i++){
 try{if((await(await fetch(endpoint+'/json/list')).json()).some(x=>x.type==='page'))break}catch{}
 await delay(100)
 }
 browser=await chromium.connectOverCDP(endpoint)
 page=browser.contexts()[0].pages()[0]
 page.setDefaultTimeout(5000)
 let errors=[]
 page.on('pageerror',e=>errors.push(e.message))
 const click=t=>page.getByText(t,{exact:true}).first().click()
 await page.locator("button.add").click()
 await click("Importer")
 await page.locator(".pick input").fill(outside)
 await page.locator(".choice").nth(3).waitFor(); await click("Tout sélectionner")
 await click("Importer (4)")
 await page.getByText("Import · 4/4 · 4 ajouté",{exact:false}).waitFor()
 console.log(await page.locator("dialog[open]").innerText(),errors,await page.locator("#repos").innerText(),(await run("repo_list")).repositories.map(x=>x.name))
 await page.reload()
 await page.locator("#repos .repoRow").nth(4).waitFor();assert.deepEqual(errors,[])
 }finally{await browser?.close();app.kill();await delay(400)}
}
