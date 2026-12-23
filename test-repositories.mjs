import { Client } from "@modelcontextprotocol/sdk/client/index.js";
import { StdioClientTransport } from "@modelcontextprotocol/sdk/client/stdio.js";
import {
  mkdtempSync,
  mkdirSync,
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
  const a = { name: "Projet A", identity: "perso" };
  assert.deepEqual((await run("account_list")).accounts,[]);
  await run("remote_list",{identity:"inconnu"},true);
  await run("repo_clone",{name:"Refus",identity:"inconnu",project:"a/b"},true);
  await run("repo_create", { ...a, name: "../test" }, true);
  const { id } = await run("repo_create", { ...a, branch: "trunk" });
  await run("repo_create", a, true);
  assert.equal((await run("repo_import", a)).id, id);
  await run("repo_import", { ...a, identity: "pro" }, true);
  await run("repo_create", { name: "B", identity: "pro" });
  writeFileSync(resolve(root, a.name, "essai.txt"), "test");
  await stop();
  await start();
  assert.deepEqual(
    (await run("repo_list")).repositories.map((x) => x.identity),
    ["pro", "perso"],
  );
  cpSync(resolve(root, "B"), resolve(root, "groupe", "copie"), {
    recursive: true,
  });
  assert.deepEqual((await run("repo_scan")).candidates, ["groupe\\copie"]);
  await run("repo_import", { name: "groupe/copie", identity: "pro" });
  assert.deepEqual((await run("repo_scan")).candidates, []);
  cpSync(resolve(root, "B"), resolve(outside, "lot", "externe"), { recursive: true });
  const ext = resolve(outside, "lot", "externe");
  assert.deepEqual((await run("repo_scan", { folder: outside })).candidates, [ext]);
  assert.deepEqual((await run("repo_scan", { folder: "groupe" })).candidates, []);
  const desk = async (action, body) => {
    const port = readFileSync(resolve(root, "session"), "utf8").split("\n");
    const r = await fetch("http://127.0.0.1:" + port[0] + "/v1/repositories", {
      method: "POST",
      headers: { "Content-Type": "application/json", Authorization: port[1] },
      body: JSON.stringify({ action, ...body }),
    });
    return r.json();
  };
  const { job } = await desk("repo_scan_start", { folder: outside });
  let poll;
  for (let i = 0; i < 50 && !(poll = await desk("repo_scan_poll", { job })).done; i++)
    await new Promise((r) => setTimeout(r, 100));
  assert.deepEqual(poll.candidates, [ext]);
  await run("repo_import", { name: ext, identity: "pro" });
  assert.deepEqual((await run("repo_scan", { folder: outside })).candidates, []);
  assert.ok((await run("repo_list")).repositories.some((r) => r.name === ext));
  const refusedPR = await client.callTool({name:"repo_pr_create",arguments:{id,source:"feature/test",target:"trunk",title:"Test",body:"Description",draft:true}});
  assert.equal(refusedPR.isError,true);
  assert.match(refusedPR.content[0].text,/destination/i);
  const status = await run("repo_status", { id });
  assert.match(status.output, /branch.head trunk/);
  assert.equal((await run("repo_summary",{id})).ahead,null);
  assert.equal((await run("repo_summary",{id})).modified,1);
  await run("repo_blame",{id,file:"../bad"},true);
  await run("repo_compare",{id,from:"--help",to:"1234567"},true);
  await run("repo_settings",{id,tags:"red,blue",spaces:"A",favorite:true});
  const project=async()=> (await run("repo_list")).repositories.find(r=>r.id===id);
  await run("space_save",{name:"A",mode:"pull",tag:"red"});
  await run("space_save",{name:"B",mode:"fetch",identity:"perso",minutes:12});
  await run("space_save",{name:"C",mode:"fetch",tag:"blue",minutes:9});
  assert.deepEqual((await project()).spaces,["A","B","C"]);
  assert.deepEqual((await project()).sync,{mode:"fetch",minutes:12});
  await run("space_save",{name:"A",mode:"manual"});
  assert.equal((await project()).sync.mode,"manual");
  await run("repo_settings",{id,mode:"pull"});
  await stop();await start();
  assert.equal((await project()).sync.mode,"pull");
  assert.equal((await project()).settings.favorite,true);
  await run("repo_settings",{id,mode:"inherit"});
  await run("repo_settings",{id,label:"Mon projet"});
  assert.equal((await project()).settings.label,"Mon projet");
  await run("repo_settings",{id,label:""});
  assert.equal((await project()).settings.label,undefined);
  await run("repo_settings",{id,label:"x".repeat(129)},true);
  assert.equal((await project()).sync.mode,"manual");
  assert.match(status.output, /\? essai.txt/);
  assert.deepEqual((await run('repo_timeline',{id})).commits,[])
  await run("repo_fetch",{id},true)
  await run("repo_pull",{id},true)
  await run("request_operation",{id,operation:"push"},true)
  await run("request_operation",{id,operation:"reset",target:"--help"},true)
  await run("watch_save",{folder:"groupe",mode:"automatic"})
  cpSync(resolve(root,"B"),resolve(root,"groupe","test"),{recursive:true})
  await stop();await start()
  for(let i=0;i<30 && (await run('repo_list')).repositories.length<5;i++)await new Promise(r=>setTimeout(r,100))
  assert.equal((await run('repo_list')).repositories.length,5)
  await run("watch_save",{folder:"groupe",mode:"off"})
  for (const name of ["repo_history", "repo_branches", "repo_diff"])
    assert.equal((await run(name, { id })).output, "");
  await run("repo_status", { id: 999 }, true);
  await run("repo_status", { id, action: "repo_create" }, true);
  await run("decide",{id:1,approve:false},true);
  if(process.argv.includes("--desktop"))await (await import("./test-bureau.mjs")).desktop(env,exe,run,id,async()=>{await stop();await start()});
  const dir=resolve(outside,"existing")
  mkdirSync(dir)
  writeFileSync(resolve(dir,"original.txt"),"preserved")
  writeFileSync(resolve(dir,"second.bin"),Buffer.from([0,255,1]))
  const init={name:dir,identity:"perso",branch:"test/localgit"}
  const fresh=await run("repo_init",init)
  assert.equal(readFileSync(resolve(dir,"original.txt"),"utf8"),"preserved")
  await run("repo_init",init,true)
  mkdirSync(resolve(dir,"nested"))
  await run("repo_init",{...init,name:resolve(dir,"nested")},true)
  await run("repo_bind",{id:fresh.id,project:"example/localgit"},true)
  await run("repo_bind",{id:fresh.id,project:"example/localgit",private:false},true)
  await run("repo_stage_all",{id:fresh.id})
  const ctx=await run("repo_context",{path:dir})
  assert.deepEqual(ctx.staged.sort(),["original.txt","second.bin"])
  assert.equal(ctx.branch,init.branch)
  if(process.argv.includes("--desktop")){
    const done=await run("request_operation",{id:fresh.id,operation:"commit",message:"feat: initial"})
    assert.equal(done.state,"completed")
    assert.equal((await run("repo_timeline",{id:fresh.id})).commits.length,1)
    const repo = {id:fresh.id}
    const list = async () => (await run("repo_stash_list",repo)).stashes
    const stash = async (operation, options={}, fail=false) => {
      const result=await run("request_operation",{...repo,operation,...options},fail)
      if(!fail) assert.equal((await run("request_status",{id:result.id})).state,"completed")
    }
    const original=resolve(dir,"original.txt")
    writeFileSync(original,"modified")
    await run("repo_stage_all",repo)
    writeFileSync(resolve(dir,"new.txt"),"untracked")
    await stash("stash_push",{message:"essai",include_untracked:true})
    assert.equal(readFileSync(original,"utf8"),"preserved")
    const [{sha:target}]=await list()
    assert.match((await run("repo_stash_show",{...repo,target})).diff,/untracked/)
    await stash("stash_drop",{target:"--all"},true)
    await stash("stash_apply",{target,restore_index:true})
    assert.deepEqual((await run("repo_context",{path:dir})).staged,["original.txt"])
    await stash("stash_pop",{target},true)
    assert.equal((await list())[0].sha,target)
    await stash("stash_drop",{target})
    await stash("stash_push")
    await stash("stash_pop",{target:(await list())[0].sha})
    assert.equal(readFileSync(original,"utf8"),"modified")
    assert.deepEqual(await list(),[])
  }
  console.log("OK MCP catalogue, isolation, redémarrage, initialisation, indexation et refus");
} finally {
  await client.close();
  await stop();
  rmSync(root, { recursive: true, force: true, maxRetries: 12,retryDelay:200 });
  rmSync(outside, { recursive: true, force: true, maxRetries: 12,retryDelay:200 });
}
