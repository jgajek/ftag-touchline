const fs=require('node:fs'),path=require('node:path'),assert=require('node:assert/strict'),{pathToFileURL}=require('node:url');
const {chromium}=require('playwright');
const capture=JSON.parse(fs.readFileSync('tests/fixtures/club-advisor.json','utf8'));
for(const [id,age]of [[900001,19],[900002,22]]){
 const player={...structuredClone(capture.snapshot.players.find(p=>p.class===1)),id,name:'Successor '+id,age,level:20,giftedness:3,class_star:2,secondary_classes:['SW'],loan:null,attributes:[1,10,55,25]};
 capture.snapshot.players.push(player);capture.inputs.contracts.push({player_id:id,renewals:[],offers:[]});
}
(async()=>{const browser=await chromium.launch({channel:'msedge',headless:true});try{
 const page=await browser.newPage({viewport:{width:1050,height:720}}),errors=[],views=[];
 page.on('pageerror',e=>errors.push(e.message));
 await page.exposeFunction('backendCall',async(name)=>{
  if(name==='discover_saves')return [];if(name==='app_version')return 'test';
  if(name==='open_save')return structuredClone(capture.snapshot);if(name==='load_visuals')return {logo:null,portraits:{}};
  if(name==='club_advisor_inputs')return structuredClone(capture.inputs);
  throw Error('Unexpected command: '+name);
 });
 await page.addInitScript(()=>window.__TAURI__={core:{invoke:(name,args)=>window.backendCall(name,args)}});
 await page.goto(pathToFileURL(path.resolve('src/index.html')).href);await page.evaluate(file=>loadSave(file),capture.snapshot.path);
 await page.getByRole('tab',{name:'Contracts & Transfers',exact:true}).click();await page.getByRole('heading',{name:'Recommended next actions',exact:true}).waitFor();
 const original=await page.evaluate(()=>JSON.stringify(state.save));
 await page.getByRole('tab',{name:'Contracts',exact:true}).click();assert(await page.locator('[data-ca-contract-filter=decisions]').getAttribute('aria-pressed')==='true');
 assert(await page.evaluate(()=>{
  const previous=clubAdvisorState.plan,p=state.original.players.find(p=>p.id===900001);
  const alternative=RoleProfiles.forPlayer(p).find(r=>r.id!==RoleProfiles.current(p,state.original.path).id);
  RoleProfiles.save(p,state.original.path,alternative.id);render();
  return clubAdvisorState.plan!==previous&&clubAdvisorState.profileKey===clubAdvisorProfileKey();
 }),'changing a development profile refreshes cached club advice without reloading the save');
 await page.locator('[data-ca-contract-filter=surplus]').click();
 const sales=await page.evaluate(()=>clubAdvisorState.plan.sales.filter(s=>s.sell).map(s=>({id:s.player.id,longTerm:s.succession.longTerm.map(q=>q.player.name)})));
 assert(sales.some(s=>s.longTerm.length===2),'test includes two named successors');
 for(const viewport of [{width:1050,height:720},{width:1366,height:900}]){
  await page.setViewportSize(viewport);
  for(const sale of sales){
   await page.locator('[data-ca-contract-filter=surplus]').click();
   // Select through the same paginated player list the user sees.
   for(let guard=0;!await page.locator('[data-ca-contract="'+sale.id+'"]').count()&&guard<10;guard++)await page.getByRole('button',{name:'Next advice page',exact:true}).click();
   await page.locator('[data-ca-contract="'+sale.id+'"]').click();
   const detail=page.getByRole('article',{name:'Selected contract recommendation'});
   assert(await detail.getByText('Surplus · do not extend',{exact:true}).isVisible());
   for(const name of sale.longTerm)assert(await detail.getByText(name,{exact:true}).isVisible());
   if(!sale.longTerm.length)assert(await detail.getByText('No owned long-term replacement identified.',{exact:true}).isVisible());
   const layout=await page.locator('#main').evaluate(e=>({w:e.clientWidth,h:e.clientHeight,sw:e.scrollWidth,sh:e.scrollHeight}));views.push({id:sale.id,width:viewport.width,...layout});
   if(layout.sh>layout.h+2)await page.screenshot({path:`test-output/contract-succession-overflow-${sale.id}-${viewport.width}.png`});
  }
  await page.screenshot({path:`test-output/contract-succession-${viewport.width}.png`});
  await page.locator('[data-ca-contract-filter=surplus]').click();
 }
 await page.locator('[data-ca-contract-sale]').click();assert(await page.getByRole('button',{name:'← All sale decisions'}).isVisible());
 assert.equal(await page.evaluate(()=>JSON.stringify(state.save)),original);assert.deepEqual(errors,[]);
 fs.writeFileSync('test-output/contract-succession-flow-result.json',JSON.stringify({views,errors,readonly:true},null,2));
 assert.deepEqual(views.filter(v=>v.sw>v.w+2||v.sh>v.h+2),[],'surplus recommendations and named successors fit the screen');
 console.log(JSON.stringify({passed:true,views:views.length,namedSuccessors:true,readonly:true}));
}finally{await browser.close();}})().catch(e=>{console.error(e);process.exitCode=1;});
