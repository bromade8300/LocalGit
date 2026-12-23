<script lang="ts">
 import PushReview from './PushReview.svelte'
 import {onMount,untrack} from 'svelte'
 import {invoke} from '@tauri-apps/api/core'
 let {pending,status='',themeBusy=false,theme=()=>{}}:{pending:any[],status?:string,themeBusy?:boolean,theme?:()=>void}=$props()
 let repos=$state<any[]>([]),repo=$state<any>(),summary=$state<any>({}),changes=$state<string[]>([]),spaces=$state<any[]>([])
 let q=$state(''),filter=$state('Tous'),space=$state(''),busy=$state(false),error=$state(''),info=$state('')
 let selected=$state(''),diff=$state(''),split=$state(false),staged=$state(false),words=$state(false),blocks=$state<number[]>([])
 let history=$state(false),log=$state(''),query=$state(''),author=$state(''),offset=$state(0),from=$state(''),to=$state(''),fileHistory=$state(false)
 let kind=$state('feat'),scope=$state(''),description=$state(''),body=$state(''),breaking=$state(false)
 let title=$derived(kind+(scope?'('+scope+')':'')+(breaking?'!':'')+': '+description)
 let dlg:HTMLDialogElement, panel=$state(''),form=$state<any>({}),view=$state<any>(),candidates=$state<string[]>([])
 let timeline=$state<any[]>([]),rev=$state<any>(),paths=$state<string[]>([]),pastFile=$state(''),pastDiff=$state(''),folded=$state(false)
 let openSha=$state(''),shown=$state(10)
 let sidebar=$state(0),filesWidth=$state(0),drag=$state(''),gridEl:HTMLDivElement,filesEl:HTMLDivElement
 function resize(e:PointerEvent){
   if(drag==='sidebar')sidebar=Math.min(440,Math.max(200,e.clientX-gridEl.getBoundingClientRect().left))
   if(drag==='files')filesWidth=Math.max(220,Math.min(460,e.clientX-filesEl.getBoundingClientRect().left))
 }
 // Navigation : une destination courante, un indicateur mesuré qui glisse entre les boutons.
 let dlgOpen=$state(false)
 const destinations:[string,string,string][]=[
   ['atelier','Atelier','M4 5h16v11H4zM8 20h8M12 16v4'],
   ['depots','Dépôts','M3 6h6l2 2h10v11H3z'],
   ['validations','Validations','M12 3l8 3v6c0 4.5-3.4 8-8 9-4.6-1-8-4.5-8-9V6zM9 12l2 2 4-4'],
   ['comptes','Comptes','M12 12a4 4 0 1 0 0-8 4 4 0 0 0 0 8zM4 21a8 8 0 0 1 16 0']]
 const panelHue:Record<string,string>={'Dépôts':'depots','Espaces':'depots','Surveillance':'depots','Ajouter':'depots','Demandes':'validations','Validation':'validations','Compte':'comptes','Connexion':'comptes','Changer le compte':'comptes','Destination':'comptes','Clé SSH':'comptes','Préférences':'comptes','Protections':'comptes'}
 let current=$derived(dlgOpen&&panelHue[panel]?panelHue[panel]:'atelier')
 let hue=$derived(current==='atelier'&&history?'historique':current)
 let navEls:Record<string,HTMLButtonElement>={},indicator=$state({x:0,w:0}),measured=$state(false)
 function measure(){const b=navEls[current];if(b)indicator={x:b.offsetLeft,w:b.offsetWidth}}
 $effect(()=>{current;pending.length;measure();if(!measured)requestAnimationFrame(()=>requestAnimationFrame(()=>measured=true))})
 function go(id:string){
   if(id==='atelier'){if(dlg.open)dlg.close()}
   else if(id==='depots')task(dashboard)
   else if(id==='validations')show('Demandes')
   else showAccounts()
 }
 // Valeurs de synthèse : interpolation courte, valeur exacte garantie à la fin.
 const reduced=()=>matchMedia('(prefers-reduced-motion: reduce)').matches
 let shownAhead=$state(0),tweenFrame=0,tweenTimer:any
 $effect(()=>{
   const to=Number(summary.ahead)||0,from=untrack(()=>shownAhead)
   cancelAnimationFrame(tweenFrame);clearTimeout(tweenTimer)
   if(reduced()||from===to){shownAhead=to;return}
   const t0=performance.now()
   const step=(t:number)=>{const p=Math.min(1,(t-t0)/420);shownAhead=Math.round(from+(to-from)*(1-Math.pow(1-p,3)));if(p<1)tweenFrame=requestAnimationFrame(step)}
   tweenFrame=requestAnimationFrame(step)
   tweenTimer=setTimeout(()=>{cancelAnimationFrame(tweenFrame);shownAhead=to},540)
 })
 function age(time:number){
   const m=Math.max(0,Math.floor((Date.now()/1000-time)/60))
   return m<60?m+' min':m<1440?Math.floor(m/60)+' h':Math.floor(m/1440)+' j'
 }
 async function choose(c:any,file=''){
   rev=c;log='';pastDiff=''
   if(!file){
     openSha=c.sha;shown=10
     const res=await api('repo_revision',{id:repo.id,from:c.sha})
     paths=res.output.split('\0').filter(Boolean)
   }
   pastFile=file||paths[0]||''
   pastPictures=[]
   if(pastFile){const result=await api('repo_revision',{id:repo.id,from:c.sha,file:pastFile});pastDiff=result.output;pastPictures=result.images||[]}
 }
 function rows(h:string){
   const [header,...lines]=h.split('\n')
   const pos=header.match(/-(\d+)(?:,\d+)? \+(\d+)/)
   let a=Number(pos?.[1]||1),b=Number(pos?.[2]||1)
   if(lines.at(-1)==='')lines.pop()
   return lines.map(line=>{
     const old=line.startsWith('+')?'':a++,next=line.startsWith('-')?'':b++
     return {line,old,next}
   })
 }
 let rootDir=$state('')
