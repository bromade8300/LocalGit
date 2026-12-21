const $=s=>document.querySelector(s)
const icon=k=>'<svg viewBox="0 0 24 24" aria-hidden="true"><path d="'+({
git:'M6 3a3 3 0 1 0 .1 0M6 9v6m0 0a3 3 0 1 0 .1 0M18 3a3 3 0 1 0 .1 0M18 9q0 5-12 5',
file:'M5 2h10l5 5v15H5zM14 2v6h6M9 12h7M9 16h7',
grid:'M3 3h7v7H3zM14 3h7v7h-7zM3 14h7v7H3zM14 14h7v7h-7z',
time:'M3 12a9 9 0 1 0 3-7L3 8M3 3v5h5m4-1v6l4 2',
sync:'M3 10a9 9 0 0 1 16-4l2 3m0-6v6h-6M21 14a9 9 0 0 1-16 4l-2-3m0 6v-6h6',
code:'M8 6l-6 6 6 6m8-12 6 6-6 6M14 3l-4 18',
person:'M12 3a4 4 0 1 0 .1 0M4 21q0-7 8-7t8 7'
})[k]+'"/></svg>'
const projects=['atlas-web','atlas-api','studio-mobile','docs-interne','design-system','outils-build']
const button=(k,t,fn,c='')=>`<button class="${c}" onclick="${fn}">${k?icon(k):''}${t}</button>`
const grow='<span class="grow"></span>'
const primary=(text,action)=>button('',text,action,'primary')
document.body.innerHTML=`<header><span class="logo">${icon('git')}</span><b class="brand">LocalGit</b>${grow}${button('grid','Espaces','spaces()')}${button('person','Comptes','accounts()')}${button('code','Codex · 1','review()','on')}</header>
<nav><b id="repo">atlas-web</b>${button('git','feat/search ⌄','branches()')}${grow}${button('sync','Fetch','sync()')}${button('','↓ Pull','sync()')}${button('','↑ Push 2','review()')}<b>LM</b> Léa · Studio</nav>
<main><aside><input placeholder="Rechercher un dépôt" oninput="filter(this.value)"><h4>Studio · 6 dépôts</h4>${projects.map((p,i)=>button('git','<span>'+p+'<small>'+(i?'main':'feat/search')+' · '+(i%2?'GitLab':'GitHub')+'</small></span>',`openRepo(${i})`,i?'project':'project on')).join('')}${button('','＋ Ajouter','create()')}<h4>Navigation</h4>${button('time','Historique','showHistory()')}</aside>
<article></article><section><h2>Changements</h2>${['search.ts','SearchBar.tsx','search.test.ts'].map((f,i)=>button('file',f+grow+'<span style="color:var(--green)">+'+[3,1,2][i]+'</span>',`diff(${i})`,'file '+(i?'':'on'))).join('')}<hr><h2>Commit</h2><div class="row"><label>Type<select><option>feat</option><option>fix</option></select></label><label>Portée<input value="search"></label></div><label>Description<input id="desc" value="normaliser la recherche"></label><label>Corps facultatif<input placeholder="Expliquer le changement"></label><label class="row"><input type="checkbox"> Rupture de compatibilité</label><hr><b>Léa Martin</b><small>lea@example.test · GitHub</small><p id="count"></p>${primary('Préparer le commit','commit()')}</section></main>
<footer>${icon('git')} feat/search · GitHub ${grow}<span id="feedback">Simulation locale · Fetch toutes les 5 min</span></footer><dialog></dialog>`
const modal=$('dialog')
function show(title,body,ok='',fn='done()'){
 modal.innerHTML='<h2>'+title+'</h2>'+body+'<hr><div class="row">'+grow+button('',ok?'Annuler':'Fermer','modal.close()')+(ok?primary(ok,fn):'')+'</div>';modal.showModal()
}
function done(){modal.close();$('#feedback').textContent='Simulation terminée · aucun envoi réel'}
function filter(v){document.querySelectorAll('.project').forEach((el,i)=>el.style.display=projects[i].includes(v)?'':'none')}
function openRepo(i){$('#repo').textContent=projects[i];document.querySelectorAll('.project').forEach((el,j)=>el.classList.toggle('on',i===j));diff(0)}
function sync(){$('#feedback').textContent='Actualisation…';setTimeout(()=>$('#feedback').textContent='À jour · maintenant',500)}
function accounts(){show('Comptes','<p>GitHub · Léa Martin<br>lea@example.test · Adresse vérifiée</p><p>GitLab · Studio<br>studio@example.test · SSH</p>'+button('','＋ Ajouter un compte','connect()'))}
function connect(){show('Connexion','<select><option>GitHub</option><option>GitLab</option></select> <select><option>OAuth</option><option>Jeton personnel</option></select><p>Simulation sans authentification réelle.</p>','Continuer')}
function create(){show('Ajouter un dépôt','<select><option>Créer</option><option>Importer</option><option>Cloner</option></select> <select><option>Local</option><option>GitHub · privé</option><option>GitLab · privé</option></select><input placeholder="Nom du dépôt"><input placeholder="Dossier de destination">','Continuer')}
function branches(){show('Branches','<p>feat/search · active</p><p>main · protégée</p><input placeholder="Nouvelle branche">','Créer')}
function spaces(){show('Espace Studio','<p>6 dépôts · Équipe Studio</p><label>Filtre par tag<input value="studio"></label><select><option>Fetch toutes les 5 min</option><option>Manuel</option><option>Pull en avance rapide</option></select>','Enregistrer')}
const changes=[
['export function normalize(text: string) {','  return text.toLowerCase()','  return text.trim().toLowerCase()','}'],
['const matches = items.filter(item =>','  item.title.includes(query)','  normalize(item.title).includes(','    normalize(query))',')'],
['function onChange(event) {','  search(event.target.value)','  search(normalize(event.target.value))','}'],
['it("ignore les espaces", () => {','  expect(normalize("A")).toBe("a")','  expect(normalize(" A ")).toBe("a")','})']]
function lines(i,side=false){
 const rows=changes[i].map((s,j,a)=>'<div class="'+(j===1?'del':j>1&&j<a.length-1?'add':'')+'"><span>'+(12+i*16+j)+'</span>'+(j===1?'− ':j>1&&j<a.length-1?'+ ':'  ')+s+'</div>')
 if(side)return '<div style="display:grid;grid-template-columns:1fr 1fr"><pre>'+rows.filter((_,k)=>k<2||k===rows.length-1).join('')+'</pre><pre>'+rows.filter((_,k)=>k!==1).join('')+'</pre></div>'
 return '<pre>'+rows.join('')+'</pre>'
}
function count(){$('#count').textContent=document.querySelectorAll('article :checked').length+' bloc(s) sélectionné(s)'}
function diff(i=0,side=false){
 document.querySelectorAll('.file').forEach((el,j)=>el.classList.toggle('on',j===i))
 $('article').innerHTML='<div class="bar">'+icon('file')+'<b>'+['src/lib/search.ts','src/SearchBar.tsx','tests/search.test.ts'][i]+'</b>'+grow+'<div class="tabs">'+button('','Unifié','diff('+i+')',side?'':'on')+button('','Côte à côte','diff('+i+',true)',side?'on':'')+'</div>'+button('time','Historique','showHistory()')+'</div>'+
 (i?[i+1]:[0,1]).map((n,j)=>'<label class="block"><input type="checkbox" onchange="count()" '+(!j?'checked':'')+'>@@ −'+(12+n*16)+',3 +'+(12+n*16)+',4 @@'+grow+(j?'Sélectionner le bloc':'Bloc sélectionné')+'</label>'+lines(n,side)).join('');count()
}
function showHistory(){$('article').innerHTML='<div class="bar"><b>Historique</b>'+grow+button('','Changements','diff()')+'</div><table>'+['Normaliser la recherche','Ajouter les filtres','Ajuster les styles','Corriger les tests'].map((s,i)=>'<tr><td>'+icon('git')+'</td><td>'+s+'</td><td>Léa Martin</td><td>'+['d0a2ce4','f02ea52','c0fa222','fa072e2'][i]+'</td></tr>').join('')+'</table>'}
function commit(){
 if(!$('#desc').value.trim()||!$('article :checked'))return show('Commit incomplet','Sélectionner un bloc et saisir une description.')
 show('Confirmer le commit','<p>Léa Martin · lea@example.test<br>feat/search</p><b id="message"></b><p>'+$('#count').textContent+'</p>'+[...document.querySelectorAll('article :checked')].map(e=>e.parentElement.nextSibling.outerHTML).join(''),'Créer le commit')
 $('#message').textContent=$('section select').value+'('+$('section input').value+'): '+$('#desc').value
}
function review(){show('Push demandé par Codex','<p>GitHub · Léa Martin<br>studio/atlas-web · feat/search → origin/feat/search</p><b>2 commits à envoyer</b><p>d0a2ce4 · Normaliser la recherche<br>f02ea52 · Ajouter les filtres</p>'+lines(0)+lines(1)+button('','Refuser','done()'),'Autoriser ce push')}
diff()
