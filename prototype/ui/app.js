'use strict'
// Prototype LocalGit : toutes les données sont simulées, aucune commande Git ni service n'est appelé.
const $=(s,r=document)=>r.querySelector(s)
const $$=(s,r=document)=>[...r.querySelectorAll(s)]
const esc=s=>String(s).replace(/[&<>"']/g,c=>({'&':'&amp;','<':'&lt;','>':'&gt;','"':'&quot;',"'":'&#39;'}[c]))
const wait=ms=>new Promise(r=>setTimeout(r,ms))
const hex7=()=>Array.from({length:7},()=>'0123456789abcdef'[Math.floor(Math.random()*16)]).join('')
const plural=(n,w)=>n+' '+w+(n>1?'s':'')

const P={
 atelier:'M4 5h16v11H4zM8 20h8M12 16v4',
 historique:'M3 12a9 9 0 1 0 3-6.7L3 8M3 3v5h5M12 7v5l3 2',
 depots:'M3 6h6l2 2h10v11H3z',
 validations:'M12 3l8 3v6c0 4.5-3.4 8-8 9-4.6-1-8-4.5-8-9V6zM9 12l2 2 4-4',
 comptes:'M12 12a4 4 0 1 0 0-8 4 4 0 0 0 0 8zM4 21a8 8 0 0 1 16 0',
 fetch:'M21 12a9 9 0 0 1-15 6.7L3 16M3 21v-5h5M3 12a9 9 0 0 1 15-6.7L21 8M21 3v5h-5',
 pull:'M12 4v13m-6-6 6 6 6-6M5 21h14',
 push:'M12 20V7m-6 6 6-6 6 6M5 3h14',
 branch:'M6 3v12M18 9a3 3 0 1 0 0-6 3 3 0 0 0 0 6zM6 21a3 3 0 1 0 0-6 3 3 0 0 0 0 6zM18 9a9 9 0 0 1-9 9',
 search:'M11 18a7 7 0 1 0 0-14 7 7 0 0 0 0 14zM21 21l-4.3-4.3',
 chev:'M6 9l6 6 6-6',
 check:'M5 12l5 5 9-10',
 plus:'M12 5v14M5 12h14',
 spin:'M21 12a9 9 0 1 1-9-9',
 commit:'M12 9a3 3 0 1 0 0 6 3 3 0 0 0 0-6zM3 12h6M15 12h6',
 arrow:'M5 12h14m-6-6 6 6-6 6',
 star:'M12 3l2.8 5.8 6.2.9-4.5 4.4 1 6.2L12 17.4l-5.5 2.9 1-6.2L3 9.7l6.2-.9z',
 key:'M15 7a4 4 0 1 1-3.9 5H3v3h3v3h3v-3h2.1A4 4 0 0 1 15 7z',
 lock:'M6 11h12v10H6zM8 11V7a4 4 0 0 1 8 0v4',
 sync:'M4 4v6h6M20 20v-6h-6M5.6 15A8 8 0 0 0 19 17M18.4 9A8 8 0 0 0 5 7',
 motion:'M4 12h4l3-7 4 14 3-7h2',
 info:'M12 8h.01M11 12h1v5h1M12 21a9 9 0 1 0 0-18 9 9 0 0 0 0 18z',
}
const svg=(d,c='')=>`<svg class="i ${c}" viewBox="0 0 24 24" aria-hidden="true"><path d="${d}"/></svg>`
const spinner=()=>svg(P.spin,'spin')

// ---------- Données simulées ----------
const FILES=[
 {path:'src/Bureau.svelte',st:'M',hunks:[
  {o:370,n:370,ctx:'<div class="tools">',lines:[' <div class="tools" inert={busy}>','- <b title={repo?.name}>{repo?label(repo):\'Dépôts\'}</b>','+ <RepoPill {repo} onclick={openSwitcher}/>','+ <Capsule {tabs} bind:current={tab}/>','+ <Avatar {account}/>',' {#if repo}<div class="branch">']},
  {o:395,n:397,ctx:'<div class="grid live">',lines:['-<div class="grid live" class:past={history}>','+<Atmosphere hue={tab}/>','+<div class="work" class:past={history}>','  <div class="rail">','  <button id="toggleRepos">']}]},
 {path:'src/bureau.css',st:'M',hunks:[
  {o:12,n:12,ctx:':root',lines:[' :root{','-  --bg:#17171c;--side:#1e1e25;','+  --bg:#080808;--glass:rgba(20,20,26,.72);','+  --blur:24px;--radius:22px;','+  --ease:cubic-bezier(.2,.8,.2,1);','   --line:#2c2c36;',' }']}]},
 {path:'service/src/review.rs',st:'M',hunks:[
  {o:88,n:88,ctx:'fn decide(',lines:['     let digest = request.digest()?;','-    if digest != expected { return Err(Stale) }','+    if digest != expected {','+        return Err(Error::Stale(request.id));','+    }','     store.approve(request.id)?;']}]},
 {path:'src/motion.css',st:'A',hunks:[
  {o:0,n:1,ctx:'',lines:['+@keyframes enter{','+  from{opacity:0;transform:translateY(10px)}','+}','+.enter{animation:enter 200ms var(--ease) both}','+@media (prefers-reduced-motion:reduce){.enter{animation:none}}']}]},
 {path:'design/mvp/Revue.html',st:'D',hunks:[
  {o:1,n:0,ctx:'',lines:['-<!doctype html>','-<title>Revue</title>','-<link rel="stylesheet" href="style.css">','-<main id="revue"></main>']}]},
]
const REPOS=[
 {name:'LocalGit',branch:'test/localgit',acct:'GitHub',mod:5,ahead:2,behind:0,conf:0,state:'OK',fav:true},
 {name:'portfolio',branch:'main',acct:'GitHub',mod:0,ahead:0,behind:3,conf:0,state:'OK',fav:true},
 {name:'api-factures',branch:'feat/export-pdf',acct:'GitLab',mod:2,ahead:1,behind:0,conf:0,state:'OK',fav:false},
 {name:'mobile-budget',branch:'develop',acct:'GitHub',mod:3,ahead:0,behind:1,conf:2,state:'Conflit',fav:false},
 {name:'notes-perso',branch:'main',acct:'Local',mod:1,ahead:4,behind:0,conf:0,state:'OK',fav:false},
 {name:'outils-maison',branch:'main',acct:'Local',mod:0,ahead:0,behind:0,conf:0,state:'OK',fav:false},
 {name:'scripts-ps',branch:'main',acct:'GitLab',mod:4,ahead:0,behind:0,conf:0,state:'OK',fav:false},
 {name:'docs-equipe',branch:'main',acct:'GitLab',mod:0,ahead:0,behind:0,conf:0,state:'Indisponible',fav:false},
]
const BRANCHES=['main','test/localgit','feat/refonte-ui','fix/oauth-reconnexion','chore/deps']
const SUBJECTS=['fix: corriger le calcul des blocs sélectionnés','feat: ajouter le filtre par auteur','refactor: extraire le client REST','docs: compléter la procédure d’installation','perf: limiter les relectures du catalogue']
let hid=0
const clone=f=>({...f,hunks:f.hunks.map(h=>({...h,id:'h'+(++hid),lines:[...h.lines]}))})

function makeRepo(r){
 if(r.name==='LocalGit')return{
  name:r.name,branch:r.branch,files:FILES.map(clone),
  ahead:[
   {sha:'093ec2b',subject:'fix: vérifier la connexion GitHub et permettre la reconnexion OAuth',add:86,del:21,when:'il y a 42 min',files:['src/Bureau.svelte','desktop/src/main.rs','service/src/accounts.rs']},
   {sha:'026a73a',subject:'feat: initialiser LocalGit avec le bureau Windows, le service et la validation des push via MCP',add:62,del:16,when:'il y a 2 h',files:['service/src/main.rs','mcp/src/main.rs','src/App.svelte','README.md']}],
  pushed:[
   {sha:'b71d0e4',subject:'test: couvrir l’import groupé de dépôts',add:118,del:4,when:'Hier · 18:12',day:'Hier',files:['test-import.mjs']},
   {sha:'5c2f9a1',subject:'feat: scanner progressif des dépôts détectés',add:74,del:31,when:'Hier · 15:40',day:'Hier',files:['src/Bureau.svelte','service/src/scan.rs']},
   {sha:'e09ab37',subject:'fix: ignorer les worktrees pendant le scan',add:9,del:2,when:'Hier · 11:05',day:'Hier',files:['service/src/scan.rs']},
   {sha:'1aa64c8',subject:'chore: profil Cargo delivery',add:6,del:0,when:'14 déc. · 13:40',day:'14 décembre',files:['Cargo.toml','build.cmd']}],
 }
 const files=FILES.slice(0,Math.min(r.mod,FILES.length)).map(clone)
 return{name:r.name,branch:r.branch,files,
  ahead:Array.from({length:r.ahead},(_,i)=>({sha:hex7(),subject:SUBJECTS[i%SUBJECTS.length],add:12+i*9,del:3+i,when:'il y a '+(i+1)+' h',files:['src/index.ts']})),
  pushed:SUBJECTS.slice(0,3).map((s,i)=>({sha:hex7(),subject:s,add:20+i*7,del:i*3,when:'Hier · '+(10+i*2)+':15',day:'Hier',files:['README.md']}))}
}

const S={
 tab:'atelier',repos:{},cur:'LocalGit',sel:0,picked:new Set(),split:false,
 kind:'feat',scope:'',desc:'',body:'',breaking:false,committing:false,
 busy:{},disp:{ahead:0,add:0,del:0},open:null,hq:'',dq:'',df:'Tous',
 requests:[{id:4,repo:'LocalGit',by:'Codex',when:'il y a 3 min'}],nextReq:5,
 reduce:false,autoFetch:true,
 accounts:[{id:'gh',prov:'GitHub',login:'compte-perso',email:'perso@exemple.fr',status:'Non vérifié'},{id:'gl',prov:'GitLab',login:'compte-travail',email:'travail@exemple.fr',status:'Non vérifié'}],
}
const R=()=>S.repos[S.cur]||(S.repos[S.cur]=makeRepo(REPOS.find(r=>r.name===S.cur)))
const totals=()=>{const a=R().ahead;return{ahead:a.length,add:a.reduce((s,c)=>s+c.add,0),del:a.reduce((s,c)=>s+c.del,0)}}
const reduced=()=>S.reduce||matchMedia('(prefers-reduced-motion: reduce)').matches

// ---------- Navigation ----------
const NAV=[['atelier','Atelier'],['historique','Historique'],['depots','Dépôts'],['validations','Validations'],['comptes','Comptes']]
function buildNav(){
 const cap=$('#capsule')
 cap.insertAdjacentHTML('beforeend',NAV.map(([id,l])=>`<button class="nav-item${id===S.tab?' on':''}" data-act="tab" data-id="${id}"${id===S.tab?' aria-current="page"':''}>${svg(P[id])}<span>${l}</span>${id==='validations'?'<span class="badge" id="navBadge"></span>':''}</button>`).join(''))
 $('#repoIco').innerHTML=svg(P.branch)
 $('#repoChev').innerHTML=svg(P.chev,'chev')
 $('#meBtn').innerHTML=svg(P.comptes)
 document.body.classList.add('no-anim');moveInd()
 requestAnimationFrame(()=>requestAnimationFrame(()=>document.body.classList.remove('no-anim')))
}
function moveInd(){
 const b=$('.nav-item.on'),ind=$('.ind');if(!b)return
 ind.style.width=b.offsetWidth+'px'
 ind.style.transform=`translateX(${b.offsetLeft}px)`
}
function updateBadge(){
 const b=$('#navBadge'),n=S.requests.length
 b.hidden=!n;b.textContent=n
 b.parentElement.setAttribute('aria-label','Validations'+(n?', '+n+' en attente':''))
}
function setTab(id){
 if(id===S.tab)return
 S.tab=id
 $$('.nav-item').forEach(b=>{const on=b.dataset.id===id;b.classList.toggle('on',on);on?b.setAttribute('aria-current','page'):b.removeAttribute('aria-current')})
 $$('.layer').forEach(l=>l.classList.toggle('on',l.dataset.hue===id))
 moveInd();renderView();scrollTo({top:0,behavior:reduced()?'auto':'smooth'})
}

// ---------- Métriques animées ----------
const raf={}
function tween(key,to){
 cancelAnimationFrame(raf[key])
 const from=S.disp[key],set=v=>{S.disp[key]=v;$$(`[data-metric=${key}]`).forEach(e=>e.textContent=v)}
 if(reduced()||from===to){set(to);return}
 const t0=performance.now(),d=450
 const step=t=>{const p=Math.min(1,(t-t0)/d),e=1-Math.pow(1-p,3);set(Math.round(from+(to-from)*e));if(p<1)raf[key]=requestAnimationFrame(step)}
 raf[key]=requestAnimationFrame(step)
 // Garantit la valeur exacte même si l'animation est suspendue (fenêtre masquée).
 clearTimeout(raf[key+'T']);raf[key+'T']=setTimeout(()=>{if(S.disp[key]!==to){cancelAnimationFrame(raf[key]);set(to)}},d+120)
}
function updateHero(){
 const t=totals()
 tween('ahead',t.ahead);tween('add',t.add);tween('del',t.del)
 const u=$('#aheadUnit');if(u)u.textContent=t.ahead>1?'commits':'commit'
 const fc=$('#filesMeta');if(fc)fc.textContent=plural(R().files.length,'fichier')+' modifié'+(R().files.length>1?'s':'')
 const pb=$('#pushBadge');if(pb){pb.hidden=!t.ahead;pb.textContent=t.ahead}
}

// ---------- Vues ----------
function renderView(){
 const v=$('#view')
 v.innerHTML=({atelier:vAtelier,historique:vHistorique,depots:vDepots,validations:vValidations,comptes:vComptes})[S.tab]()
 v.firstElementChild?.classList.add('enter')
 if(S.tab==='atelier'){renderFiles();renderDiff();renderCommit();updateHero()}
 if(S.tab==='historique')renderHistory()
 if(S.tab==='depots')renderTable()
}
function header(){
 $('#repoName').textContent=S.cur
 $('#branchName').textContent=R().branch
}

const ACTIONS=[['fetch','Fetch'],['pull','Pull'],['push','Push'],['branch','Branche']]
function qa(id,l){
 const busy=S.busy[id]
 return `<button class="qa" data-act="qa" data-id="${id}" ${busy?'disabled aria-busy="true"':''}><span class="c">${busy?spinner():svg(P[id])}${id==='push'?'<span class="badge" id="pushBadge" hidden></span>':''}</span>${l}</button>`
}
function vAtelier(){
 const t=totals()
 return `<div>
 <section class="hero" aria-live="off">
  <p class="label">À pousser vers origin/<span id="heroBranch">${esc(R().branch)}</span></p>
  <p class="value num"><span data-metric="ahead">${S.disp.ahead}</span> <span class="unit" id="aheadUnit">${t.ahead>1?'commits':'commit'}</span></p>
  <p class="meta"><span class="plus num">+<span data-metric="add">${S.disp.add}</span></span>&nbsp; <span class="minus num">−<span data-metric="del">${S.disp.del}</span></span> lignes · <span id="filesMeta"></span> · fetch il y a 4 min</p>
 </section>
 <div class="actions" role="group" aria-label="Synchronisation" id="actions">${ACTIONS.map(a=>qa(...a)).join('')}</div>
 <div class="work">
  <section class="card files" aria-labelledby="fh"><div class="card-h"><h2 id="fh">Modifications</h2><small class="num" id="fileCount"></small></div><div id="fileList"></div></section>
  <section class="diff" id="diff" aria-label="Différences"></section>
  <section class="card commit" id="commit" aria-labelledby="ch"></section>
 </div></div>`
}
function renderFiles(){
 const r=R(),el=$('#fileList');if(!el)return
 $('#fileCount').textContent=r.files.length
 el.innerHTML=r.files.length?r.files.map((f,i)=>{
  const n=f.path.split('/').pop(),dir=f.path.slice(0,f.path.length-n.length)
  return `<button class="row${i===S.sel?' on':''}" data-act="file" data-i="${i}" aria-pressed="${i===S.sel}"><span class="av ${f.st}" aria-label="${{M:'Modifié',A:'Ajouté',D:'Supprimé'}[f.st]}">${f.st}</span><span class="stack"><b>${esc(n)}</b><small>${esc(dir||'/')}</small></span><span class="trail num">${plural(f.hunks.length,'bloc')}</span></button>`
 }).join(''):`<p class="empty">Arbre de travail propre.</p>`
}
function rowsOf(h){
 let a=h.o,b=h.n;return h.lines.map(l=>{const s=l[0],t=l.slice(1);return s==='+'?{s,t,o:'',n:b++}:s==='-'?{s,t,o:a++,n:''}:{s:' ',t,o:a++,n:b++}})
}
function pairs(u){
 const out=[];let i=0
 while(i<u.length){
  if(u[i].s===' '){out.push([u[i],u[i]]);i++;continue}
  const d=[],a=[];while(i<u.length&&u[i].s==='-')d.push(u[i++]);while(i<u.length&&u[i].s==='+')a.push(u[i++])
  for(let k=0;k<Math.max(d.length,a.length);k++)out.push([d[k]||null,a[k]||null])
 }
 return out
}
const cls=s=>s==='+'?'add':s==='-'?'del':'ctx'
const sign=s=>s==='+'?'+':s==='-'?'−':''
const line=(r,num)=>r?`<div class="ln ${cls(r.s)}"><span class="no">${num}</span><span class="sg">${sign(r.s)}</span><span>${esc(r.t)}</span></div>`:`<div class="ln void"><span class="no"></span><span></span><span> </span></div>`
function hunkHead(h){
 const old=h.lines.filter(l=>l[0]!=='+').length,nw=h.lines.filter(l=>l[0]!=='-').length
 return `@@ -${h.o},${old} +${h.n},${nw} @@ ${h.ctx}`
}
function renderDiff(){
 const el=$('#diff');if(!el)return
 const f=R().files[S.sel]
 if(!f){el.innerHTML=`<p class="empty">Aucune modification à afficher.</p>`;return}
 const all=f.hunks.every(h=>S.picked.has(h.id))
 el.innerHTML=`<div class="diff-h"><b class="grow mono">${esc(f.path)}</b>
  <button class="ghost" data-act="pickall">${all?'Tout désélectionner':'Tout sélectionner'}</button>
  <div class="seg${S.split?' r':''}" role="group" aria-label="Affichage du diff"><span class="thumb" aria-hidden="true"></span><button data-act="split" data-v="0" aria-pressed="${!S.split}">Unifié</button><button data-act="split" data-v="1" aria-pressed="${S.split}">Côte à côte</button></div></div>
  <div id="diffBody"></div>`
 renderDiffBody()
}
function renderDiffBody(){
 const f=R().files[S.sel],el=$('#diffBody');if(!f||!el)return
 el.innerHTML=f.hunks.map(h=>{
  const on=S.picked.has(h.id),u=rowsOf(h)
  const body=S.split
   ?`<div class="split"><div class="code">${pairs(u).map(p=>line(p[0],p[0]?.o??'')).join('')}</div><div class="code">${pairs(u).map(p=>line(p[1],p[1]?.n??'')).join('')}</div></div>`
   :`<div class="code">${u.map(r=>line(r,r.s==='+'?r.n:r.o)).join('')}</div>`
  return `<div class="hunk-h"><code class="mono">${esc(hunkHead(h))}</code><button class="pick${on?' on':''}" data-act="hunk" data-id="${h.id}" aria-pressed="${on}">${on?svg(P.check)+'Bloc sélectionné':'Sélectionner ce bloc'}</button></div>${body}`
 }).join('')
 el.classList.remove('fade');void el.offsetWidth;el.classList.add('fade')
}
const KINDS=['feat','fix','docs','style','refactor','perf','test','chore']
const title=()=>S.kind+(S.scope.trim()?'('+S.scope.trim()+')':'')+(S.breaking?'!':'')+': '+(S.desc.trim()||'…')
const canCommit=()=>!S.committing&&S.desc.trim()&&S.picked.size>0
function renderCommit(){
 const el=$('#commit');if(!el)return
 el.innerHTML=`<div class="card-h"><h2 id="ch">Commit</h2><span class="grow"></span><small class="num" id="pickInfo"></small></div>
 <div class="kinds" role="group" aria-label="Type de commit">${KINDS.map(k=>`<button class="chip${k===S.kind?' on':''}" data-act="kind" data-k="${k}" aria-pressed="${k===S.kind}">${k}</button>`).join('')}</div>
 <div class="two"><label class="field">Portée<input class="inp" data-model="scope" value="${esc(S.scope)}" placeholder="ui"></label>
 <label class="field">Description<input class="inp" data-model="desc" value="${esc(S.desc)}" placeholder="Décrire le changement"></label></div>
 <label class="field">Corps (facultatif)<input class="inp" data-model="body" value="${esc(S.body)}"></label>
 <div class="tick"><button class="sw" role="switch" data-act="breaking" aria-checked="${S.breaking}" aria-label="Rupture de compatibilité"></button>Rupture de compatibilité</div>
 <div class="preview" id="preview" aria-live="polite"></div>
 <button class="primary" id="commitBtn" data-act="commit"></button>
 <p class="info">Le commit s’exécute immédiatement, sans validation. Seuls les push attendent votre accord.</p>`
 updateCommit()
}
function updateCommit(){
 const p=$('#preview');if(!p)return
 p.textContent=title()
 $('#pickInfo').textContent=plural(S.picked.size,'bloc')+' sélectionné'+(S.picked.size>1?'s':'')
 const b=$('#commitBtn')
 b.disabled=!canCommit()
 b.innerHTML=S.committing?spinner()+'Création du commit…':svg(P.commit)+'Créer le commit'
 b.setAttribute('aria-busy',S.committing)
}

async function doCommit(){
 if(!canCommit())return
 S.committing=true;updateCommit()
 await wait(700)
 const r=R();let add=0,del=0;const paths=[]
 r.files.forEach(f=>{f.hunks=f.hunks.filter(h=>{if(!S.picked.has(h.id))return true;h.lines.forEach(l=>{if(l[0]==='+')add++;if(l[0]==='-')del++});if(!paths.includes(f.path))paths.push(f.path);return false})})
 r.files=r.files.filter(f=>f.hunks.length)
 const sha=hex7(),subject=title()
 r.ahead.unshift({sha,subject,add,del,when:'à l’instant',files:paths})
 S.picked.clear();S.desc='';S.scope='';S.body='';S.breaking=false;S.committing=false
 S.sel=Math.max(0,Math.min(S.sel,r.files.length-1))
 renderFiles();renderDiff();renderCommit();updateHero()
 toast('Commit '+sha+' créé')
}

async function quick(id){
 if(id==='push')return startPush()
 if(id==='branch')return openSwitch('branch')
 S.busy[id]=true;refreshActions()
 await wait(900)
 S.busy[id]=false;refreshActions()
 toast(id==='fetch'?'Fetch terminé · origin à jour':'Pull terminé · déjà à jour')
}
function refreshActions(){const a=$('#actions');if(a){a.innerHTML=ACTIONS.map(x=>qa(...x)).join('');updateHero()}}

// ---------- Push et validations ----------
function startPush(){
 if(!R().ahead.length)return toast('Rien à pousser')
 let q=S.requests.find(x=>x.repo===S.cur)
 if(!q){q={id:S.nextReq++,repo:S.cur,by:'Vous',when:'à l’instant'};S.requests.push(q);updateBadge()}
 openPush(q)
}
function openPush(q){
 if(q.repo!==S.cur){S.cur=q.repo;S.sel=0;S.picked.clear();header();if(S.tab==='atelier')renderView()}
 const r=R()
 openSheet(`<div class="sheet-h"><span class="dot-ico" style="width:48px;height:48px;background:rgba(124,108,255,.3)">${svg(P.push)}</span><div><h2>Vérifier le push</h2><small>${esc(r.name)} · GitHub</small></div><span class="tag">En attente · #${q.id}</span></div>
 <div class="route"><div><small>Branche locale</small><b>${svg(P.branch)}${esc(r.branch)}</b></div>${svg(P.arrow)}<div><small>origin</small><b>${svg(P.branch)}${esc(r.branch)}</b><span class="new">Nouvelle branche distante</span></div></div>
 <div class="group-t" style="margin-top:0"><span>${plural(r.ahead.length,'commit')} à envoyer</span><span class="num"><span class="plus">+${totals().add}</span> <span class="minus">−${totals().del}</span></span></div>
 <div class="card" style="background:rgba(255,255,255,.04)">${r.ahead.map(c=>`<div class="row" style="cursor:default"><span class="av">${svg(P.commit)}</span><span class="stack wrap"><b>${esc(c.subject)}</b><small>${esc(c.when)}</small></span><span class="sha">${c.sha}</span></div>`).join('')}</div>
 <div class="sheet-f"><button class="ghost" style="height:50px;padding:0 18px" data-act="close">Fermer</button><button class="danger-t" data-act="refuse" data-id="${q.id}">Refuser</button><button class="primary" id="approveBtn" data-act="approve" data-id="${q.id}">${svg(P.check)}Autoriser le push</button></div>`,'Vérifier le push')
}
async function approve(id){
 const b=$('#approveBtn');if(!b||b.disabled)return
 b.disabled=true;b.setAttribute('aria-busy','true');b.innerHTML=spinner()+'Vérification et envoi…'
 $$('.sheet-f button').forEach(x=>x.disabled=true)
 await wait(1200)
 const r=R();r.pushed=[...r.ahead.map(c=>({...c,day:'Aujourd’hui',when:'Aujourd’hui · à l’instant'})),...r.pushed];r.ahead=[]
 S.requests=S.requests.filter(x=>x.id!==id);updateBadge()
 closeSheet();toast('Push terminé')
 if(S.tab==='atelier')updateHero();else renderView()
}
function refuse(id){
 S.requests=S.requests.filter(x=>x.id!==id);updateBadge()
 closeSheet();toast('Demande #'+id+' refusée','err')
 if(S.tab==='validations')renderView()
}
function vValidations(){
 const n=S.requests.length
 return `<div class="narrow"><section class="hero"><p class="label">Demandes en attente</p><p class="value num">${n}</p><p class="meta">${n?'Chaque push exige votre accord explicite.':'Tout est validé.'}</p></section>
 <div class="group-t"><span>Push à examiner</span><span class="num">${n}</span></div>
 <div class="card">${n?S.requests.map(q=>{const r=S.repos[q.repo]||(S.repos[q.repo]=makeRepo(REPOS.find(x=>x.name===q.repo)));return `<div class="row" style="cursor:default"><span class="av" style="background:rgba(124,108,255,.25)">${svg(P.push)}</span><span class="stack wrap"><b>#${q.id} · push · ${esc(q.repo)}</b><small>${esc(r.branch)} → origin · ${plural(r.ahead.length,'commit')} · demandé par ${esc(q.by)} ${esc(q.when)}</small></span><button class="pick" data-act="review" data-id="${q.id}">Examiner</button></div>`}).join(''):`<p class="empty">Aucune demande en attente.</p>`}</div>
 <div class="card note">${svg(P.info)}<span>Les commits et opérations locales s’exécutent immédiatement. Un changement de contenu après la demande l’invalide : une nouvelle validation sera alors requise.</span></div></div>`
}

// ---------- Historique ----------
function vHistorique(){
 return `<div class="narrow"><section class="hero"><p class="label">${esc(S.cur)} · ${esc(R().branch)}</p><p class="value num">${R().ahead.length+R().pushed.length}</p><p class="meta">commits récents</p></section>
 <div class="searchbar"><label class="search">${svg(P.search)}<input id="hq" data-model="hq" value="${esc(S.hq)}" placeholder="Rechercher un message ou une empreinte" aria-label="Rechercher dans l’historique"></label></div>
 <div id="histList"></div></div>`
}
function renderHistory(){
 const r=R(),q=S.hq.toLowerCase(),m=c=>!q||c.subject.toLowerCase().includes(q)||c.sha.includes(q)
 const groups=[['Non poussés',r.ahead.filter(m)]]
 for(const c of r.pushed.filter(m)){let g=groups.find(x=>x[0]===c.day);if(!g)groups.push(g=[c.day,[]]);g[1].push(c)}
 const html=groups.filter(g=>g[1].length).map(([t,list])=>`<div class="group-t"><span>${esc(t)}</span><span class="num">${plural(list.length,'commit')}</span></div><div class="card">${list.map(c=>{const o=S.open===c.sha;return `<button class="row${o?' open-row':''}" data-act="expand" data-sha="${c.sha}" aria-expanded="${o}"><span class="av">${esc(c.subject.split(/[:(!]/)[0].slice(0,4))}</span><span class="stack wrap"><b>${esc(c.subject)}</b><small><span class="mono">${c.sha}</span> · ${esc(c.when)}</small></span><span class="trail num"><span class="plus">+${c.add}</span> <span class="minus">−${c.del}</span></span>${svg(P.chev,'chev')}</button><div class="exp${o?' open':''}" ${o?'':'inert'}><div><ul>${c.files.map(p=>`<li>${esc(p)}</li>`).join('')}</ul></div></div>`}).join('')}</div>`).join('')
 $('#histList').innerHTML=html||`<p class="empty">Aucun commit ne correspond.</p>`
}
function toggleExpand(sha){
 const prev=S.open;S.open=prev===sha?null:sha
 $$('#histList [data-act=expand]').forEach(b=>{const o=b.dataset.sha===S.open;b.classList.toggle('open-row',o);b.setAttribute('aria-expanded',o);const e=b.nextElementSibling;e.classList.toggle('open',o);e.inert=!o})
}

// ---------- Dépôts ----------
const liveRepo=r=>{const s=S.repos[r.name];return s?{...r,branch:s.branch,mod:s.files.length,ahead:s.ahead.length}:r}
function vDepots(){
 const all=REPOS.map(liveRepo)
 return `<div><section class="hero"><p class="label">Catalogue local</p><p class="value num">${all.length} <span class="unit">dépôts</span></p><p class="meta">${all.filter(r=>r.ahead).length} à pousser · ${all.filter(r=>r.behind).length} à récupérer · ${all.filter(r=>r.conf).length} en conflit</p></section>
 <div class="searchbar"><label class="search">${svg(P.search)}<input data-model="dq" value="${esc(S.dq)}" placeholder="Nom, branche ou compte" aria-label="Filtrer les dépôts"></label>
 <div class="kinds" role="group" aria-label="Filtre" style="padding:0">${['Tous','À pousser','Favoris'].map(f=>`<button class="chip${f===S.df?' on':''}" data-act="df" data-f="${f}" aria-pressed="${f===S.df}">${f}</button>`).join('')}</div></div>
 <div class="card tbl" style="margin-top:14px"><table><thead><tr><th></th><th>Projet</th><th>Branche</th><th>Compte</th><th class="n">Modifiés</th><th class="n">Conflits</th><th class="n">À pousser</th><th class="n">À récupérer</th><th>État</th></tr></thead><tbody id="repoRows"></tbody></table></div></div>`
}
function renderTable(){
 const q=S.dq.toLowerCase()
 const list=REPOS.map(liveRepo).filter(r=>[r.name,r.branch,r.acct].join(' ').toLowerCase().includes(q)&&(S.df==='Tous'||(S.df==='Favoris'?r.fav:r.ahead>0)))
 $('#repoRows').innerHTML=list.length?list.map(r=>`<tr><td><button class="star" data-act="fav" data-n="${esc(r.name)}" aria-pressed="${r.fav}" aria-label="Favori ${esc(r.name)}">${svg(P.star)}</button></td>
 <td><button class="link" data-act="openrepo" data-n="${esc(r.name)}">${esc(r.name)}${r.name===S.cur?' <span class="tag" style="margin:0">ouvert</span>':''}</button></td>
 <td class="mono" style="font-size:13px">${esc(r.branch)}</td><td>${esc(r.acct)}</td><td class="n">${r.mod||'—'}</td><td class="n ${r.conf?'st-warn':''}">${r.conf||'—'}</td><td class="n">${r.ahead||'—'}</td><td class="n">${r.behind||'—'}</td>
 <td class="${r.state==='OK'?'st-ok':r.state==='Conflit'?'st-warn':'st-off'}">${r.state==='OK'?'● À jour':r.state==='Conflit'?'▲ Conflit':'○ Indisponible'}</td></tr>`).join(''):`<tr><td colspan="9" class="empty">Aucun dépôt ne correspond.</td></tr>`
}
function openRepo(name){
 if(name!==S.cur){S.cur=name;S.sel=0;S.picked.clear();S.open=null;header()}
 if(S.tab==='atelier'){renderView()}else setTab('atelier')
 toast(name+' ouvert')
}

// ---------- Comptes ----------
function vComptes(){
 return `<div class="narrow"><section class="hero"><p class="label">Identités et préférences</p><p class="value num">${S.accounts.length} <span class="unit">comptes</span></p><p class="meta">Jetons stockés dans le Gestionnaire d’identifiants Windows</p></section>
 <div class="group-t"><span>Comptes connectés</span></div>
 <div class="card" id="acctList">${S.accounts.map(acctRow).join('')}</div>
 <div class="group-t"><span>Préférences</span></div>
 <div class="card">
  <div class="row" style="cursor:default"><span class="av">${svg(P.sync)}</span><span class="stack"><b>Fetch automatique</b><small>Toutes les 5 minutes</small></span><button class="sw" role="switch" data-act="pref" data-k="autoFetch" aria-checked="${S.autoFetch}" aria-label="Fetch automatique"></button></div>
  <div class="row" style="cursor:default"><span class="av">${svg(P.motion)}</span><span class="stack"><b>Réduire les animations</b><small>Supprime translations, échelles et compteurs</small></span><button class="sw" role="switch" data-act="pref" data-k="reduce" aria-checked="${S.reduce}" aria-label="Réduire les animations"></button></div>
 </div>
 <div class="group-t"><span>Sécurité · ${esc(S.cur)}</span></div>
 <div class="card">
  <div class="row" style="cursor:default"><span class="av">${svg(P.lock)}</span><span class="stack"><b>Branches protégées</b><small>Aucune écriture destructive sans demande explicite</small></span><span class="trail mono">main, master</span></div>
  <div class="row" style="cursor:default"><span class="av">${svg(P.key)}</span><span class="stack"><b>Clé SSH</b><small>Ed25519 · SHA256:q3Vb…7kP</small></span><span class="trail">Associée</span></div>
 </div></div>`
}
function acctRow(a){
 const cl=a.status==='Connexion vérifiée'?'st-ok':a.status.includes('401')?'st-warn':''
 return `<div class="row" style="cursor:default" data-acct="${a.id}"><span class="av">${a.prov==='GitHub'?'GH':'GL'}</span><span class="stack"><b>${esc(a.login)} · ${a.prov}</b><small>${esc(a.email)} · <span class="${cl}">${esc(a.status)}</span></small></span><button class="pick" data-act="verify" data-id="${a.id}" ${a.status==='Vérification…'?'disabled':''}>${a.status==='Vérification…'?spinner()+'Vérification':'Vérifier'}</button></div>`
}
async function verify(id){
 const a=S.accounts.find(x=>x.id===id)
 a.status='Vérification…';redrawAcct(a)
 await wait(900)
 a.status=a.prov==='GitHub'?'Connexion vérifiée':'Identifiant refusé (401)';redrawAcct(a)
 if(a.prov!=='GitHub')toast('GitLab : jeton refusé, reconnexion nécessaire','err')
}
function redrawAcct(a){const e=$(`[data-acct=${a.id}]`);if(e)e.outerHTML=acctRow(a)}

// ---------- Sélecteur dépôt / branche ----------
let switchMode='repo',lastFocus=null
function openSwitch(mode){
 switchMode=mode
 openSheet(`<div class="sheet-h"><span class="dot-ico" style="width:48px;height:48px">${svg(mode==='repo'?P.depots:P.branch)}</span><div><h2>${mode==='repo'?'Changer de dépôt':'Changer de branche'}</h2><small>${mode==='repo'?REPOS.length+' dépôts enregistrés':esc(S.cur)+' · branche actuelle '+esc(R().branch)}</small></div></div>
 <label class="search" style="width:100%">${svg(P.search)}<input id="swq" placeholder="Rechercher…" aria-label="Rechercher" autocomplete="off"></label>
 <div class="card" style="margin-top:12px;background:rgba(255,255,255,.04)" id="swList"></div>
 ${mode==='branch'?'<p class="info" style="padding:10px 4px 0">Le changement de branche est une écriture locale : il s’exécute immédiatement.</p>':''}`,mode==='repo'?'Changer de dépôt':'Changer de branche')
 renderSwitch('')
 $('#swq').focus()
}
function renderSwitch(q){
 q=q.toLowerCase()
 const items=switchMode==='repo'?REPOS.map(liveRepo).filter(r=>(r.name+' '+r.branch).toLowerCase().includes(q)).map(r=>({v:r.name,t:r.name,s:r.branch+' · '+r.acct,on:r.name===S.cur}))
  :BRANCHES.filter(b=>b.includes(q)).map(b=>({v:b,t:b,s:['main','master'].includes(b)?'Protégée':'Locale',on:b===R().branch}))
 $('#swList').innerHTML=items.length?items.map(i=>`<button class="row${i.on?' on':''}" data-act="swpick" data-v="${esc(i.v)}" aria-pressed="${i.on}"><span class="av">${svg(switchMode==='repo'?P.depots:P.branch)}</span><span class="stack"><b>${esc(i.t)}</b><small>${esc(i.s)}</small></span>${i.on?svg(P.check):''}</button>`).join(''):`<p class="empty">Aucun résultat.</p>`
}
function swPick(v){
 closeSheet()
 if(switchMode==='repo')return openRepo(v)
 if(v===R().branch)return
 R().branch=v;header()
 const hb=$('#heroBranch');if(hb)hb.textContent=v
 toast('Basculé sur '+v)
}

// ---------- Sheet ----------
function openSheet(html,label){
 $('#sheetRoot').innerHTML=''
 lastFocus=document.activeElement
 $('#sheetRoot').innerHTML=`<div class="overlay" role="dialog" aria-modal="true" aria-label="${esc(label)}"><button class="backdrop" data-act="close" tabindex="-1" aria-label="Fermer"></button><div class="panel">${html}</div></div>`
 $('#view').inert=true;$('#top').inert=true
 $('.panel button:not([disabled])')?.focus()
}
function closeSheet(){
 const o=$('.overlay');if(!o||o.classList.contains('out'))return
 const done=()=>{$('#sheetRoot').innerHTML='';$('#view').inert=false;$('#top').inert=false;lastFocus?.isConnected&&lastFocus.focus()}
 if(reduced())return done()
 o.classList.add('out');setTimeout(done,230)
}

// ---------- Toast ----------
let toastTimer
function toast(text,kind=''){
 const t=$('#toast');clearTimeout(toastTimer)
 t.innerHTML=`<span class="${kind}">${kind?svg(P.info):svg(P.check)}${esc(text)}</span>`
 toastTimer=setTimeout(()=>t.innerHTML='',2600)
}

// ---------- Événements ----------
document.addEventListener('click',e=>{
 const b=e.target.closest('[data-act]');if(!b||b.disabled)return
 const d=b.dataset
 switch(d.act){
  case 'tab':return setTab(d.id)
  case 'qa':return quick(d.id)
  case 'file':{
   const i=+d.i;if(i===S.sel)return
   S.sel=i;$$('#fileList .row').forEach((r,k)=>{r.classList.toggle('on',k===i);r.setAttribute('aria-pressed',k===i)})
   return renderDiff()}
  case 'hunk':{
   S.picked.has(d.id)?S.picked.delete(d.id):S.picked.add(d.id)
   const on=S.picked.has(d.id);b.classList.toggle('on',on);b.setAttribute('aria-pressed',on);b.innerHTML=on?svg(P.check)+'Bloc sélectionné':'Sélectionner ce bloc'
   const f=R().files[S.sel];$('[data-act=pickall]').textContent=f.hunks.every(h=>S.picked.has(h.id))?'Tout désélectionner':'Tout sélectionner'
   return updateCommit()}
  case 'pickall':{
   const f=R().files[S.sel],all=f.hunks.every(h=>S.picked.has(h.id))
   f.hunks.forEach(h=>all?S.picked.delete(h.id):S.picked.add(h.id))
   $$('#diffBody .pick').forEach(p=>{const on=S.picked.has(p.dataset.id);p.classList.toggle('on',on);p.setAttribute('aria-pressed',on);p.innerHTML=on?svg(P.check)+'Bloc sélectionné':'Sélectionner ce bloc'})
   b.textContent=all?'Tout sélectionner':'Tout désélectionner'
   return updateCommit()}
  case 'split':{
   const v=d.v==='1';if(v===S.split)return
   S.split=v;const seg=b.parentElement;seg.classList.toggle('r',v);$$('button',seg).forEach(x=>x.setAttribute('aria-pressed',(x.dataset.v==='1')===v))
   return renderDiffBody()}
  case 'kind':S.kind=d.k;$$('[data-act=kind]').forEach(x=>{const on=x.dataset.k===d.k;x.classList.toggle('on',on);x.setAttribute('aria-pressed',on)});return updateCommit()
  case 'breaking':S.breaking=!S.breaking;b.setAttribute('aria-checked',S.breaking);return updateCommit()
  case 'commit':return doCommit()
  case 'switch':return openSwitch(d.mode)
  case 'swpick':return swPick(d.v)
  case 'close':return closeSheet()
  case 'approve':return approve(+d.id)
  case 'refuse':return refuse(+d.id)
  case 'review':return openPush(S.requests.find(x=>x.id===+d.id))
  case 'expand':return toggleExpand(d.sha)
  case 'df':S.df=d.f;$$('[data-act=df]').forEach(x=>{const on=x.dataset.f===d.f;x.classList.toggle('on',on);x.setAttribute('aria-pressed',on)});return renderTable()
  case 'fav':{const r=REPOS.find(x=>x.name===d.n);r.fav=!r.fav;b.setAttribute('aria-pressed',r.fav);if(S.df==='Favoris')renderTable();return}
  case 'openrepo':return openRepo(d.n)
  case 'verify':return verify(d.id)
  case 'pref':{
   S[d.k]=!S[d.k];b.setAttribute('aria-checked',S[d.k])
   if(d.k==='reduce')document.documentElement.classList.toggle('reduce',S.reduce)
   return toast(d.k==='reduce'?(S.reduce?'Animations réduites':'Animations rétablies'):(S.autoFetch?'Fetch automatique activé':'Fetch automatique désactivé'))}
 }
})
document.addEventListener('input',e=>{
 const k=e.target.dataset?.model
 if(k){S[k]=e.target.value;if(['scope','desc','body'].includes(k))updateCommit();if(k==='hq')renderHistory();if(k==='dq')renderTable()}
 if(e.target.id==='swq')renderSwitch(e.target.value)
})
document.addEventListener('keydown',e=>{
 if(e.key==='Escape'&&$('.overlay'))return closeSheet()
 if(e.key==='Enter'&&e.target.id==='swq'){$('#swList .row')?.click()}
 if(e.key==='Enter'&&e.target.dataset?.model==='desc')doCommit()
})
addEventListener('resize',moveInd)
document.fonts?.ready.then(moveInd)

buildNav();header();updateBadge();renderView()
