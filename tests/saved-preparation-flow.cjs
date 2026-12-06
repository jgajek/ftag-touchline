const fs=require('fs'),path=require('path'),assert=require('assert/strict');
const {pathToFileURL}=require('url'),{chromium}=require('playwright');
const clone=x=>JSON.parse(JSON.stringify(x));
const prefix=process.argv[2]||'saved-preparation';assert.equal(path.basename(prefix),prefix);
const catalog=JSON.parse(fs.readFileSync(`test-output/${prefix}-catalog.json`,'utf8'));
const snapshot=JSON.parse(fs.readFileSync(`test-output/${prefix}-snapshot.json`,'utf8'));
const response=JSON.parse(fs.readFileSync(`test-output/${prefix==='league-opener'?'saved-preparation':prefix}-response.json`,'utf8'));
const openerResponse=JSON.parse(fs.readFileSync('test-output/league-opener-response.json','utf8'));
const shortAdvice=JSON.parse(fs.readFileSync('test-output/match-specific-refinement-advice.json','utf8'));
const reviewAdvice=JSON.parse(fs.readFileSync('test-output/native-review-advice-managed_inspire-result.json','utf8'));
const cupAdvice=JSON.parse(fs.readFileSync('test-output/cup-lifecycle-advice.json','utf8'));
const priorityAdvice=Object.fromEntries(['win','positional_xp','energy'].map(p=>[p,JSON.parse(fs.readFileSync(`test-output/preparation-priority-${p}-advice.json`,'utf8'))]));
(async()=>{
 const browser=await chromium.launch({channel:'msedge',headless:true});
 try{
  for(const mode of ['real response','league opener','league switching','no save entry','short lineup','native response review','priority label','win result','positional_xp result','energy result','cup single','cup first','cup second','cup group','cup loss','paid Important display','captured paid talk','effects yell','effects inspire','effects relax','effects important','unsafe names','save changes','view changes','wrong fingerprint','backend error','talk optout']){
   const cup=mode.startsWith('cup '),opener=mode==='league opener';
   const resultPriority=mode.endsWith(' result')?mode.split(' ')[0]:null;
   const page=await browser.newPage({viewport:{width:1366,height:900}}),errors=[],calls=[];
   let release,requested;
   page.on('pageerror',e=>errors.push(e.message));
   await page.exposeFunction('backendCall',async(name,args)=>{
    calls.push(name);
    if(name==='app_version')return 'test';if(name==='discover_saves')return mode==='no save entry'?[{path:snapshot.path,name:'Saved campaign',edition:'Modern',source:'Test',size:snapshot.size,modified:0}]:[];
    if(name==='open_save'){assert.equal(mode,'no save entry');return clone(snapshot);}
    if(name==='load_visuals')return {logo:null,portraits:{}};
    if(name==='saved_preparation_catalog'){
     const value=clone(catalog);if(mode==='unsafe names')value.manager='<script>unsafe & manager</script>';return value;
    }
    if(name==='advise_saved_preparation'){
     requested=args.request;
     assert.equal(requested.fingerprint,catalog.fingerprint);
     assert.deepEqual(requested.teams,opener?[103658,189556]:[5203,cup?39318:mode==='short lineup'?10874:6204]);assert.equal(requested.seeds.tour,opener?0:cup?23:21);
     if(opener)assert.deepEqual(requested.context,{weather:'normal',competition:'auto',league:'season_start'});
     if(mode==='league switching')assert.deepEqual(requested.context,{weather:'normal',competition:'auto'});
     if(cup){
      const group=mode==='cup group',second=['cup second','cup loss'].includes(mode),first=mode==='cup first';
      assert.deepEqual(requested.context,{weather:'normal',competition:'national',cup:{round:group?'group5':mode==='cup single'?'final':'2',part:second?1:0,part_count:second||first?2:1,away_goals:second||first,first_leg_score:second?(mode==='cup loss'?[0,4]:[4,0]):null,group:group?{kind:'matching',teams:4,played:5,points:[9,10]}:null}});
      assert.equal(requested.seeds.action_seed,77);assert.equal(requested.seeds.global_seed,771);
     }
     await new Promise(resolve=>release=resolve);
     if(mode==='backend error')throw new Error('Native domestic table facts unavailable for manager choices');
     const value=clone(opener?openerResponse:response);
     if(mode==='short lineup')value.advice=clone(shortAdvice);
     if(mode==='native response review')value.advice=clone(reviewAdvice);
     if(cup){
      value.advice=clone(cupAdvice);
      // Only the single-final case uses a full backend result. Other cases
      // explicitly construct result shapes to test first-leg/qualification UI.
      if(mode!=='cup single'){
       value.advice.selected.cup_result={competition:'national',round:mode==='cup group'?'group5':'2',part:mode==='cup second'||mode==='cup loss'?1:0,part_count:mode==='cup group'?1:2,aggregate_score:mode==='cup second'?[4,1]:mode==='cup loss'?[2,4]:null,penalty_score:null,qualified:mode==='cup second'?0:mode==='cup loss'?1:null,shootout_pending:false};
       if(mode==='cup second')value.advice.selected.score=[0,1];
      }
     }
     if(resultPriority){assert.equal(requested.priority,resultPriority);value.advice=clone(priorityAdvice[resultPriority]);}
     if(mode==='priority label'){
      assert.equal(requested.priority,'energy');
      value.advice.priority='energy';value.advice.selected.strategy.policy.priority='win';
     }
     if(mode==='wrong fingerprint')value.fingerprint='other save';
     if(mode==='paid Important display')value.advice.selected.manager={kickoff:{kind:'important',cost:68,currency:'fame'},halftime:{kind:null,cost:0,currency:'fame'},halftime_choice:'important'};
     if(mode==='captured paid talk')value.advice.selected.manager={kickoff:{kind:'important',cost:0,currency:'fame',already_paid:true},halftime:{kind:null,cost:0,currency:'fame'},halftime_choice:'important'};
     if(mode.startsWith('effects ')){
      const kind=mode.split(' ')[1];
      value.advice.selected.manager={kickoff:{kind,cost:kind==='important'?8:5,currency:'fame'},
       halftime:{kind:null,cost:0,currency:'fame'},halftime_choice:kind==='important'?'important':null,
       kickoff_effects:{kind,field_players:11,squad_energy_spent:kind==='yell'?72:0,
        inspiration_range:kind==='inspire'?[20,40]:null,goalkeeper_skill_blocks:kind==='yell'||kind==='important'?
         [{player:'<img src=x onerror=alert(1)> & striker',action:'feint'},{player:'Meade',action:'cannon'}]:[]}};
     }
     if(mode==='unsafe names'){
      value.advice.lineup[0].name='<img src=x onerror=alert(1)> & keeper';value.warnings.push('<script>unsafe warning</script>');
     }
     if(mode==='talk optout'){
      assert.equal(requested.manager_decisions,false);value.manager_decisions=false;
      value.warnings=['Manager talks are excluded from this simulation'];delete value.advice.selected.manager;if(value.advice.baseline)delete value.advice.baseline.manager;
     }
     return value;
    }
    throw Error('Unexpected command: '+name);
   });
   await page.addInitScript(()=>window.__TAURI__={core:{invoke:(name,args)=>window.backendCall(name,args)}});
   await page.goto(pathToFileURL(path.resolve('src/index.html')).href);
   await page.evaluate(({save,mode})=>{if(mode!=='no save entry'){state.save=structuredClone(save);state.original=structuredClone(save);}state.page='calculator';render();},{save:snapshot,mode});
   await page.locator('#calc-plan-from-save').click();
   if(mode==='no save entry'){
    await page.locator('#calc-planner-open-save').click();
    await page.locator('#save-library [data-path]').first().click();
   }
   await page.waitForSelector('#calc-save-home');
   assert(await page.getByText('FROM SAVE · VIRTUAL MATCH').isVisible());
   await page.locator('#calc-save-home').selectOption('5203');await page.locator('#calc-save-away').selectOption(cup?'39318':mode==='short lineup'?'10874':'6204');
   if(mode==='priority label')await page.locator('#calc-save-priority').selectOption('energy');
   if(resultPriority)await page.locator('#calc-save-priority').selectOption(resultPriority);
   await page.locator('.calc-save-simulation summary').click();await page.locator('#calc-save-tour').fill(cup?'23':'21');
   if(cup){
    await page.locator('#calc-save-action-seed').fill('77');await page.locator('#calc-save-competition').selectOption('national');
    await page.locator('#calc-save-cup-format').selectOption(mode==='cup first'?'first':['cup second','cup loss'].includes(mode)?'second':mode==='cup group'?'group':'single');
    if(mode!=='cup single'&&mode!=='cup group')await page.locator('#calc-save-cup-round').selectOption('2');
    if(['cup first','cup second','cup loss'].includes(mode))await page.locator('#calc-save-cup-away-goals').check();
    if(['cup second','cup loss'].includes(mode)){
     await page.locator('#calc-save-cup-prior-home').fill(mode==='cup loss'?'0':'4');await page.locator('#calc-save-cup-prior-away').fill(mode==='cup loss'?'4':'0');
    }
    if(mode==='cup group'){
     await page.locator('#calc-save-cup-home-points').fill('9');await page.locator('#calc-save-cup-away-points').fill('10');
    }
   }
   if(opener){
    await page.locator('#calc-save-country').selectOption('albania');
    await page.locator('#calc-save-home').selectOption('103658');await page.locator('#calc-save-away').selectOption('189556');
    await page.locator('#calc-save-league').selectOption('season_start');
    assert.equal(await page.locator('#calc-save-tour').inputValue(),'0');
    assert(await page.locator('#calc-save-tour').evaluate(e=>e.readOnly));
    assert(await page.locator('.calc-save-simulation').evaluate(e=>e.open));
    await page.locator('#calc-save-plan-form').scrollIntoViewIfNeeded();
    await page.screenshot({path:`test-output/${prefix}-opener-setup.png`,fullPage:true});
   }
   if(mode==='league switching'){
    await page.locator('#calc-save-league').selectOption('season_start');
    assert.equal(await page.locator('#calc-save-tour').inputValue(),'0');
    await page.locator('#calc-save-league').selectOption('saved');
    assert.equal(await page.locator('#calc-save-tour').inputValue(),'21');
    await page.locator('#calc-save-league').selectOption('season_start');
    await page.locator('#calc-save-competition').selectOption('national');
    assert.equal(await page.locator('#calc-save-league').count(),0);
    assert.equal(await page.locator('#calc-save-tour').inputValue(),'21');
    await page.locator('#calc-save-competition').selectOption('auto');
    assert.equal(await page.locator('#calc-save-league').inputValue(),'saved');
    assert.equal(await page.locator('#calc-save-tour').inputValue(),'21');
   }
   if(mode==='talk optout')await page.locator('#calc-save-manager').uncheck();
   await page.locator('#calc-save-plan-form button[type=submit]').click();
   await page.waitForFunction(()=>calc.savedPreparation.busy);
   assert(await page.locator('#calc-save-home').isDisabled());
   if(mode==='save changes')await page.evaluate(()=>{resetCalculatorSavedPreparation();state.original.path='another-save';state.save.path='another-save';render();});
   if(mode==='view changes')await page.locator('#calc-return-live').click();
   while(!release)await new Promise(resolve=>setTimeout(resolve,10));release();
   await page.waitForFunction(()=>!calc.searchBusy);
   if(['real response','league opener','league switching','no save entry','short lineup','native response review','priority label','paid Important display','captured paid talk','unsafe names','talk optout'].includes(mode)||mode.startsWith('effects ')||resultPriority||cup){
    assert(await page.locator('#calc-saved-result').isVisible());
    assert.equal(await page.locator('.calc-preparation-lineup li').count(),opener?openerResponse.advice.lineup.length:mode==='short lineup'?shortAdvice.lineup.length:mode==='native response review'?reviewAdvice.lineup.length:resultPriority?priorityAdvice[resultPriority].lineup.length:response.advice.lineup.length);
    if(resultPriority){
     const expected={win:'Win-focused',positional_xp:'Positional XP',energy:'Conserve energy'}[resultPriority];
     assert((await page.locator('#calc-saved-result .calc-preparation > p').nth(1).textContent()).includes(expected));
     assert.equal(await page.evaluate(()=>calc.searchPriority),'balanced');
    }
    if(mode==='native response review'){
     assert(reviewAdvice.selected.strategy.policy.native_reply_review);
     assert.equal(await page.evaluate(()=>calc.savedPreparation.result.advice.matches),8);
    }
    if(mode==='priority label'){
     assert(await page.getByText(/Conserve energy · For live moves: Win-focused/).isVisible());
     assert.equal(await page.evaluate(()=>calc.searchPriority),'balanced');
    }
    if(cup){
     const result=await page.getByRole('row',{name:/Simulated result/}).textContent();
     if(mode==='cup single')assert.match(result,/penalties 3–0 · Advance/);
     if(mode==='cup first')assert.match(result,/First leg/);
     if(mode==='cup second')assert.match(result,/0–1 · aggregate 4–1 · Advance/);
     if(mode==='cup loss')assert.match(result,/2–0 · aggregate 2–4 · Eliminated/);
     for(const width of [1366,1050]){
      await page.setViewportSize({width,height:900});
      assert(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth));
      assert(!(await page.locator('.calc-preparation-comparison').evaluate(e=>e.scrollWidth>e.clientWidth+1)));
     }
     if(mode==='cup single')await page.screenshot({path:`test-output/${prefix}-cup-result.png`,fullPage:true});
    }
    assert(response.advice.lineup.length>=6&&response.advice.lineup.length<=11);
    for(const label of ['Goals','Assists','Saves','Tackles','Positional XP','Energy used','Red cards','Injury days','Opponent shots'])assert(await page.getByRole('rowheader',{name:label,exact:true}).isVisible());
    if(mode==='talk optout'){
     assert.equal(await page.getByRole('rowheader',{name:'Kickoff talk',exact:true}).count(),0);
     assert(await page.getByText('Manager talks are excluded from this simulation',{exact:true}).isVisible());
    }else assert(await page.getByRole('rowheader',{name:'Kickoff talk',exact:true}).isVisible());
    if(mode==='paid Important display'){
     assert.match(await page.getByRole('row',{name:/Kickoff talk/}).textContent(),/Important · 68 fame/);
     assert.match(await page.getByRole('row',{name:/Halftime talk/}).textContent(),/Continue Important/);
    }
    if(mode==='captured paid talk'){
     const kickoff=await page.getByRole('row',{name:/Kickoff talk/}).textContent();
     assert.match(kickoff,/Important · already paid/);assert.doesNotMatch(kickoff,/0 fame/);
     assert.match(await page.getByRole('row',{name:/Halftime talk/}).textContent(),/Continue Important/);
    }
    if(mode.startsWith('effects ')){
     const panel=page.locator('.calc-manager-effects');await panel.locator('summary').click();
     const text=await panel.textContent();
     if(mode==='effects yell')assert.match(text,/72 squad energy, including reserves/);
     if(mode==='effects inspire')assert.match(text,/20–40 points.*not necessarily active immediately/);
     if(mode==='effects relax')assert.match(text,/reducing normal Motivation gains and skill potential/);
     if(mode==='effects important')assert.match(text,/season’s Important talk.*without another payment/);
     if(['effects yell','effects important'].includes(mode)){
      assert.match(text,/Current goalkeeper Motivation.*Rainbow Feint.*Cannon Shot/);
      assert.match(text,/ordinary shots remain threats/);assert.equal(await panel.locator('img,script').count(),0);
     }
     for(const width of [1366,1050]){
      await page.setViewportSize({width,height:900});assert(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth));
     }
    }
    if(mode==='unsafe names'){
     assert.match(await page.locator('.calc-preparation-lineup').textContent(),/<img src=x onerror=alert\(1\)> & keeper/);
     assert.equal(await page.locator('#calc-saved-result script,#calc-saved-result img').count(),0);
     assert.match(await page.locator('.calc-save-planner').textContent(),/<script>unsafe & manager<\/script>/);
    }
    if(opener){
     assert(await page.getByText(/Virtual season opener: saved division membership/).isVisible());
     for(const width of [1366,1050]){
      await page.setViewportSize({width,height:900});
      assert(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth));
      await page.screenshot({path:`test-output/${prefix}-opener-${width}.png`,fullPage:true});
     }
     await page.locator('#calc-save-league').selectOption('saved');
     assert(await page.locator('#calc-saved-result').isHidden());
     assert.equal(await page.locator('#calc-save-tour').inputValue(),'21');
    }
    if(mode==='real response'){
     for(const width of [1366,1050]){
      await page.setViewportSize({width,height:900});
      await page.locator('#calc-saved-result').scrollIntoViewIfNeeded();
      assert(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth));
      const overflow=await page.locator('.calc-preparation-comparison').evaluate(e=>e.scrollWidth>e.clientWidth+1);assert(!overflow);
      await page.screenshot({path:`test-output/${prefix}-planner-${width}.png`,fullPage:true});
     }
     await page.locator('#calc-save-priority').selectOption('energy');
     assert(await page.locator('#calc-saved-result').isHidden(),'changed draft must discard the old recommendation');
     assert.equal(await page.evaluate(()=>calc.searchPriority),'balanced','virtual priority must not overwrite live preference');
    }
   }else if(mode==='wrong fingerprint'||mode==='backend error'){
    assert(await page.locator('#calc-save-error').isVisible());assert(await page.locator('#calc-saved-result').isHidden());
   }else assert.equal(await page.evaluate(()=>calc.savedPreparation?.result??null),null);
   assert.deepEqual(errors,[]);assert(!calls.some(n=>/read_live_match|write_save|preview_edits|preview_player_action/.test(n)));
   await page.close();
  }
  console.log('PASS: 27 cases including explicit league opener, round-zero/restoration, cup switching and stale-result clearing; save catalog, team selection, virtual labeling, XI and all objectives, manager costs/Important continuation, captured already-paid display, four manager-effect explanations, optout, disabled controls, stale-save/view rejection, safe errors, escaped data and 1366/1050 layouts; no live-game or write commands.');
 }finally{await browser.close();}
})().catch(e=>{console.error(e);process.exitCode=1;});
