import {chromium} from 'playwright'
import assert from 'node:assert/strict'
const browser=await chromium.launch({channel:'msedge'})
try{
const p=await browser.newPage({viewport:{width:1440,height:900}})
p.setDefaultTimeout(2500)
let errors=[]
p.on('pageerror',e=>errors.push(e.message))
for(const name of ['Bureau','Atelier','Revue']){
 await p.goto(new URL(name+'.html',import.meta.url).href)
 const click=t=>p.getByText(t,{exact:true}).first().click()
 const snap=s=>p.screenshot({path:'design/mvp/'+name+s+'.png'})
 await snap('')
 await click('Côte à côte')
 await click('Unifié')
 await p.locator('article input').last().check()
 await click('Préparer le commit')
 await click('Créer le commit')
 await click('Codex · 1')
 await snap('-push')
 await click('Refuser')
 await click('Comptes')
 await click('＋ Ajouter un compte')
 await click('Continuer')
 await click('Espaces')
 await click('Enregistrer')
 await p.locator('article').getByText('Historique').click()
 await click('Changements')
 assert.deepEqual(errors,[])
}
await p.setViewportSize({width:1440,height:3000})
await p.setContent('<style>body{margin:0}img{width:600px;display:block}</style>'+['Bureau','Atelier','Revue'].map(n=>'<img src="'+n+'.png">').join(''))
await p.screenshot({path:'design/mvp/overview.png',clip:{x:0,y:0,width:600,height:1125}})
}finally{await browser.close()}
