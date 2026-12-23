<script lang="ts">
 import {onMount} from 'svelte'
 import Bureau from './Bureau.svelte'
 let local=$state(false)
 let pending=$state<any[]>([])
 let loaded=false
 function simulation(){
   if(loaded)return
   loaded=true
   const script=document.createElement('script')
   script.src='/simulation.js'
   document.body.append(script)
 }
 import {invoke,isTauri,Channel} from '@tauri-apps/api/core'
 let status = $state('Simulation locale')
 let busy = $state(false)
 let version = 0
 async function refresh(){
   const current=version
   if(!isTauri() || busy)return
   try{
     const state=await invoke<{dark:boolean,git:string|null,mode:string,pending:any[]}>('api',{dark:null})
     if(current!==version)return
     document.body.classList.toggle('dark',state.dark)
     if(loaded && state.mode==='local'){location.reload();return}
     local=state.mode==='local'
     pending=state.pending
     if(!local)simulation()
     status=local?'':state.git?'Simulation locale':'Simulation · Git absent'
   } catch {status='Service indisponible'}
 }
 async function toggle(){
   const dark=document.body.classList.toggle('dark')
   if(!isTauri())return
   version++
   busy=true
   try{await invoke('api',{dark})}
   catch{status='Simulation · thème non enregistré'}
   finally{busy=false;refresh()}
 }
 onMount(()=>{
   if(!isTauri())simulation()
   if(isTauri()){
     const channel=new Channel<boolean>()
     channel.onmessage=connected=>{
       if(connected)refresh()
       else status=local?'Service indisponible':'Simulation · service indisponible'
     }
     invoke('watch',{channel}).catch(()=>status='Simulation · événements indisponibles')
   }
 })
</script>
<main class:lg={local}>
{#if !local}<header>
 <div class="brand"><span class="logo"><svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M6 3a3 3 0 1 0 .1 0M6 9v6m0 0a3 3 0 1 0 .1 0M18 3a3 3 0 1 0 .1 0M18 9q0 5-12 5"/></svg></span>LocalGit</div>
 <div class="grow"></div>
 {#if status!=='Simulation locale'}<small role="status">{status}</small>{/if}
 <button aria-label="Thème" onclick={toggle} disabled={busy}><svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M12 5a7 7 0 1 0 .1 0M12 5v14M12 8l3 3-3 3 2 2"/></svg><span class="wide">Thème</span></button>
</header>{/if}
{#if local}<Bureau {pending} {status} themeBusy={busy} theme={toggle}/>{:else}<div id="workspace" style="display:contents"></div>{/if}
</main>
<dialog></dialog><div id="toast" hidden class="toast"></div>
