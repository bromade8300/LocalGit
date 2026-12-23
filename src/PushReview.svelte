<script lang="ts">
 let {v,id,login,failure}:{v:any,id:number,login:string,failure?:string}=$props()
 let rows=$derived((v.commits as string).trim().split('\n').filter(Boolean).map(s=>({sha:s.split(' ')[0],subject:s.slice(s.indexOf(' ')+1)})))
 let target=$derived(v.target.replace(/^refs\/heads\//,''))
 let project=$derived(v.destination.replace(/^https:\/\/|^git@/,'').replace(':','/').replace(/\.git$/,''))
 let stats=$derived.by(()=>{
   let files=0,plus=0,minus=0,hunk=false
   for(const line of (v.diff as string).split('\n')){
     if(line.startsWith('diff --git ')){files++;hunk=false}
     else if(line.startsWith('@@ '))hunk=true
     else if(hunk&&line.startsWith('+'))plus++
     else if(hunk&&line.startsWith('-'))minus++
   }
   return {files,plus,minus}
 })
 let expanded=$state(false)
</script>
{#snippet branch()}
<svg width="17" height="17" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8"><circle cx="6" cy="5" r="3"/><circle cx="6" cy="19" r="3"/><circle cx="18" cy="5" r="3"/><path d="M6 8v8m12-8c0 6-12 2-12 8"/></svg>
{/snippet}
<section class="push">
 <header><span class="mark"><svg width="23" height="23" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M12 16V3m-6 6 6-6 6 6M4 15v4q0 2 2 2h12q2 0 2-2v-4"/></svg></span>
 <div><h2>Vérifier le push</h2><small>{v.path} · {login}</small></div><span class="pending" class:failed={failure}>{failure||'En attente'} · #{id}</span></header>
 <small>Aperçu à la création de la demande. LocalGit revérifie les données avant l’envoi.</small>
 <div class="route">
 <div><small>Branche locale</small><strong>{@render branch()}{v.branch}</strong></div>
 <span class="arrow">→</span>
 <div title={v.destination}><small>{project}</small><strong>{@render branch()}{target}</strong>
 {#if !v.base}<em>Nouvelle branche</em>{/if}</div>
 </div>
 <h3>{rows.length} commit{rows.length>1?'s':''} à envoyer</h3>
 <ol>{#each rows as row}<li><span>{row.subject}</span><code>{row.sha}</code></li>{/each}</ol>
 <button class="toggle" aria-expanded={expanded} onclick={()=>expanded=!expanded}>
 <span class:open={expanded}>›</span>{expanded?'Masquer le diff':'Voir le diff'}
 <small>{stats.files} fichier{stats.files>1?'s':''}</small><b>+{stats.plus}</b><b>−{stats.minus}</b>
 </button>
 {#if expanded}<pre>{v.diff}</pre>{/if}
</section>
<style>
 .pending.failed{color:var(--red);background:var(--del)}
 :global(dialog:has(.push) [role=alert]){margin:0 24px 18px;overflow:auto;user-select:text}
 :global(dialog[open]:has(.push)){display:flex;flex-direction:column;overflow:hidden;padding:0;width:min(790px,92vw)}
 :global(dialog:has(.push) .row.end){margin:0;padding:16px 24px;border-top:1px solid var(--line);flex-shrink:0}
 :global(dialog:has(.push) .end button:first-child){margin-right:auto}
 :global(dialog:has(.push) .end button:nth-child(2)){color:var(--red)}
 .push{overflow:auto;padding:24px;color:var(--fg);font-size:14px;line-height:1.45;overflow-wrap:anywhere}
 header,.mark,strong,li,.toggle{display:flex;align-items:center;gap:10px}
 header{gap:14px;background:none;border:0;height:auto;padding:0}
 .mark{width:44px;height:44px;justify-content:center;color:var(--a);background:var(--soft);border-radius:12px}
 h2,h3{margin:0;font-weight:650}h2{font-size:21px}h3{font-size:15px;margin-top:22px}
 small,.pending{color:var(--mut);font-size:13px;font-weight:400}
 .pending{margin-left:auto;border:1px solid var(--line);padding:5px 11px;border-radius:20px}
 .route{margin-top:22px;padding:17px 20px;display:grid;grid-template-columns:1fr auto 1fr;gap:24px;align-items:start;background:var(--side);border:1px solid var(--line);border-radius:12px}
 strong{font:600 15px/1.5 Consolas,monospace;color:var(--a);margin-top:6px;gap:7px}
 .arrow{color:var(--mut);font-size:25px;margin-top:15px}
 em{display:block;color:var(--green);font-weight:500;font-style:normal;font-size:12px;margin:4px 0 0 24px}
 ol{margin:8px 0 18px;padding:0}
 li{position:relative;padding:11px 0 11px 26px;gap:18px}
 li:before{content:'';position:absolute;left:3px;top:17px;width:8px;height:8px;border:2px solid var(--a);border-radius:50%;background:var(--bg);z-index:1}
 li:not(:last-child):after{content:'';position:absolute;left:8px;top:20px;height:100%;width:2px;background:var(--line)}
 code{margin-left:auto;font:13px Consolas,monospace;background:var(--side);color:var(--mut);padding:4px 8px;border:1px solid var(--line);border-radius:6px}
 .toggle{border:1px solid var(--line);width:100%;height:auto;padding:11px 14px;background:var(--side);border-radius:9px}
 .toggle span{font-size:21px;line-height:1;color:var(--a)}.open{transform:rotate(90deg)}
 .toggle small{margin-left:auto}.toggle b{font:600 13px Consolas,monospace;color:var(--green)}.toggle b:last-child{color:var(--red)}
 pre{max-height:34vh;overflow:auto;user-select:text;font:12px/1.6 Consolas,monospace}
</style>

