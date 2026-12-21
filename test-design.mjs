import { preview } from "vite";
import { chromium } from "playwright";
import { resolve } from "node:path";
import { pathToFileURL } from "node:url";
import { mkdirSync } from "node:fs";
import assert from "node:assert/strict";
const vite=await preview({preview:{host:"127.0.0.1",port:0}});
const browser=await chromium.launch({channel:"msedge"});
try{
mkdirSync('captures',{recursive:true})
const p=await browser.newPage({viewport:{width:1440,height:900}})
const errors=[]
p.on("pageerror",e=>errors.push(e.message))
p.setDefaultTimeout(4500)
await p.addInitScript(()=>{
 let channel
 window.isTauri=true
 window.__TAURI_INTERNALS__={
 transformCallback:cb=>{channel=cb;return 1},
 invoke:async(name,args)=>{
 if(name==='watch'){channel({index:0,message:true});return}
 if(name==='api')return {mode:'local',dark:false,pending:[{id:1,repo:1,operation:'push'}],git:'Git'}
 if(name==='requested_review')return null
 const b=args.body
 const names=['atlas-web','atlas-api','studio-mobile','docs-interne','design-system','client-ios','api-gateway','outils-build','agenda','atlas-docs','lib-ui','site-vitrine']
 const log=['feat: ajouter le champ','fix: stabiliser le tri','refactor: isoler les filtres','test: couvrir les listes','chore: mettre à jour Vite']
 const accounts=[{identity:'GitLab:1',provider:'GitLab',name:'Léa · Studio',initials:'Léa Martin',login:'lea'},{identity:'GitHub:2',provider:'GitHub',name:'Léa · Perso',login:'lea-perso'}]
 switch(b.action){
 case 'account_list':return {accounts}
 case 'repo_list':return {spaces:[],watches:[],repositories:names.map((name,i)=>({name,id:i+1,identity:accounts[i%3===2?1:0].identity,branch:i===0?'feat/search':i===2?'develop':'main',settings:{favorite:i===0||i===2},spaces:[],sync:{mode:'fetch',minutes:5}}))}
 case 'repo_summary':return {branch:'feat/search',ahead:2}
 case 'repo_changes':return {output:' M src/lib/search.ts\0 M src/components/SearchBar.tsx\0 M tests/search.test.ts\0 M src/locales/fr.json\0'}
 case 'repo_diff':return {output:'diff --git a/a b/a\n@@ -12,1 +12,1 @@\n-  return text.toLowerCase()\n+  return text.trim().toLowerCase()\n@@ -29,1 +29,2 @@\n-  return title.includes(query)\n+  const q = normalize(query)\n+  return normalize(title).includes(q)\n'}
 case 'repo_timeline':return {commits:log.map((subject,i)=>({subject,sha:['534d7df','532e990','f30fb41','5ef0202','52d1ea3'][i],time:Math.floor(Date.now()/1000)-(i?i*3600:720)}))}
 case 'repo_revision':return {output:b.file?'diff --git a/a b/a\n@@ -5,1 +5,1 @@\n-  return a.id - b.id\n+  return a.title.localeCompare(b.title) || a.id - b.id\n':'src/lib/sort.ts\0tests/sort.test.ts\0'}
 case 'repo_settings':return {id:b.id}
 default:throw Error(b.action)
 }
 }
 }
})
await p.goto(vite.resolvedUrls.local[0])
await p.locator('#tab1').click()
await p.locator('.revision').nth(1).click()
await p.locator('.tree button').first().focus()
await p.mouse.move(0,0)
await p.waitForTimeout(300)
await p.screenshot({path:'captures/bureau-mvp-history.png'})
await p.getByText('Côte à côte').click()
assert.equal(await p.locator('.split pre').count(),2)
await p.locator('.revision.active').click()
assert.equal(await p.locator('.tree').count(),0)
await p.locator('.revision.active').click()
assert.equal(await p.locator('.tree').count(),1)
await p.locator('.repoRow').nth(1).hover()
await p.locator('.repoRow').nth(1).locator('.pen').click()
await p.locator('#rename').fill('API Atlas')
await p.locator('#rename').press('Enter')
await p.getByText('API Atlas').waitFor()
await p.locator('#toggleRepos').click()
assert.equal(await p.locator('.grid.folded').count(),1)
assert.deepEqual(errors,[])
const ref=await browser.newPage({viewport:{width:1440,height:900}})
await ref.goto(pathToFileURL(resolve('design/Bureau.html')).href)
await ref.locator('#tab1').click()
await ref.locator('.revision').nth(1).click()
await ref.locator('.tree button').first().focus()
await ref.mouse.move(0,0)
await ref.waitForTimeout(300)
await ref.screenshot({path:'captures/bureau-reference-history.png'})
console.log("OK historique, sélection, volets, diff et captures 1440 × 900")
}finally{await browser.close();await vite.close()}
