import {chromium} from 'playwright'
import {once} from 'node:events'
import net from 'node:net'
import {spawn} from 'node:child_process'
import {setTimeout as delay} from 'node:timers/promises'
import {writeFileSync} from 'node:fs'
import {resolve} from 'node:path'
import assert from 'node:assert/strict'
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
 const ready=()=>page.locator('.grid.live:not([inert]) #repos button').filter({hasText:'Projet A'}).first().waitFor()
 await ready()
 await page.locator('#repos button').filter({hasText:'Projet A'}).first().click()
 await click('essai.txt')
 await page.locator('.tools button').last().click()
 await page.getByLabel('Nom de l’auteur').fill('Test Personnel')
 await page.getByLabel('Adresse de commit').fill('perso@example.invalid')
 await click('Enregistrer')
 await page.locator('dialog[open]').waitFor({state:'hidden'})
 const b={id,operation:'commit',file:'essai.txt',message:'feat: exemple'}
 const first=await run('request_operation',b)
 assert.equal(first.state,'completed')
 assert.equal((await run('request_status',{id:first.id})).state,'completed')
 await run('request_operation',b,true)
 assert.match((await run('repo_history',{id})).output,/feat: exemple/)
 writeFileSync(resolve(env.LOCALGIT_ROOT,'Projet A','essai.txt'),'changed')
 const second=await run('request_operation',{...b,message:'fix: deuxième'})
 assert.equal(second.state,'completed')
 await restart()
 assert.equal((await run('request_status',{id:second.id})).state,'completed')
 assert.equal((await run('repo_timeline',{id})).commits.length,2)
 await run('request_operation',{id,operation:'push'},true)
 await page.waitForFunction(()=>!document.querySelector('.tools').innerText.includes('Codex ·'))
 await page.keyboard.press('F5')
 await ready()
 await page.screenshot({path:'captures/local.png'})
 await page.locator('#tab1').click()
 await page.locator('.revision').filter({hasText:'fix: deuxième'}).waitFor()
 await page.screenshot({path:'captures/local-history.png'})
 assert.deepEqual(errors,[])
 console.log('OK Bureau WebView2, deux commits immédiats, persistance, push sans destination refusé')
 }catch(e){if(page)console.log((await page.locator('body').innerText()).slice(-800));throw e}
 finally{await browser?.close();if(app.exitCode===null&&!app.signalCode){const stop=once(app,'exit');app.kill();await stop}await delay(500)}
}

