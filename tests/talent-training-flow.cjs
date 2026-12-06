const path=require('node:path'),{pathToFileURL}=require('node:url'),{execFileSync}=require('node:child_process'),assert=require('node:assert/strict'),{chromium}=require('playwright');
const source=path.resolve('test-output/dlc3_single_1.original'),exe=path.resolve('src-tauri/target/release/examples/preview_action.exe');
const run=body=>JSON.parse(execFileSync(exe,[source],{input:body?JSON.stringify(body):'',encoding:'utf8',maxBuffer:4*1024*1024,stdio:['pipe','pipe','pipe']}));
(async()=>{const initial=run(),id=initial.players[0].id,browser=await chromium.launch({channel:'msedge',headless:true});try{
 const page=await browser.newPage({viewport:{width:1366,height:768}}),errors=[];page.on('pageerror',e=>errors.push(e.message));
 await page.exposeFunction('backendCall',async(name,args)=>{if(name==='app_version')return '0.14.0';if(name==='discover_saves')return [];if(name==='preview_player_action')return run({edits:args.edits,player:args.player,action:args.action});throw Error(name);});
 await page.addInitScript(()=>window.__TAURI__={core:{invoke:(n,a)=>window.backendCall(n,a)}});await page.goto(pathToFileURL(path.resolve('src/index.html')).href);
 await page.evaluate(f=>{state.save=structuredClone(f);state.original=structuredClone(f);state.page='squad';render();},initial);
 const promote=async()=>{await page.evaluate(id=>editPlayer(id),id);await page.locator('[data-tab=specialization]').click();await page.locator('#learn-class').click();await page.waitForFunction(()=>document.querySelector('#specialization-feedback')?.textContent.includes('preview ready'),null,{timeout:120000});await page.locator('#select-initial-talent').click();};
 await promote();
 const options=await page.locator('[name=skill-0] option').evaluateAll(xs=>xs.map(x=>x.value));assert.equal(options.length,4,'Empty plus the native three-choice draw');assert.equal(await page.locator('[data-train-slot="1"]').isDisabled(),true);
 await page.locator('[name=skill-0]').selectOption(options[1]);await page.locator('[data-train-slot="0"]').click();await page.waitForFunction(()=>Number(document.querySelector('[name=skill-progress-0]')?.value)>0,null,{timeout:120000});
 assert.equal(await page.evaluate(()=>state.save.players[0].class_star),0,'promotion and training preview remain local');
 assert.equal(await page.locator('[data-train-slot="0"]').isDisabled(),true);assert.ok(await page.locator('.player-body').evaluate(e=>e.scrollHeight<=e.clientHeight+2));
 await page.screenshot({path:'test-output/initial-talent-training.png'});await page.locator('#player-form [data-close=player-dialog]').last().click();assert.equal(await page.evaluate(()=>state.save.players[0].class_star),0);
 // Staging a newly selected level-zero talent starts native training automatically.
 await promote();assert.deepEqual(await page.locator('[name=skill-0] option').evaluateAll(xs=>xs.map(x=>x.value)),options,'draw is stable across cancelled previews');await page.locator('[name=skill-0]').selectOption(options[1]);await page.locator('#player-form button[type=submit]').click();await page.waitForFunction(()=>!document.querySelector('#player-dialog').open,null,{timeout:120000});
 const final=run({edits:await page.evaluate(()=>edits()),player:id,action:null});const p=final.players[0];assert.equal(p.class_star,1);assert.equal(p.skills[0].id,options[1]);assert.equal(p.skills[0].level,0);assert.ok(p.skills[0].progress[0]>0);assert.equal(p.skills[0].progress[0],p.skills[0].progress[1]);assert.deepEqual(final.resources,initial.resources);assert.deepEqual(errors,[]);
 // Both slots are legally unlocked; manual time fields must still allow only one course.
 const unlocks=[{kind:'class',code:'G',grant_xp:true},{kind:'class',code:'GK',grant_xp:true},{kind:'learn',node:'talent1',grant_xp:true},{kind:'learn',node:'talent2',grant_xp:true}];
 const unlocked=run({edits:{players:[{id,fields:{},actions:unlocks}]},player:id,action:null});
 await page.evaluate(f=>{state.save=structuredClone(f);state.original=structuredClone(f);editPlayer(f.players[0].id);selectProfileTab('talents');},unlocked);
 const choices=unlocked.players[0].skill_plan;
 for(let i=0;i<2;i++){await page.locator(`[name=skill-${i}]`).selectOption(choices[i].id);await page.locator(`[name=skill-progress-${i}]`).fill('30');await page.locator(`[name=skill-total-${i}]`).fill('30');}
 await page.locator('#player-form button[type=submit]').click();
 assert.equal(await page.locator('#player-dialog').evaluate(e=>e.open),true);
 assert.match(await page.locator('#toast').textContent(),/only one talent at a time/);
 assert.ok((await page.evaluate(()=>state.save.players[0].skills)).every(s=>!s.progress));
 console.log('Native initial talent flow passed: three legal draw options, locked second slot, correct training action, preview cancellation, stable draw, automatic supporting training and final Rust replay.');
}finally{await browser.close()}})().catch(e=>{console.error(e);process.exit(1)});