async function pick(key:string,folder=true,relative=true){
  const p:string|null=await invoke('browse',{folder,start:rootDir||null})
  if(!p)return
  const r=rootDir.replace(/[\\/]+$/,'')
  if(relative&&r&&p.toLowerCase().startsWith(r.toLowerCase()+'\\'))form[key]=p.slice(r.length).replace(/^[\\/]+/,'')
  else form[key]=p
  if(key==='name')rescan()
}
let importedPaths=new Set<string>()
let scanTimer:any,scanned:string|null=null,scanVersion=0,scanning=$state(false)
// Scan progressif : le service parcourt en fond, l'interface relève les découvertes au fil de l'eau.
async function startScan(folder:string){
  const version=++scanVersion
  importedPaths.clear();checked=[];report=null
  scanned=folder;candidates=[];scanning=true
  try{
    const {job,root}=await api('repo_scan_start',{folder});if(root)rootDir=root
    while(version===scanVersion&&panel==='Ajouter'){
      const s=await api('repo_scan_poll',{job})
      if(version!==scanVersion)return
      candidates=s.candidates.filter((p:string)=>!importedPaths.has(p))
      if(s.done){scanning=false;if(s.error)error=s.error;return}
      await new Promise(r=>setTimeout(r,250))
    }
  }catch(e){if(version===scanVersion){scanning=false;error=String(e)}}
}
function rescan(){
  clearTimeout(scanTimer)
  scanTimer=setTimeout(()=>{
    const folder=(form.name||'').trim()
    if(busy||form.action!=='repo_import'||folder===scanned||candidates.includes(folder))return
    error='';startScan(folder)
  },400)
}
let recents=$state<number[]>(JSON.parse(localStorage.getItem('recent')||'[]'))
 let accounts=$state<any[]>([]),projects=$state<any[]>([]),provider=$state('GitHub'),method=$state('oauth'),page=$state(1)
 let account=$derived(accounts.find(a=>a.identity===repo?.identity))
 let watches=$state<any[]>([]),overview=$state<any[]>([]),sorting=$state('name'),desc=$state(false),search=$state('')
 const columns:Record<string,string>={name:'Projet',branch:'Branche',identity:'Compte',modified:'Modifiés',conflicts:'Conflits',ahead:'À pousser',behind:'À récupérer',stash:'Stash',updated:'Actualisation',detail:'État'}
 let enabled=$state<string[]>(JSON.parse(localStorage.getItem('columns')||'null')||Object.keys(columns))
 let sorted=$derived([...overview].filter(r=>[r.name,r.settings.label,r.identity,r.branch,r.settings.tags].join(' ').toLowerCase().includes(search.toLowerCase())).sort((a,b)=>(desc?-1:1)*String(a[sorting]??'').localeCompare(String(b[sorting]??''),'fr',{numeric:true})))
 async function dashboard(){
   show('Dépôts')
   const data=await api('repo_list')
   repos=data.repositories;watches=data.watches;spaces=data.spaces;if(data.root)rootDir=data.root
   overview=await Promise.all(repos.map(async r=>{
     try{
       const s=await api('repo_summary',{id:r.id})
       return {...r,...s,updated:r.updated?new Date(r.updated*1000).toLocaleString('fr-FR'):'—',...(r.detail!=='OK'?{ahead:null,behind:null}:{})}
     }catch{return {...r,detail:'Indisponible'}}
   }))
 }
 let authorLabel=$derived(account?.name||repo?.identity||'Compte')
 const providerOf=(r:any)=>accounts.find(a=>a.identity===r.identity)?.provider||r.identity||'À associer'
 let avatar=$derived((account?.initials||authorLabel).split(' ').filter((s:string)=>/\p{L}/u.test(s)).map((s:string)=>s[0]).join('').slice(0,2).toUpperCase())
 let advanced=$state(false)
 const label=(r:any)=>r?.settings?.label||r?.name||''
 let renaming=$state<number|null>(null),newName=$state('')
 async function rename(r:any){
   const value=newName.trim()
   renaming=null
   if(value===label(r))return
   const next=value&&value!==r.name?value:null
   await api('repo_settings',{id:r.id,label:next})
   r.settings={...r.settings,label:next||undefined}
 }
 function startRename(r:any){renaming=r.id;newName=label(r);requestAnimationFrame(()=>{const e=document.getElementById('rename') as HTMLInputElement|null;e?.focus();e?.select()})}
 let menu=$state(false),branchQuery=$state(''),refs=$state<string[]>([])
 async function toggleBranches(){
   if(menu){menu=false;return}
   const data=await api('repo_branches',{id:repo.id})
   refs=data.output.split('\n').map((s:string)=>s.slice(2).trim()).filter((s:string)=>s&&!s.startsWith('origin/'))
   branchQuery='';menu=true
   requestAnimationFrame(()=>document.getElementById('branchFilter')?.focus())
 }
 function closeBranches(e:PointerEvent){if(!(e.target as Element)?.closest('.branch'))menu=false}
 let pictures=$state<(string|null)[]>([]),pastPictures=$state<(string|null)[]>([])
 const keywords=/^(const|let|var|function|return|if|else|use|pub|struct|class|async|await|fn|def|from|import|export|true|false|null|new|for|in|match|void|public|private|static|int|bool)$/
 async function fillBranches(items:any[]){
   for(const r of items){
     if(items!==repos)return
     if(!r.branch)try{r.branch=(await api('repo_summary',{id:r.id})).branch}catch{r.branch='—'}
   }
 }
 function settings(){show('Préférences',{mode:'inherit',minutes:5,...repo.settings,action:'repo_settings',id:repo.id})}
 let login=$state<any>(null),timer:any=0
 function stopLogin(){clearTimeout(timer);if(login?.flow&&login.state!=='done')api('account_cancel',{flow:login.flow}).catch(()=>{})}
 let checks=$state<Record<string,string>>({})
 let generation=0
 async function checkAccount(identity:string,request:number){
   checks[identity]='Vérification…'
   try{
     const result=await api('account_check',{identity})
     if(request===generation)checks[identity]=result.verified?'Connexion vérifiée':'Non vérifié'
   }catch(e){
     if(request===generation)checks[identity]=String(e).includes('401')?'Identifiant refusé (401)':String(e)
   }
 }
 function showAccounts(){
   show('Compte',{action:'author',identity:repo?.identity})
   const request=++generation
   for(const a of accounts)void checkAccount(a.identity,request)
 }
 async function reconnect(a:any){
   connect()
   login.provider=a.provider
   login.expected=a.identity
   login.expectedLogin=a.login
   login.method='oauth'
   await startLogin()
 }
 function connect(){
   stopLogin()
   login={state:'choose',provider,method,token:'',client:'',error:''}
   show('Connexion')
 }
 async function startLogin(){
   login.error=''
   const data=await api('account_start',{provider:login.provider,method:login.method,token:login.token,client_id:login.client})
   login.token=''
   if(data.state==='client_missing'){login.state='client';return}
   login={...login,...data}
   if(data.state==='pending'){await invoke('open_url',{url:data.uri}).catch(()=>{});poll()}
 }
 function poll(){
   timer=setTimeout(async()=>{
     if(!login||login.state!=='pending'||!dlg.open)return
     try{const data=await api('account_poll',{flow:login.flow});login={...login,...data};if(data.state==='pending')poll()}
     catch(e){login={...login,state:'error',error:String(e)}}
   },2000)
 }
 async function confirmLogin(){
   if(login.expected&&login.profile.identity!==login.expected)throw Error('Reconnecter '+login.expectedLogin+' avec le bon compte.')
   await api('account_confirm',{flow:login.flow,expected:login.expected})
   login={...login,state:'done'}
   accounts=(await api('account_list')).accounts
   info='Compte '+login.profile.login+(login.expected?' reconnecté':' ajouté')
   dlg.close();login=null
 }
 async function loadProjects(more=false){
   if(!more){page=1;projects=[]}
   const data=await api('remote_list',{identity:form.identity,page})
   projects=[...projects,...data.projects];page++
 }
 async function sync(op:string){
   if(op==='push')return request({operation:'push'})
   await api('repo_'+op,{id:repo.id});await catalog()
 }
 let visible=$derived(repos.filter(r=>(r.name+' '+(r.settings.label||'')+' '+r.identity+' '+(r.settings.tags||'')).toLowerCase().includes(q.toLowerCase())&&(!space||r.spaces.includes(space))&&(filter==='Tous'||(filter==='Favoris'?r.settings.favorite:recents.includes(r.id)))).sort((a,b)=>filter==='Récents'?recents.indexOf(a.id)-recents.indexOf(b.id):0))
 let hunks=$derived(diff.split('\n@@ ').slice(1))
 const api=(action:string,data:any={})=>invoke<any>('repository',{body:{action,...data}})
 async function task(f:()=>Promise<any>){
   if(busy)return
   error='';info='';busy=true
   try{await f()}catch(e){error=String(e)}finally{busy=false}
 }
 function show(s:string,data:any={}){panel=s;form=data;error='';if(!dlg.open)dlg.showModal();dlgOpen=true}
 async function catalog(id=repo?.id,confirmed?:any){
   accounts=(await api('account_list')).accounts
   const data=confirmed??await api('repo_list')
   repos=data.repositories;spaces=data.spaces;watches=data.watches;if(data.root)rootDir=data.root
   const current=repos.find(r=>r.id===id)||repos[0]
   if(current)await open(current)
   void fillBranches(repos)
 }
 async function open(r:any){
   if(repo?.id!==r.id){selected='';history=false;log='';description='';body='';scope='';query='';author='';from='';to='';staged=false;words=false;fileHistory=false}
   repo=r;summary={};diff='';changes=[];blocks=[]
   recents=[r.id,...recents.filter(n=>n!==r.id)].slice(0,20)
   localStorage.setItem('recent',JSON.stringify(recents))
   summary=await api('repo_summary',{id:r.id})
   r.branch=summary.branch
   changes=(await api('repo_changes',{id:r.id})).output.split('\0').filter(Boolean)
   await select(changes.find(s=>s.slice(3)===selected)||changes[0]||'')
   if(history)await logs()
 }
 async function select(s:string){
   selected=s.slice(3);staged=!!s&&s[0]!=='?'&&s[0]!==' ';blocks=[]
   await readDiff()
 }
 async function readDiff(){
   diff='';blocks=[];pictures=[]
   if(!selected)return
   const result=await api('repo_diff',{id:repo.id,file:selected,staged,words})
   diff=result.output;pictures=result.images||[]
 }
 async function logs(more=false){
   history=true
   const start=more?offset:0
   const data=await api('repo_timeline',{id:repo.id,query,author,offset:start,file:fileHistory?selected:''})
   timeline=[...(more?timeline:[]),...data.commits];offset=start+100
   if(!more){rev=null;log='';if(timeline.length)await choose(timeline[0])}
 }
 async function add(){
   projects=[]
   show('Ajouter',{identity:repo?.identity||'Personnel',name:'',branch:'main',action:'repo_create'})
   scanned=null;candidates=[];scanVersion++;scanning=false;importedPaths.clear();checked=[];report=null;clearTimeout(scanTimer)
 }
 let checked=$state<string[]>([])
 let report=$state<{total:number,added:number,skipped:number,errors:Record<string,string>}|null>(null)
 let batch=$derived(form.action==='repo_import' && checked.length>0)
 async function importChecked(){
   const paths=[...checked]
   const identity=form.identity
   clearTimeout(scanTimer)

   const {repositories}=await api('repo_list')
   const known=new Set(repositories.map((r:any)=>r.name.toLowerCase()))
   const ids=new Set(repositories.map((r:any)=>r.id))
   report={total:paths.length,added:0,skipped:0,errors:Object.create(null)}
   const pending=new Map<string,number>()
   const fail=(name:string,e:unknown)=>{
     report!.errors=Object.assign(Object.create(null),report!.errors,{[name]:String(e)})
   }
   for(const name of paths){
     try{
       if(known.has(name.toLowerCase())){report.skipped++;continue}
       const {id}=await api('repo_import',{name,identity})
       if(!Number.isSafeInteger(id))throw Error("Identifiant absent après import")
       pending.set(name,id)
     }catch(e){fail(name,e)}
   }
   let data
   try{data=await api('repo_list')}
   catch(e){for(const name of pending.keys())fail(name,e);throw e}
   const saved=new Set(data.repositories.map((r:any)=>r.id))
   let first
   for(const [name,id] of pending){
     if(!saved.has(id)){fail(name,"Dépôt absent du catalogue après import");continue}
     first??=id
     if(ids.has(id))report.skipped++
     else {ids.add(id);report.added++}
   }
   const done=new Set(paths.filter(p=>!Object.hasOwn(report!.errors,p)))
   for(const p of done)importedPaths.add(p)
   candidates=candidates.filter(p=>!done.has(p))
   checked=paths.filter(p=>!done.has(p))
   if(done.size){q='';space='';filter='Tous';form.name=''}
   await catalog(first,data)
 }
 async function save(){
   if(batch)return importChecked()
   if(panel==='Clé SSH'&&!form.fingerprint){
     const key=await api('ssh_key',form)
     form={...key,action:'ssh_key',generate:false,confirm:true,upload:false}
     return
   }
   if(panel==='Compte'&&account){dlg.close();return}
   if(form.action==='repo_settings')form.label=form.label?.trim()||null
   const data=await api(form.action,form)
   dlg.close();await catalog(data.id||repo?.id)
 }
 let loadingReview=$state<number|null>(null)
 async function review(id:number){
   loadingReview=id
   try{
     view=await api('review',{id})
     show('Validation')
   }finally{loadingReview=null}
 }
 async function request(data:any){
   const result=await api('request_operation',{id:repo.id,...data})
   if(result.state==='pending')return review(result.id)
   if(result.state!=='completed')throw Error('Opération non terminée')
   if(dlg.open)dlg.close()
   if(data.operation==='commit'){body='';description=''}
   await catalog(repo.id)
   info='Opération terminée'
 }
 async function commit(){
   await request({operation:'commit',message:title+(body?'\n\n'+body:''),file:staged?'':selected,blocks:staged?'':[...blocks].sort((a,b)=>a-b).join(',')})
 }
 let pushing=$state(false)
 async function decide(approve:boolean){
   pushing=approve && view.view.request.operation==='push'
   try{await submitDecision(approve)}finally{pushing=false}
 }
 async function submitDecision(approve:boolean){
   const result=await api('decide',{id:view.id,digest:view.digest,approve}).catch(async e=>{
     const status=await api('request_status',{id:view.id}).catch(()=>null)
     view.failure=status?.state==='failed'?'Échec du push':status?.state==='invalidated'?'Demande périmée':'Décision à vérifier'
     throw Error(status?.reason||String(e))
   })
   dlg.close();info=result.state==='completed'?'Opération terminée':'Demande refusée'
   if(pushing){
     info='Push terminé'
     if(repo?.id===view.view.repo){
       const current=repo
       void api('repo_summary',{id:current.id}).then(data=>{
         if(repo===current)summary=data
       }).catch(()=>{if(repo===current)info='Push terminé · Actualisation impossible'})
     }
   }else if(approve)await catalog()
 }
 async function branches(){
   const result=await api('repo_branches',{id:repo.id})
   show('Branches',{branches:result.output,operation:'create',target:''})
 }
 async function branchAction(){
   if(form.operation==='create'){await api('repo_branch_create',{id:repo.id,branch:form.target});dlg.close();await catalog()}
   else await request({operation:form.operation,target:form.target,plan:form.plan||''})
 }
 function keys(e:KeyboardEvent){
   if(dlg.open)return
   if(menu&&e.key==='Escape'){menu=false;document.getElementById('branchTrigger')?.focus();return}
   if(menu&&['Enter','ArrowDown','ArrowUp'].includes(e.key)){
     e.preventDefault()
     const items=Array.from(document.querySelectorAll<HTMLButtonElement>('#branchMenu button:not(:disabled)'))
     const pos=items.indexOf(document.activeElement as HTMLButtonElement)
     if(e.key==='Enter')items[Math.max(pos,0)]?.click()
     else items[(pos+(e.key==='ArrowDown'?1:items.length-1))%items.length]?.focus()
     return
   }
   if(e.key==='F5'){e.preventDefault();task(()=>catalog())}
   if(e.ctrlKey&&e.key==='k'){e.preventDefault();document.getElementById('q')?.focus()}
   if(e.ctrlKey&&e.key==='f'&&history){e.preventDefault();advanced=!advanced}
 }
 onMount(()=>{task(async()=>{await catalog();const id=await invoke<number|null>('requested_review');if(id)await review(id)})})
