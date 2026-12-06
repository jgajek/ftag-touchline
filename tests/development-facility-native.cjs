const fs=require('node:fs'),path=require('node:path'),assert=require('node:assert/strict'),{chromium}=require('playwright');
(async()=>{const browser=await chromium.connectOverCDP(process.env.FTAG_CDP_WS);try{
 const page=browser.contexts()[0].pages()[0],errors=[],views=[];page.on('pageerror',e=>errors.push(e.message));
 assert.equal(await page.evaluate(()=>invoke('app_version')),'0.23.9');
 await page.evaluate(file=>loadSave(file,{discard:true}),path.resolve('test-output/club-advisor-test-save.original'));
 const baseline=await page.evaluate(()=>JSON.stringify(state.save));
 await page.locator('[data-page=facilities]').click();await page.locator('#fa-focus').waitFor({timeout:60000});
 const input=await page.evaluate(()=>({count:clubAdvisorState.data.facility_upgrades.length,staff:clubAdvisorState.data.facility_upgrades.filter(q=>q.cost.glory>0).length}));
 assert(input.count>=5);assert(input.staff>0,'native backend supplies staff Glory quotes');
 assert(await page.evaluate(()=>{const s=structuredClone(state.original);s.players.forEach(p=>{p.age=31;p.level=Math.min(p.level,30);});return FacilityAdvisor.analyse(clubAdvisorState.data,s,clubAdvisorState.plan).candidates.some(c=>['gk','df','mf','fw'].includes(c.id)&&c.score>0);}), 'packaged advisor includes older-player coaching eligibility');

 for(const v of [{width:1050,height:720},{width:1366,height:900}]){
  await page.setViewportSize(v);
  for(const priority of ['balanced','performance','development']){
   await page.locator('#fa-focus').selectOption(priority);
   const layout=await page.locator('#main').evaluate(e=>({width:e.clientWidth,height:e.clientHeight,scrollWidth:e.scrollWidth,scrollHeight:e.scrollHeight}));views.push({priority,viewport:v,...layout});
   assert(layout.scrollWidth<=layout.width+2&&layout.scrollHeight<=layout.height+2);
  }
  await page.evaluate(()=>{$('#toast').className='';});await page.screenshot({path:`test-output/development-facility-native-${v.width}.png`});
 }
 assert.equal(await page.evaluate(()=>JSON.stringify(state.save)),baseline);
 await page.getByRole('tab',{name:'Edit levels',exact:true}).click();assert(await page.locator('#facilities-form').isVisible());
 await page.getByRole('tab',{name:'Recommendations',exact:true}).click();await page.locator('#fa-focus').waitFor();
 await page.locator('#fa-budget').click();assert(await page.locator('#ca-budget-form').isVisible());
 assert.deepEqual(errors,[]);
 const result={passed:true,native_backend:true,source_override:false,live_game_accessed:false,readonly:true,quotes:input,views,errors};
 fs.writeFileSync('test-output/development-facility-native-result.json',JSON.stringify(result,null,2)+'\n');console.log(JSON.stringify({...result,views:views.length}));
}finally{await browser.close();}})().catch(e=>{console.error(e);process.exitCode=1;});
