const assert=require('node:assert/strict'),fs=require('node:fs'),path=require('node:path');
const {chromium}=require('playwright');
(async()=>{const browser=await chromium.connectOverCDP('http://127.0.0.1:'+process.argv[2]);try{
 const page=browser.contexts()[0].pages()[0],errors=[];page.on('pageerror',e=>errors.push(e.message));
 await page.locator('#welcome-calculator').waitFor({state:'visible'});assert.equal(await page.locator('#welcome-calculator').innerText(),'Match Advisor');
 await page.evaluate(file=>loadSave(file),path.resolve('test-output/dlc3_single_1.original'));
 await page.waitForFunction(()=>roleOpponentPool?.data?.rng_settings);
 await page.locator('[data-page="squad"]').click();
 const subject=await page.evaluate(()=>{const p=state.save.players[0],roles=RoleProfiles.forPlayer(p);return {id:p.id,role:roles.at(-1).id,options:roles.map(r=>({id:'role:'+r.id,name:r.name}))};});
 const before=await page.evaluate(()=>JSON.stringify(state.save));
 assert.deepEqual(await page.locator(`[data-allocation-profile="${subject.id}"] option`).evaluateAll(es=>es.map(e=>({id:e.value,name:e.textContent}))),subject.options);
 await page.locator(`[data-allocation-profile="${subject.id}"]`).selectOption('role:'+subject.role);
 assert.equal(await page.evaluate(()=>JSON.stringify(state.save)),before);
 await page.evaluate(id=>{roleAdvisorState.player=id;roleAdvisorState.tab='advice';go('development');},subject.id);
 assert.equal(await page.locator('#role-player-profile').inputValue(),subject.role);
 const expected=await page.evaluate(id=>RoleProfiles.allocation(state.save.players.find(p=>p.id===id),roleAdvisorProfile(state.save.players.find(p=>p.id===id))),subject.id);
 await page.evaluate(id=>editPlayer(id),subject.id);await page.locator('[data-tab="attributes"]').click();
 assert.deepEqual(await page.locator('#player-allocation-profile option').evaluateAll(es=>es.map(e=>({id:e.value,name:e.textContent}))),subject.options);
 await page.locator('#player-form [data-close="player-dialog"]').last().click();
 await page.evaluate(()=>go('squad'));await page.locator('#recommend-squad').click();
 assert.deepEqual(await page.evaluate(id=>state.save.players.find(p=>p.id===id).attributes,subject.id),expected);
 assert(await page.evaluate(()=>state.save.players.every(p=>same(p.attributes,RoleProfiles.allocation(p,roleAdvisorProfile(p))))));
 const preview=await page.evaluate(()=>invoke('preview_edits',{edits:edits()}));assert(preview>0);
 for(const width of [1366,1050]){await page.setViewportSize({width,height:900});await page.evaluate(()=>{$('#toast').className='';$('#main').scrollTop=0;});assert(await page.locator('#main').evaluate(e=>e.scrollWidth<=e.clientWidth+2));await page.screenshot({path:`test-output/aligned-profiles-native-${width}.png`});}
 await page.locator('[data-page="calculator"]').click();assert.equal(await page.locator('h1').innerText(),'Match Advisor');assert.equal(await page.locator('#breadcrumb').innerText(),'Match Advisor');
 assert.deepEqual(errors,[]);
 const result={errors,shared_role_options:true,shared_selection:true,selection_readonly:true,exact_development_allocations:true,native_edits_preview:true,match_advisor_labels:true,widths:[1366,1050]};
 fs.writeFileSync('test-output/aligned-profiles-native-result.json',JSON.stringify(result,null,2)+'\n');console.log(JSON.stringify(result));
}finally{await browser.close();}})().catch(e=>{console.error(e);process.exitCode=1;});