</script>
<svelte:window onkeydown={keys} onpointerdown={closeBranches} onpointermove={resize} onpointerup={()=>drag=''} onpointercancel={()=>drag=''} onresize={measure}/>
{#snippet icon(d:string)}
<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path {d}/></svg>
{/snippet}
{#snippet branch()}{@render icon('M6 3a3 3 0 1 0 .1 0M6 9v6m0 0a3 3 0 1 0 .1 0M18 3a3 3 0 1 0 .1 0M18 9q0 5-12 5')}{/snippet}
<div class="atm" data-hue={hue} aria-hidden="true">{#each ['atelier','historique','depots','validations','comptes'] as id}<div class="layer" class:on={hue===id} data-layer={id}></div>{/each}</div>
<div class="tools" inert={busy}>
 <div class="lead">
 <span class="logo" aria-hidden="true">{@render branch()}</span>
 <div class="repoPill">
 <b title={repo?.name}>{repo?label(repo):'LocalGit'}</b>
 {#if repo}<div class="branch">
 <button class="box" id="branchTrigger" aria-controls="branchMenu" aria-expanded={menu} onclick={()=>task(toggleBranches)}>
   {@render branch()}<span class="ref">{summary.branch||'Branche'}</span>
   <svg aria-hidden="true" width="14" height="14" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round" opacity=".8">
     <path d={menu?'M4 10l4-4 4 4':'M4 6l4 4 4-4'}/>
   </svg>
 </button>
 <div id="branchMenu" hidden={!menu}>
 <input id="branchFilter" type="search" aria-label="Rechercher une branche" placeholder="Rechercher une branche…" bind:value={branchQuery}/>
 {#each refs.filter(s=>s.toLowerCase().includes(branchQuery.toLowerCase())) as name}
 <button class:on={summary.branch===name} aria-pressed={summary.branch===name} onclick={()=>{menu=false;if(summary.branch!==name)task(()=>request({operation:'switch',target:name}))}}>{@render branch()}{name}<span class="grow"></span>{#if repo.protected?.split(',').includes(name)}<span class="mut">Protégée</span>{/if}{summary.branch===name?'✓':''}</button>
 {:else}<small>Aucune branche trouvée</small>{/each}
 <button onclick={()=>{menu=false;task(branches)}}>Gérer les branches…</button>
 </div></div>{/if}
 </div></div>
 <nav class="capsule" class:measured aria-label="Navigation principale">
 <span class="indicator" aria-hidden="true" style:width={indicator.w+'px'} style:transform={'translateX('+indicator.x+'px)'}></span>
 {#each destinations as [id,text,d]}
 <button bind:this={navEls[id]} class="navItem" class:current={current===id} aria-current={current===id?'page':undefined}
  aria-label={id==='validations'&&pending.length?text+', '+pending.length+' en attente':undefined} onclick={()=>go(id)}>
  {@render icon(d)}<span>{text}</span>{#if id==='validations'&&pending.length}<span class="badge">{pending.length}</span>{/if}
 </button>{/each}
 </nav>
 <div class="trail">
 {#if status}<small class="state" role="status">{status}</small>{/if}
 {#if repo}<div class="sync" role="group" aria-label="Synchronisation">
 <button aria-label="Fetch" title="Fetch" onclick={()=>task(()=>sync('fetch'))}>{@render icon('M21 12a9 9 0 0 1-15 6.7L3 16M3 21v-5h5M3 12a9 9 0 0 1 15-6.7L21 8M21 3v5h-5')}</button>
 <button aria-label={'Pull'+(summary.behind?', '+summary.behind+' à récupérer':'')} title="Pull" onclick={()=>task(()=>sync('pull'))}>{@render icon('M12 4v13m-6-6 6 6 6-6M5 21h14')}{#if summary.behind}<span class="badge in">{summary.behind}</span>{/if}</button>
 <button class="push" aria-label={'Push'+(shownAhead?', '+shownAhead+' commit'+(shownAhead>1?'s':'')+' à pousser':'')} title="Push" onclick={()=>task(()=>sync('push'))}>{@render icon('M12 20V7m-6 6 6-6 6 6M5 3h14')}<span>Push</span>{#if shownAhead}<span class="badge">{shownAhead}</span>{/if}</button>
 <button aria-label="Branches" title="Gérer les branches" onclick={()=>task(branches)}>{@render branch()}</button>
 </div>{/if}
 <button class="circle" aria-label="Changer de thème" disabled={themeBusy} onclick={theme}>{@render icon('M12 3a9 9 0 1 0 9 9 7 7 0 0 1-9-9z')}</button>
 <button class="circle me" aria-label={'Compte : '+authorLabel} title={authorLabel} onclick={showAccounts}><span class="avatar">{avatar||'?'}</span></button>
 </div>
</div>
<div class="grid live" class:past={history} class:folded class:sizing={!!drag} style:--sidebar={sidebar?sidebar+'px':null} style:--files={filesWidth?filesWidth+'px':null} inert={busy} bind:this={gridEl}>
 <div class="rail">
 <button id="toggleRepos" aria-label="Volet des dépôts" aria-expanded={!folded} onclick={()=>folded=!folded}>{@render icon('M2 4h20v16H2zM9 4v16m8-11-3 3 3 3')}</button>
 <nav id="directory" aria-label="Dépôts" inert={folded}>
 <div class="row heading"><button class="cap grow" onclick={()=>task(dashboard)}>Dépôts · {repos.length}</button><button class="add" onclick={()=>task(add)}>＋ Ajouter</button></div>
 <input id="q" placeholder="Rechercher…" bind:value={q}/>
 {#if spaces.length}<select aria-label="Espace" bind:value={space}><option value="">Tous les espaces</option>{#each spaces as s}<option>{s.name}</option>{/each}</select>{/if}
 <div class="views" role="group" aria-label="Filtre des dépôts">{#each ['Tous','Récents','Favoris'] as f}<button class:on={filter===f} aria-pressed={filter===f} onclick={()=>filter=f}>{f}</button>{/each}</div>
 <div id="repos">{#each visible as r}
 <div class="repoRow" class:on={repo?.id===r.id}>
 {#if renaming===r.id}<input id="rename" class="rename" aria-label="Nom affiché" bind:value={newName} onkeydown={e=>{if(e.key==='Enter'){e.preventDefault();task(()=>rename(r))}if(e.key==='Escape'){e.preventDefault();e.stopPropagation();renaming=null}}} onblur={()=>{if(renaming===r.id)task(()=>rename(r))}}/>
 {:else}<button title={r.name+' · double-clic ou F2 pour renommer'} onclick={()=>{if(repo?.id!==r.id)task(()=>open(r))}} ondblclick={()=>startRename(r)} onkeydown={e=>{if(e.key==='F2'){e.preventDefault();startRename(r)}}}><span class="initial" aria-hidden="true">{label(r).replace(/^.*[\\/]/,'').slice(0,1).toUpperCase()}</span><span>{label(r)}<small>{r.branch||'—'} · {providerOf(r)}</small></span></button>{/if}
 {#if renaming!==r.id}<button class="pen" aria-label="Renommer" title="Renommer" onclick={()=>startRename(r)}>{@render icon('M4 20h4L19 9l-4-4L4 16zM13 7l4 4')}</button>{/if}
 <button class="star" aria-label="Favori" aria-pressed={!!r.settings.favorite} onclick={()=>task(async()=>{await api('repo_settings',{id:r.id,favorite:!r.settings.favorite});r.settings.favorite=!r.settings.favorite})}>{@render icon('M12 3l2.8 5.8 6.2.9-4.5 4.4 1 6.2L12 17.4l-5.5 2.9 1-6.2L3 9.7l6.2-.9z')}</button>
 </div>{/each}</div>
 </nav></div>
 {#each ['sidebar','files'] as pane}<button class="divider" aria-label={'Redimensionner '+pane} data-pane={pane} onpointerdown={e=>{drag=pane;e.currentTarget.setPointerCapture(e.pointerId)}}></button>{/each}
 <div class="files" bind:this={filesEl}>
 <div class="tabs" role="tablist" class:r={history}><span class="thumb" aria-hidden="true"></span><button id="tab0" role="tab" aria-selected={!history} onclick={()=>history=false} title="Fichiers modifiés">Modifications · {changes.length}</button><button id="tab1" role="tab" aria-selected={history} disabled={!repo} title="Filtres et comparaison · Ctrl+F" onclick={()=>history?advanced=!advanced:task(()=>logs())}>Derniers commits</button></div>
 {#key history}<div class="enter">
 {#if history}
 <div class="graph">
 {#each timeline as c}
 <div class="node"><button class="revision" class:active={c.sha===rev?.sha} aria-pressed={c.sha===rev?.sha} aria-expanded={c.sha===openSha} onclick={()=>{if(c.sha===rev?.sha&&!log)openSha=openSha===c.sha?'':c.sha;else task(()=>choose(c))}}><span>{c.subject}<small>{c.sha.slice(0,7)} · {age(c.time)}</small></span></button>
 {#if c.sha===rev?.sha&&c.sha===openSha}<div class="tree">
 {#each paths.slice(0,shown) as path}<button class:on={path===pastFile} class:selected={path===pastFile} onclick={()=>task(()=>choose(c,path))}>{@render icon('M5 2h9l5 5v15H5zM14 2v6h5M9 13h6m-6 4h4')}<span>{path.split('/').pop()}<small>{path.slice(0,path.lastIndexOf('/')+1)}</small></span></button>{/each}
 {#if paths.length>shown}<button class="more" onclick={()=>shown+=10}>Afficher plus · {paths.length-shown} restants</button>{/if}
 </div>{/if}</div>
 {/each}</div>
 {#if timeline.length===offset}<button onclick={()=>task(()=>logs(true))}>Charger la suite</button>{/if}
 {#if advanced}<details open><summary>Filtres et comparaison</summary>
 <label>Message<input bind:value={query}/></label><label>Auteur<input bind:value={author}/></label>
 {#if selected}<label class="row"><input type="checkbox" bind:checked={fileHistory}/>Ce fichier uniquement</label>{/if}
 <button onclick={()=>task(()=>logs())}>Filtrer</button>
 <label>Premier commit<input bind:value={from}/></label><label>Second commit<input bind:value={to}/></label>
 <button onclick={()=>task(async()=>{log=(await api('repo_compare',{id:repo.id,from,to})).output})}>Comparer</button>
 {#if selected}<button onclick={()=>task(async()=>{log=(await api('repo_blame',{id:repo.id,file:selected,from})).output})}>Blame</button>{/if}
 </details>{/if}
 {:else}
 {#each changes as s}
 {@const f=s.slice(3)}
 {@const st=(s.slice(0,2).trim()[0]||'M')}
 <button class="file" class:on={selected===f} aria-pressed={selected===f} onclick={()=>task(()=>select(s))}><span class="st" data-st={st} title={s.slice(0,2)}>{st}</span><span class="grow">{f.split('/').pop()}<small>{f.slice(0,f.lastIndexOf('/')+1)||'/'}</small></span></button>
 {:else}<p class="empty">{repo?'Arbre de travail propre.':'Aucun dépôt ouvert.'}</p>
 {/each}
 {/if}
 </div>{/key}
 </div>
 <div class="diff">
 {#if history}
 {#if log}<pre>{log}</pre>
 {:else if rev}
 <div class="bar summary">{@render icon('M7 12a5 5 0 1 0 10 0 5 5 0 1 0-10 0M2 12h5m10 0h5')}<b class="grow">{rev.subject}</b><code>{rev.sha.slice(0,7)}</code><small>Lecture seule</small></div>
 <div class="bar">{@render icon('M5 2h9l5 5v15H5zM14 2v6h5M9 13h6m-6 4h4')}<b class="grow">{pastFile}</b>{@render layout()}</div>
 {#each pastDiff.split('\n@@ ').slice(1) as h}
 <div class="hunk"><code>@@ {h.split('\n')[0].replace(/^-/,'−')}</code></div>
 {@render codeLines(h)}
 {:else}{@render preview(pastPictures,pastDiff)}{/each}
 {:else}<div class="bar">Aucun commit</div>{/if}
 {:else if !repo}
 <div class="home"><h2>Ouvrir un dépôt</h2><button class="primary" onclick={()=>task(add)}>Créer ou importer</button></div>
 {:else}
 <div class="bar"><b class="title">{selected||'Aucune modification'}</b><div class="grow"></div>
 <button class="chip" aria-pressed={staged} onclick={()=>task(async()=>{staged=!staged;await readDiff()})}>Index</button>
 <button class="chip" aria-pressed={words} onclick={()=>task(async()=>{words=!words;await readDiff()})}>Mots</button>
 {@render layout()}</div>
 {#each hunks as h,i}
 <label class="hunk" class:chosen={blocks.includes(i+1)}><input type="checkbox" disabled={staged||words} value={i+1} bind:group={blocks}/><code>@@ {h.split('\n')[0]}</code><div class="grow"></div>{staged?'Index':blocks.includes(i+1)?'Sélectionné':'Sélectionner ce bloc'}</label>
 {@render codeLines(h)}
 {:else}{@render preview(pictures,diff||(selected?'Aucun diff dans cette vue.':''))}{/each}
 {/if}
 </div>
 {#if repo&&!history}
 <div class="commit">
 <div class="row"><b>Commit</b><div class="kinds" role="group" aria-label="Type de commit">{#each ['feat','fix','docs','style','refactor','perf','test','build','ci','chore','revert'] as k}<button class="chip" aria-pressed={kind===k} onclick={()=>kind=k}>{k}</button>{/each}</div><div class="grow"></div><small>{staged?'Tout l’index':blocks.length+' / '+hunks.length+' blocs'}</small></div>
 <div class="row fields"><label class="scope">Portée<input bind:value={scope}/></label><label class="grow">Description<input bind:value={description}/></label></div>
 <details><summary>Corps et rupture de compatibilité</summary><input aria-label="Corps" bind:value={body}/><label class="row"><input type="checkbox" bind:checked={breaking}/>Rupture de compatibilité</label></details>
 <div class="row"><code class="grow preview">{title}</code><button class="primary" disabled={busy||!description.trim()||(!staged&&(!selected||!!hunks.length&&!blocks.length))} onclick={()=>task(commit)}>{@render icon('M12 9a3 3 0 1 0 0 6 3 3 0 0 0 0-6zM3 12h6M15 12h6')}Créer le commit</button></div>
 </div>
 {/if}
</div>
{#snippet layout()}<div class="seg" class:r={split} role="group" aria-label="Affichage du diff"><span class="thumb" aria-hidden="true"></span><button aria-pressed={!split} onclick={()=>split=false}>Unifié</button><button aria-pressed={split} onclick={()=>split=true}>Côte à côte</button></div>{/snippet}
<footer class:show={!!(error||busy||info)} class:fail={!!error}><span class:minus={error} role="status">{error||(busy?'Chargement…':info||'')}</span></footer>
<dialog oncancel={e=>{if(busy)e.preventDefault()}} onclose={()=>dlgOpen=false} bind:this={dlg} inert={busy}>
 {#if panel!=='Validation'||view.view.request.operation!=='push'}<h2>{panel}</h2>{/if}
 {#if panel==='Ajouter'}
 <div class="modes"><button class:on={form.action==='repo_create'} onclick={()=>form.action='repo_create'}>Créer</button><button class:on={form.action==='repo_import'} onclick={()=>{form.action='repo_import';rescan()}}>Importer</button><button class:on={form.action==='repo_clone'} onclick={()=>{form.action='repo_clone';form.branch='';form.identity=accounts[0]?.identity||''}}>Cloner</button></div>
 <label>Dossier (relatif à la racine ou absolu)<span class="pick"><input list="candidates" bind:value={form.name} oninput={rescan}/><button type="button" class="browse" aria-label="Parcourir" title="Parcourir" onclick={()=>task(()=>pick('name',true,true))}><svg viewBox="0 0 24 24"><path d="M3 6h6l2 2h10v11H3z"/></svg></button></span></label>
 {#if form.action==='repo_import'}<h3 class="cap">Dépôts détectés sur le PC · {candidates.length}{scanning?' · recherche…':''}</h3>
 {#if candidates.length}
 <div class="batch"><span>{checked.length} sélectionné(s)</span>
 <button onclick={()=>checked=[...candidates]} disabled={checked.length===candidates.length}>Tout sélectionner</button>
 <button onclick={()=>checked=[]} disabled={!checked.length}>Tout désélectionner</button></div>
 {/if}
 {#if report}
 <div role="status">Import · {report.added+report.skipped+Object.keys(report.errors).length}/{report.total} · {report.added} ajouté(s) · {report.skipped} déjà enregistré(s) · {Object.keys(report.errors).length} échec(s)</div>
 {/if}
 <ul class="accts scan" aria-busy={scanning}>{#each candidates as c (c)}<li class="found"><label class="choice" class:sel={checked.includes(c)}><input type="checkbox" value={c} bind:group={checked}/><span>{c}{#if report?.errors[c]}<br/><strong>{report.errors[c]}</strong>{/if}</span></label></li>{/each}
 {#if scanning}{#each [0,1,2] as i}<li class="skeleton" aria-hidden="true"><span style="width:{[62,48,55][i]}%"></span></li>{/each}
 {:else if !candidates.length}<li class="empty">Aucun dépôt non enregistré trouvé.</li>{/if}</ul>{/if}
 <datalist id="candidates">{#each candidates as c}<option value={c}></option>{/each}</datalist>
 <label>Compte ou identité locale<input list="identities" bind:value={form.identity} oninput={()=>{projects=[];form.project=''}}/></label>
 <datalist id="identities">{#each accounts as a}<option value={a.identity}>{a.login}</option>{/each}</datalist>
 {#if form.action==='repo_clone'}
 <button onclick={()=>task(()=>loadProjects(projects.length>0))}>{projects.length?'Charger la suite':'Lister les dépôts accessibles'}</button>
 <label>Projet distant<input list="projects" bind:value={form.project} onchange={()=>{const match=projects.find(p=>p.project===form.project);if(match){form.branch=match.branch;form.name=match.project.split('/').pop()}}}/></label>
 <datalist id="projects">{#each projects as p}<option value={p.project}></option>{/each}</datalist>
 <label class="row"><input type="checkbox" bind:checked={form.ssh}/>SSH</label>
 {/if}
 {#if form.action!=='repo_import'}<label>Branche<input bind:value={form.branch}/></label>{/if}
 {:else if panel==='Compte'}
 {#if account}
 <section class="acct current">
  <span class="avatar big">{avatar||'?'}</span>
  <div class="grow"><b>{account.name||account.login}</b><small>{account.login} · {account.email}</small></div>
  <span class="badge">{account.provider}</span>
 </section>
 <div class="row"><button onclick={()=>show('Clé SSH',{action:'ssh_key',identity:repo.identity})}>Clé SSH</button><button onclick={()=>show('Destination',{action:'remote_bind',id:repo.id,private:true,project:account.login+'/'+repo.name.split('\\').pop()})}>Associer ou publier</button>{#if repo}<div class="grow"></div><button onclick={settings}>Réglages du dépôt</button>{/if}</div>
 {:else if repo}
 <section class="acct current"><span class="avatar big">{avatar||'?'}</span><div class="grow"><b>{repo.identity}</b><small>Identité locale hors ligne</small></div><span class="badge">Local</span></section>
 <label>Nom de l’auteur<input bind:value={form.name}/></label><label>Adresse de commit<input bind:value={form.email}/></label>
 <button onclick={settings}>Réglages du dépôt</button>
 {/if}
 <h3 class="cap">Comptes enregistrés · {accounts.length}</h3>
 <ul class="accts">
 {#each accounts as a}<li class="acct" class:on={a.identity===repo?.identity}>
  <span class="avatar">{(a.login||'?').slice(0,2).toUpperCase()}</span>
  <div class="grow"><b>{a.login}</b><small>{a.email}</small><small class:minus={checks[a.identity]?.includes('401')}>{checks[a.identity]||'Non vérifié'}</small></div>
  <span class="badge" class:ok={checks[a.identity]==='Connexion vérifiée'}>{a.provider}</span>
  {#if repo&&a.identity!==repo.identity}<button onclick={()=>show('Changer le compte',{action:'associate',id:repo.id,identity:a.identity})}>Associer</button>{:else if repo}<span class="badge">Associé</span>{/if}
  <button disabled={busy} onclick={()=>task(()=>reconnect(a))}>Reconnecter via OAuth</button>
 </li>{:else}<li class="empty">Aucun compte connecté.</li>{/each}
 <li><button class="addacct" onclick={connect}>{@render icon('M12 5v14M5 12h14')}Ajouter un compte GitHub ou GitLab</button></li>
 </ul>
 {:else if panel==='Connexion'&&login}
 {#if login.expected}<p>Reconnexion de {login.expectedLogin} sur {login.provider}</p>{/if}
 {#if login.state==='choose'||login.state==='client'||login.state==='error'}
 <div class="modes"><button class:on={login.provider==='GitHub'} onclick={()=>login.provider='GitHub'}>GitHub</button><button class:on={login.provider==='GitLab'} onclick={()=>login.provider='GitLab'}>GitLab</button></div>
 <div class="modes"><button class:on={login.method==='oauth'} onclick={()=>login.method='oauth'}>Navigateur (OAuth)</button><button class:on={login.method==='pat'} onclick={()=>login.method='pat'}>Jeton personnel</button></div>
 {#if login.method==='pat'}
 <label>Jeton d’accès personnel<input type="password" autocomplete="off" bind:value={login.token}/></label>
 <p class="hint">Le jeton est stocké dans le Gestionnaire d’identifiants Windows, jamais dans les fichiers de LocalGit.</p>
 {:else}
 {#if login.state==='client'}
 <p class="hint">Saisissez le Client ID puis cliquez sur Continuer pour ouvrir la page d’autorisation.</p>
 {#if login.provider==='GitHub'}
 <button type="button" onclick={()=>invoke('open_url',{url:'https://github.com/settings/developers'}).catch(()=>login.error='Ouvrez https://github.com/settings/developers dans votre navigateur.')}>Ouvrir les applications OAuth GitHub</button>
 <p class="hint">Sélectionnez ou créez l’application LocalGit et activez « Enable Device Flow ».</p>
 {/if}
 <label>Client ID de l’application OAuth {login.provider}<input bind:value={login.client} placeholder="Identifiant public"/></label>
 {:else}
 <p class="hint">Cliquez sur Continuer. LocalGit vous demandera un Client ID si nécessaire avant d’ouvrir {login.provider}.</p>
 {/if}
 {/if}
 {#if login.error}<p class="error">{login.error}</p>{/if}
 {:else if login.state==='pending'}
 <div class="device">
  <p>Saisissez ce code sur {login.provider} :</p>
  <div class="code">{login.code}</div>
  <div class="row"><button onclick={()=>navigator.clipboard.writeText(login.code)}>Copier le code</button><button onclick={()=>invoke('open_url',{url:login.uri})}>Ouvrir {login.uri.replace('https://','')}</button></div>
  <p class="hint"><span class="spinner"></span> En attente de l’autorisation…</p>
 </div>
 {:else if login.state==='ready'}
 <div class="device">
  <p>Compte autorisé. Vérifiez l’identité utilisée pour vos commits :</p>
  <table class="who"><tbody><tr><th>Fournisseur</th><td>{login.profile.provider}</td></tr><tr><th>Compte</th><td>{login.profile.login}</td></tr><tr><th>Nom</th><td>{login.profile.name}</td></tr><tr><th>Adresse de commit</th><td>{login.profile.email}</td></tr></tbody></table>
 </div>
 {/if}
 {:else if panel==='Changer le compte'}
 <p>{repo.name} · {repo.identity} → {form.identity}</p><p>La destination devra être confirmée à nouveau.</p>
 {:else if panel==='Destination'}
 <label>Propriétaire ou groupe / nom<input bind:value={form.project}/></label>
 <label class="row"><input type="checkbox" bind:checked={form.ssh}/>SSH</label>
 <label class="row"><input type="checkbox" bind:checked={form.publish}/>Créer le dépôt distant vide</label>
 {#if form.publish}<label>Description<input bind:value={form.description}/></label><label class="row"><input type="checkbox" bind:checked={form.private}/>Privé</label>{/if}
 {:else if panel==='Clé SSH'}
 {#if form.fingerprint}<p>{form.identity} · {form.login}</p><code>{form.fingerprint}</code><label class="row"><input type="checkbox" bind:checked={form.upload}/>Envoyer cette clé publique au fournisseur</label>
 {:else}<label>Chemin de la clé privée existante<span class="pick"><input bind:value={form.path}/><button type="button" class="browse" aria-label="Parcourir" title="Parcourir" onclick={()=>task(()=>pick('path',false,false))}><svg viewBox="0 0 24 24"><path d="M6 2h9l5 5v15H6zM14 2v6h6"/></svg></button></span></label><label class="row"><input type="checkbox" bind:checked={form.generate}/>Générer une clé Ed25519 sans phrase secrète</label>{/if}
 {:else if panel==='Préférences'||panel==='Espaces'}
 {#if panel==='Espaces'}
 <label>Nom de l’espace<input bind:value={form.name}/></label><label>Règle par tag<input bind:value={form.tag}/></label><label>Compte<input bind:value={form.identity}/></label><label>Dossier<span class="pick"><input bind:value={form.folder}/><button type="button" class="browse" aria-label="Parcourir" title="Parcourir" onclick={()=>task(()=>pick('folder',true,true))}><svg viewBox="0 0 24 24"><path d="M3 6h6l2 2h10v11H3z"/></svg></button></span></label>
 {:else}
 <label>Nom affiché (vide pour le chemin)<input bind:value={form.label} placeholder={repo.name}/></label><label>Tags<input bind:value={form.tags}/></label><label>Espaces séparés par des virgules<input bind:value={form.spaces}/></label>
 <button onclick={()=>show('Protections',{action:'protection',id:repo.id,branches:repo.protected})}>Branches protégées</button>
 {/if}
 <label>Synchronisation<select bind:value={form.mode}><option value="inherit">Héritée</option><option value="manual">Manuelle</option><option value="fetch">Fetch</option><option value="pull">Pull</option></select></label>
 <label>Intervalle en minutes<input type="number" min="1" max="1440" bind:value={form.minutes}/></label>
 {:else if panel==='Protections'}<label>Branches protégées, séparées par des virgules<input bind:value={form.branches}/></label>
 {:else if panel==='Branches'}
 <pre>{form.branches}</pre>
 <select aria-label="Opération" bind:value={form.operation}>{#each Object.entries({create:'Créer',switch:'Changer',rename:'Renommer',delete:'Supprimer',merge_ff:'Fusion en avance rapide',merge:'Fusion sans commit',rebase:'Rebase classique ou interactif',reset:'Reset dur',cherry_pick:'Cherry-pick sans commit',revert:'Revert sans commit'}) as [value,text]}<option {value}>{text}</option>{/each}</select>
 <label>Branche ou empreinte du commit<input bind:value={form.target}/></label>
 {#if form.operation==='rebase'}<label>Ordre des commits, séparés par des virgules<input bind:value={form.plan}/></label><p>Laisser vide pour conserver l’ordre. Une liste explicite exclut les commits omis.</p>{/if}
 {#if form.operation==='reset'}<p>Le reset dur efface les modifications locales des fichiers suivis.</p>{/if}
 {:else if panel==='Dépôts'}
 <div class="row"><input aria-label="Filtrer" placeholder="Nom, branche, compte ou tag" bind:value={search}/><button onclick={()=>show('Espaces',{action:'space_save',mode:'fetch',minutes:5})}>Créer un espace</button><button onclick={()=>show('Surveillance',{action:'watch_save',mode:'smart',folder:''})}>Surveiller un dossier</button><button onclick={()=>task(dashboard)}>Actualiser</button></div>
 <details><summary>Colonnes</summary><div class="row wrap">{#each Object.keys(columns) as key}<label class="row"><input type="checkbox" value={key} bind:group={enabled} onchange={()=>queueMicrotask(()=>localStorage.setItem('columns',JSON.stringify(enabled)))}/>{columns[key]}</label>{/each}</div></details>
 <table><thead><tr>{#each enabled as key}<th><button onclick={()=>{desc=sorting===key?!desc:false;sorting=key}}>{columns[key]} {sorting===key?(desc?'↓':'↑'):''}</button></th>{/each}</tr></thead>
 <tbody>{#each sorted as r}<tr>{#each enabled as key}<td>{#if key==='name'}<button title={r.name} onclick={()=>{dlg.close();task(()=>open(r))}}>{label(r)}</button>{:else}{r[key]??'—'}{/if}</td>{/each}</tr>{/each}</tbody></table>
 <div class="row wrap">{#each spaces as s}<button onclick={()=>show('Espaces',{...s})}>{s.name}</button>{/each}{#each watches as w}<button onclick={()=>show('Surveillance',{...w,action:'watch_save'})}>{w.folder||'Racine'} · {w.mode}</button>{/each}</div>
 {:else if panel==='Surveillance'}
 <label>Dossier relatif (vide pour la racine)<span class="pick"><input bind:value={form.folder}/><button type="button" class="browse" aria-label="Parcourir" title="Parcourir" onclick={()=>task(()=>pick('folder',true,true))}><svg viewBox="0 0 24 24"><path d="M3 6h6l2 2h10v11H3z"/></svg></button></span></label>
 <label>Compte par défaut<input bind:value={form.identity}/></label>
 <label>Inscription<select bind:value={form.mode}><option value="smart">Intelligente</option><option value="automatic">Automatique</option><option value="manual">Manuelle</option><option value="off">Désactivée</option></select></label>
 {:else if panel==='Demandes'}
 {#if loadingReview!==null}<p role="status">Chargement de la demande #{loadingReview}…</p>{/if}
 {#each pending as r}<button onclick={()=>task(()=>review(r.id))}>#{r.id} · {r.operation} · {repos.find(x=>x.id===r.repo)?.name}</button>{:else}Aucune demande en attente.{/each}
 {:else if panel==='Validation'}
 {@const v=view.view}
 {#if v.request.operation==='push'}
 {#key view.id}<PushReview {v} id={view.id} failure={view.failure} login={accounts.find(a=>a.identity===v.identity)?.login||v.identity}/>{/key}
 {:else}
 <b>{v.path} · {v.branch} · {v.identity}</b>
 {#if v.destination}<p>{v.destination} · {v.branch} → {v.target}</p>{/if}
 <p>{v.request.operation} {v.request.target||''} {v.author||''} {v.email||''}</p>
 {#if v.phase}<p>{v.phase} · {v.base}</p><p>{v.committer||''} {v.committerEmail||''}</p><pre>{v.message||''}</pre>{/if}
 <pre>{v.request.message||''}{'\n'}{v.commits||''}{'\n'}{v.request.file||''}{'\n'}{v.diff}</pre>
 {/if}
 {/if}
 {#if error}<p class="minus" role="alert">{error}</p>{/if}
 <div class="row end"><button onclick={()=>dlg.close()}>Fermer</button>
 {#if panel==='Validation'}{#if !view.failure}<button disabled={busy} onclick={()=>task(()=>decide(false))}>Refuser</button><button disabled={busy} class="primary" onclick={()=>task(()=>decide(true))}>{pushing?'Vérification et envoi en cours…':view.view.request.operation==='push'?'Autoriser le push':'Autoriser cette opération'}</button>{/if}
 {:else if panel==='Branches'}<button class="primary" disabled={busy} onclick={()=>task(branchAction)}>{form.operation==='reset'?'Exécuter le reset dur':'Exécuter maintenant'}</button>
 {:else if panel==='Connexion'&&login}<button onclick={()=>{stopLogin();login=null;dlg.close()}}>Annuler</button>{#if login.state==='ready'}<button class="primary" disabled={busy} onclick={()=>task(confirmLogin)}>Enregistrer ce compte</button>{:else if login.state!=='pending'}<button class="primary" disabled={busy||(login.method==='pat'&&!login.token.trim())||(login.method==='oauth'&&login.state==='client'&&!login.client.trim())} onclick={()=>task(async()=>{try{await startLogin()}catch(e){login={...login,state:login.state==='client'?'client':'error',error:String(e)}}})}>Continuer</button>{/if}
 {:else if !(form.action==='repo_import'&&report&&!batch&&!form.name.trim())&&panel!=='Demandes'&&panel!=='Dépôts'&&!(panel==='Compte'&&(!repo||account))}<button class="primary" disabled={form.action==='repo_import'&&!batch&&!form.name.trim()} onclick={()=>task(save)}>{batch?(checked.every(p=>report?.errors[p])?'Réessayer':'Importer')+' ('+checked.length+')':panel==='Destination'&&form.publish?'Créer le dépôt distant':panel==='Clé SSH'&&!form.fingerprint?'Vérifier':'Enregistrer'}</button>{/if}</div>
</dialog>
{#snippet preview(images:(string|null)[],text:string)}
 {#if images.some(Boolean)}<div class="split">{#each images as image,i}<figure><figcaption>{i?'Après':'Avant'}</figcaption>{#if image}<img src={image} alt={i?'Après':'Avant'}/>{:else}—{/if}</figure>{/each}</div>
 {:else}<pre>{text}</pre>{/if}
{/snippet}
{#snippet codeLines(h:string)}
 <div class:split>{#each split?['+','-']:[''] as exclude}
 <pre>{#each rows(h) as r}{#if !exclude||!r.line.startsWith(exclude)}<div class="line" class:ins={r.line.startsWith('+')} class:rem={r.line.startsWith('-')}><span>{exclude==='+'?r.old:r.next||r.old}</span>{#if r.line.startsWith(' ')&&r.line.length<2048}<samp>{#each r.line.split(/("[^"]*"|'[^']*'|(?:\b\w+\b))/g) as token}<i class:keyword={keywords.test(token)} class:literal={/^['"]/.test(token)}>{token}</i>{/each}</samp>{:else}{r.line.replace(/^-/,'− ').replace(/^\+/,'+ ')}{/if}</div>{/if}{/each}</pre>
 {/each}</div>
{/snippet}
<style>
 #branchTrigger{display:inline-flex;align-items:center;gap:7px}
 #branchTrigger svg{flex-shrink:0}
.device{display:flex;flex-direction:column;align-items:center;gap:12px;padding:8px 0}
.device .code{font:600 32px/1.2 ui-monospace,Consolas,monospace;letter-spacing:4px;padding:14px 24px;border:1px dashed currentColor;border-radius:8px}
.hint{opacity:.7;font-size:.9em}
.pick{display:flex;gap:6px}.pick input{flex:1}
.browse{display:grid;place-items:center;width:34px;padding:0}.browse svg{width:18px;height:18px;fill:none;stroke:currentColor;stroke-width:1.8;stroke-linejoin:round}
.acct{display:flex;align-items:center;gap:12px;padding:10px 12px}
.acct b{display:block}.acct small{color:var(--mut)}
.acct.current{border:1px solid var(--line);border-radius:10px;background:var(--side);margin-bottom:10px}
.avatar.big{width:40px;height:40px;font-size:15px}
.accts{list-style:none;margin:0;padding:0;border:1px solid var(--line);border-radius:10px;overflow:hidden}
.accts li+li{border-top:1px solid var(--line)}
.accts .acct.on{background:var(--soft)}
.accts .empty{padding:14px;color:var(--mut)}
.badge{font-size:12px;padding:2px 8px;border-radius:99px;border:1px solid var(--line);color:var(--mut)}
.badge.ok{color:var(--green);border-color:currentColor}
.addacct{width:100%;border:0;background:none;color:var(--a);padding:12px;text-align:left;font-weight:600;cursor:pointer}
.scan{max-height:220px;overflow:auto}.batch,.scan .choice{display:flex;align-items:center;gap:10px}
.batch span{margin-right:auto}
.scan .choice{padding:11px 12px;cursor:pointer;overflow-wrap:anywhere;color:var(--fg)}
.scan .choice input{width:16px;height:16px;margin:0;flex:none;accent-color:var(--a)}
.scan .choice:hover,.scan .choice.sel{background:var(--soft);color:var(--a)}
.addacct:hover{background:var(--soft)}
.scan .found{animation:appear .25s ease-out}
.scan .skeleton{padding:14px 12px}
.scan .skeleton span{display:block;height:12px;border-radius:6px;background:linear-gradient(90deg,var(--soft) 25%,var(--line) 50%,var(--soft) 75%);background-size:200% 100%;animation:shimmer 1.2s linear infinite}
@keyframes shimmer{to{background-position:-200% 0}}
@keyframes appear{from{opacity:0;transform:translateY(-4px)}}
.error{color:#d33}
.who th{text-align:left;padding-right:16px;opacity:.7;font-weight:normal}
.spinner{display:inline-block;width:10px;height:10px;border:2px solid currentColor;border-right-color:transparent;border-radius:50%;animation:spin .8s linear infinite;vertical-align:middle}
@keyframes spin{to{transform:rotate(360deg)}}
.live .rail{overflow:clip}
figure{min-width:0;margin:16px}
figure img{max-width:100%;max-height:52vh}
samp,i{font:inherit}
.keyword{color:var(--a);font-weight:600}
.literal{color:var(--green)}
.files .tree .more{justify-content:center;color:var(--a)}
.files .tree .selected{outline:2px solid var(--a);outline-offset:-2px}

dialog:has(table){width:94vw}
.wrap{flex-wrap:wrap}
table{width:100%;border-collapse:collapse}
td,th{border-bottom:1px solid var(--line);padding:7px;text-align:left}
nav .heading .cap{width:auto;padding:0}
.divider{padding:0;border:0}
#repos .rename{flex:1;min-width:0;margin:4px}
#repos .pen{width:28px;flex:none;padding:0;justify-content:center;color:var(--mut);opacity:0}
#repos .pen svg{width:15px;height:15px}
#repos .repoRow:hover .pen,#repos .pen:focus-visible{opacity:1}
.files .revision,.tree button{white-space:normal;overflow-wrap:anywhere}
.live{height:calc(100vh - 148px)}
.live>div,.live nav{overflow:auto}
.live .file span,.commit code{overflow-wrap:anywhere}
.commit label:not(.row){display:flex;flex-direction:column;gap:6px}
.scope{width:20%}
details{margin:5px 0;color:var(--mut);font-size:12px}
summary{cursor:pointer}
dialog{max-height:90vh;width:min(760px,85vw)}
dialog pre{max-height:50vh}
nav select,dialog select{width:100%;margin-top:5px}
</style>
