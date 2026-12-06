const fs=require('node:fs'),path=require('node:path'),{pathToFileURL}=require('node:url'),assert=require('node:assert/strict'),{chromium}=require('playwright');
const base=JSON.parse(fs.readFileSync('test-output/role-advisor-v1-save.json','utf8'));
const fixture={...base,path:'C:/Test/AlignedRoles/single_1',players:[0,4,8,12,13,15].map((c,i)=>({...structuredClone(base.players[i]),id:i+1,name:'Test'+i+' player',look:'baltic+'+(50000+i),class:c,class2:c,class_star:2,secondary_classes:[],level:50,attributes:[1,164,1,1],skills:[{id:'',level:0,progress:null},{id:'',level:0,progress:null}],skill_caps:[3,3]}))};
(async()=>{const browser=await chromium.launch({channel:'msedge',headless:true});try{
 const page=await browser.newPage({viewport:{width:1366,height:900}}),errors=[];page.on('pageerror',e=>errors.push(e.message));
 await page.exposeFunction('backendCall',cmd=>cmd==='app_version'?'aligned-roles-test':cmd==='roster_flexibility_opponents'?{opponents:[],clubs:[],warnings:[]}:[]);
 await page.addInitScript(()=>window.__TAURI__={core:{invoke:n=>window.backendCall(n)}});
 const open=async f=>page.evaluate(f=>{state.save=clone(f);state.original=clone(f);state.page='squad';render();},f);
 await page.goto(pathToFileURL(path.resolve('src/index.html')).href);await open(fixture);
 for(const p of fixture.players){
  const actual=await page.locator(`[data-allocation-profile="${p.id}"] option`).evaluateAll(es=>es.map(e=>({id:e.value,name:e.textContent})));
  const expected=await page.evaluate(id=>RoleProfiles.forPlayer(state.save.players.find(p=>p.id===id)).map(r=>({id:'role:'+r.id,name:r.name})),p.id);
  assert.deepEqual(actual,expected,'squad options exactly match development roles');
 }
 const before=await page.evaluate(()=>JSON.stringify(state.save));
 await page.evaluate(()=>RoleProfiles.save(state.save.players[4],state.save.path,'cannon'));await page.evaluate(()=>render());
 await page.locator('[data-allocation-profile="5"]').selectOption('role:shooter');
 assert.equal(await page.evaluate(()=>roleAdvisorProfile(state.save.players[4]).id),'shooter','squad selection overrides the older development preference');
 assert.equal(await page.evaluate(()=>JSON.stringify(state.save)),before,'role selection does not stage attributes');
 assert.equal(await page.locator('#player-dialog').evaluate(el=>el.open),false);
 await page.evaluate(()=>{roleAdvisorState.player=5;roleAdvisorState.tab='advice';go('development');});
 assert.equal(await page.locator('#role-player-profile').inputValue(),'shooter');
 const developmentOptions=await page.locator('#role-player-profile option').evaluateAll(es=>es.map(e=>e.textContent));
 await page.locator('#role-player-profile').selectOption('cannon');await page.evaluate(()=>go('squad'));
 assert.equal(await page.locator('[data-allocation-profile="5"]').inputValue(),'role:cannon');
 await page.evaluate(()=>editPlayer(5));await page.locator('[data-tab="attributes"]').click();
 assert.deepEqual(await page.locator('#player-allocation-profile option').evaluateAll(es=>es.map(e=>e.textContent)),developmentOptions);
 await page.locator('#player-allocation-profile').selectOption('role:aerial-target');await page.locator('#player-form [data-close="player-dialog"]').last().click();
 assert.equal(await page.locator('[data-allocation-profile="5"]').inputValue(),'role:cannon','cancel preserves saved choice');
 await page.evaluate(()=>editPlayer(5));await page.locator('[data-tab="attributes"]').click();await page.locator('#player-allocation-profile').selectOption('role:aerial-target');await page.locator('#player-form button[type="submit"]').click();
 assert.equal(await page.evaluate(()=>roleAdvisorProfile(state.save.players[4]).id),'aerial-target','staged popup choice reaches development');
 await page.locator('[data-filter="def"]').click();await page.locator('#squad-search').fill('Test0');assert.equal(await page.locator('#squad-rows tr').count(),1);
 await page.locator('#recommend-squad').click();
 const result=await page.evaluate(()=>({valid:state.save.players.every(p=>same(p.attributes,RoleProfiles.allocation(p,roleAdvisorProfile(p)))),resources:state.save.resources,players:state.save.players}));
 assert(result.valid,'whole squad uses exactly the development advice despite filters');assert.deepEqual(result.resources,fixture.resources);
 for(const p of result.players)assert.equal(p.attributes.reduce((a,b)=>a+b),167);
 await page.reload();const renamed=structuredClone(fixture);renamed.players=renamed.players.map(p=>({...p,id:p.id+100,name:p.name+' renamed'}));await open(renamed);
 assert.equal(await page.locator('[data-allocation-profile="105"]').inputValue(),'role:aerial-target','choice survives reload, name and record changes');
 for(const width of [1366,1050]){await page.setViewportSize({width,height:900});assert(await page.locator('#main').evaluate(e=>e.scrollWidth<=e.clientWidth+2));await page.screenshot({path:`test-output/aligned-squad-profiles-${width}.png`});}
 assert.match(await page.locator('[data-page="calculator"]').innerText(),/Match Advisor/);await page.locator('[data-page="calculator"]').click();assert.equal(await page.locator('#breadcrumb').innerText(),'Match Advisor');assert.equal(await page.locator('h1').innerText(),'Match Advisor');
 assert.deepEqual(errors,[]);fs.writeFileSync('test-output/aligned-profiles-browser-result.json',JSON.stringify({errors,same_role_lists:true,bidirectional_selection:true,stale_choice_fixed:true,selection_readonly:true,popup_cancel_stage:true,whole_squad_despite_filters:true,exact_development_allocations:true,persistent_identity:true,match_advisor_rename:true,widths:[1366,1050]},null,2));
 console.log('PASS: identical squad/development/player role choices, bidirectional persistence, stale preference resolution, cancel/stage, full-squad allocation parity, exact budgets and Match Advisor labels.');
}finally{await browser.close();}})().catch(e=>{console.error(e);process.exitCode=1;});
