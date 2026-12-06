const path=require('node:path'),{pathToFileURL}=require('node:url'),{execFileSync}=require('node:child_process'),assert=require('node:assert/strict'),{chromium}=require('playwright');
const source=path.resolve('test-output/dlc3_single_1.original'),exe=path.resolve('src-tauri/target/release/examples/preview_action.exe');
const run=body=>JSON.parse(execFileSync(exe,[source],{input:body?JSON.stringify(body):'',encoding:'utf8',maxBuffer:4*1024*1024,stdio:['pipe','pipe','pipe']}));
(async()=>{const initial=run(),browser=await chromium.launch({channel:'msedge',headless:true});try{
 const page=await browser.newPage({viewport:{width:1366,height:768}}),errors=[];let previewCalls=0;page.on('pageerror',e=>errors.push(e.message));
 await page.exposeFunction('backendCall',(name,args)=>{if(name==='app_version')return '0.14.0';if(name==='discover_saves')return [];if(name==='preview_player_action'){previewCalls++;return run({edits:args.edits,player:args.player,action:args.action});}throw Error(name);});
 await page.addInitScript(()=>window.__TAURI__={core:{invoke:(n,a)=>window.backendCall(n,a)}});
 await page.goto(pathToFileURL(path.resolve('src/index.html')).href);
 await page.evaluate(f=>{state.save=structuredClone(f);state.original=structuredClone(f);state.page='development';render();},initial);
 assert.equal(await page.locator('[name=bulk-xp],[name=bulk-talent]').count(),0);
 await page.evaluate(()=>{const p=state.save.players.find(p=>p.development);p._actions=[{kind:'rates',experience:p.development.experience_tier,talent:p.development.talent_tier,matches:3}];p.development.specialization_matches=3;});

 for(const matches of [12,0]){
  await page.locator('[name=bulk-matches]').fill(String(matches));await page.locator('#development-form button[type=submit]').click();
  await page.waitForFunction(n=>!state.busy&&state.save.players.every(p=>!p.development||p.development.specialization_matches===n),matches,{timeout:180000});
  const edits=await page.evaluate(()=>edits()),final=run({edits,player:initial.players[0].id,action:null});
  for(const p of final.players){const old=initial.players.find(q=>q.id===p.id);if(p.development){assert.equal(p.development.specialization_matches,matches);assert.equal(p.development.experience_tier,old.development.experience_tier);assert.equal(p.development.talent_tier,old.development.talent_tier);}assert.equal(p.class_star,old.class_star);assert.deepEqual(p.skills,old.skills);assert.deepEqual(p.skill_plan,old.skill_plan);}
  assert.deepEqual(final.resources,initial.resources);
 }
 assert.equal(previewCalls,0,'bulk staging does not rebuild the save once per player');
 const before=await page.evaluate(()=>JSON.stringify(state.save));
 for(const invalid of [-1,.5,1000001])assert.match(await page.evaluate(async n=>{try{await applySquadLearningRates({specialization_matches:n});return '';}catch(e){return e.message;}},invalid),/whole number/);
 assert.equal(await page.evaluate(()=>JSON.stringify(state.save)),before,'invalid counters leave the squad unchanged');
 assert.deepEqual(errors,[]);
 console.log('Bulk positional XP passed with actual Rust: every squad player receives and clears the match counter; XP/talent tiers, skills, draws, class progress and resources remain unchanged.');
}finally{await browser.close()}})().catch(e=>{console.error(e);process.exit(1)});
