const fs=require('fs'),path=require('path'),assert=require('node:assert/strict');
const {pathToFileURL}=require('url'),{chromium}=require('playwright');
const read=p=>JSON.parse(fs.readFileSync(p,'utf8').replace(/^\uFEFF/,''));
const clone=x=>JSON.parse(JSON.stringify(x));
(async()=>{const browser=await chromium.launch({channel:'msedge',headless:true});try{
 const page=await browser.newPage({viewport:{width:1366,height:900}}),errors=[],calls=[];page.on('pageerror',e=>errors.push(e.message));
 const advice=read('test-output/complete-planning-independent.json').advice[0];
 advice.reserve_players=['Andrzejczak','Gajgier','Michalski','SzymaÅ„ski','Wolski','ZieliÅ„ski','Arak','Szymusik','MaÅ‚achowski'];
 advice.selected.manager={kickoff:{kind:null,cost:0,currency:'fame'},halftime:{kind:null,cost:0,currency:'fame'},halftime_choice:null};
 advice.selected.opening={human_starts:false,goals:[0,1],steps:[],reply:[{name:'Sample striker',action:'precision',target:[11,3],outcome:'Goal',draws:[[16,9]]}],complete:true,stop:'Human turn'};
 let captureReads=0,plans=0,forecasts=0,applied=false,mode='current',formation=0,rngRevision=0,readFailure=false,forecastFailure=false;
 const fixture={competition:'amateur',date:{year:2027,month:8,day:15},round:{kind:'number',value:4},human_home:true,league_round:4,weather:'normal',cup:null};
 const capture=()=>({capture:'capture-'+(++captureReads),fingerprint:'loaded',preparation_fingerprint:'formation-'+formation,club:advice.club,opponent:advice.opponent,date:fixture.date,competition_hint:'amateur',clubs:[{country:'poland',id:0},{country:'poland',id:66}],manager_inputs_observed:true,fixture:clone(fixture)});
 await page.exposeFunction('backendCall',async(n,args)=>{calls.push(n);if(n==='app_version')return 'test';if(n==='discover_saves')return [];if(n==='load_visuals')return {logo:null,portraits:{}};
  if(n==='capture_campaign_preparation'){if(readFailure)throw Error('Squads changed while reading');return capture();}
  if(n==='forecast_campaign_kickoff'){
   if(forecastFailure)throw Error('Background RNG changed');
   if(mode==='unavailable')throw Error('Scheduled kickoff prediction currently supports ordinary single-player careers with one-chance saving');
   forecasts++;const lineup=advice.lineup.map(p=>({manage_id:p.manage_id,placement:p.placement,primary_class:p.primary_class}));if(!applied)lineup[0].placement=[0,0];
   return {capture:'rng-'+forecasts,club:advice.club,opponent:advice.opponent,fixture:clone(fixture),lineup,kickoff_talk:advice.selected.manager?.kickoff?.kind||null,opening:{human_starts:false,goals:[0,rngRevision],steps:[],reply:[{name:'Budzik',action:'precision',target:[11,3],outcome:rngRevision?'Goal':'Precision shot saved',draws:[[16,rngRevision?9:20]]}],complete:true,stop:'Human turn'},expires_in_seconds:60};
  }
  if(n==='advise_campaign_preparation'){plans++;assert(args.request.use_observed_fixture);assert(args.request.manager_decisions);assert(args.request.formation_candidate);return {capture:args.request.capture,fingerprint:'loaded',advice:clone(advice),warnings:['Sample rolls only'],startup_unavailable:'Background music change due',observed_fixture:fixture};}
  if(n==='validate_campaign_kickoff')return {status:mode,expires_in_seconds:50};
  throw Error('Unexpected '+n);
 });
 await page.addInitScript(()=>window.__TAURI__={core:{invoke:(n,a)=>window.backendCall(n,a)}});
 await page.goto(pathToFileURL(path.resolve('src/index.html')).href);
 await page.evaluate(save=>{state.page='calculator';state.original=save;state.save=structuredClone(save);render();},read('test-output/saved-preparation-snapshot.json'));
 await page.locator('#calc-plan-campaign').click();await page.waitForFunction(()=>!calc.campaignPreparation.loading);assert(await page.evaluate(()=>!!calc.campaignPreparation.kickoff),JSON.stringify({model:await page.evaluate(()=>calc.campaignPreparation),calls}));await page.waitForFunction(()=>!calc.campaignPreparation.kickoff.busy);
 assert.equal(forecasts,1);assert.equal(await page.getByRole('button',{name:/Predict kickoff|Refresh kickoff forecast/}).count(),0);assert.equal(await page.locator('#calc-campaign-action-seed').count(),0);
 await page.getByRole('button',{name:'Find match plan',exact:true}).click();await page.waitForFunction(()=>!calc.searchBusy&&!!calc.campaignPreparation.result);
 assert.equal(plans,1);assert.equal(captureReads,2,'Plan rereads current squads');assert.equal(forecasts,2,'Plan refreshes actual opening after its analysis');
 assert.equal(await page.locator('.calc-opening-forecast').count(),1);assert.equal(await page.locator('.calc-consequence-goal-allowed:visible').count(),0,'Sample goal must never appear as a forecast');
 assert(await page.getByText('Precision shot saved',{exact:false}).isVisible());assert(await page.getByText('Apply the recommended lineup and talk in FTG, then refresh from game.',{exact:true}).isVisible());
 assert.equal(await page.getByRole('tab',{name:'Recommended plan',exact:true}).count(),0);assert.equal(await page.locator('.calc-plan-warnings').count(),0);
 const layouts=[];for(const width of [1050,1366]){await page.setViewportSize({width,height:720});const size=await page.locator('#main').evaluate(e=>({w:e.clientWidth,sw:e.scrollWidth,h:e.clientHeight,sh:e.scrollHeight}));assert(size.sw<=size.w+2&&size.sh<=size.h+2,JSON.stringify(size));layouts.push({width,...size});await page.screenshot({path:`test-output/game-squads-unified-${width}.png`});}
 applied=true;await page.getByRole('button',{name:'Refresh from game',exact:true}).click();await page.waitForFunction(()=>!calc.campaignPreparation.loading);
 assert.equal(plans,1,'Unchanged preparation does not repeat the full search');assert(await page.getByText('Your game lineup matches the plan.',{exact:false}).isVisible());assert(await page.getByRole('tab',{name:'Lineup & formation',exact:true}).isVisible());
 // A formation edit changes the plan despite the same saved campaign and fixture.
 formation++;rngRevision=1;await page.getByRole('button',{name:'Refresh from game',exact:true}).click();await page.waitForFunction(()=>!calc.campaignPreparation.loading&&!calc.searchBusy);
 assert.equal(plans,2,'Formation changes automatically rebuild existing advice');assert.equal(captureReads,4,'Refresh reuses its fresh capture for the search');
 assert.equal(await page.evaluate(()=>calc.campaignPreparation.result.capture),'capture-4');assert.equal(await page.locator('.calc-consequence-goal-allowed:visible').count(),1,'The first AI round is regenerated from current rolls');
 assert.equal(await page.locator('.calc-opening-forecast').count(),1,'Only the current forecast is shown');
 rngRevision=0;const priorForecasts=forecasts;await page.getByRole('button',{name:'Refresh from game',exact:true}).click();await page.waitForFunction(()=>!calc.campaignPreparation.loading);
 assert.equal(plans,2,'Unchanged squads reuse their plan');assert.equal(forecasts,priorForecasts+1,'Even unchanged squads get a fresh first AI round');assert.equal(await page.locator('.calc-consequence-goal-allowed:visible').count(),0);assert(await page.getByText('Precision shot saved',{exact:false}).isVisible());
 forecastFailure=true;await page.getByRole('button',{name:'Refresh from game',exact:true}).click();await page.waitForFunction(()=>!calc.campaignPreparation.loading);
 assert.equal(await page.locator('.calc-opening-forecast').count(),0,'A failed forecast cannot leave the old prediction visible');forecastFailure=false;
 readFailure=true;await page.getByRole('button',{name:'Refresh from game',exact:true}).click();await page.waitForFunction(()=>!calc.campaignPreparation.loading);
 assert.equal(await page.locator('.calc-opening-forecast').count(),0);assert.equal(await page.locator('#calc-campaign-result').count(),0,'A failed squad read cannot leave old advice visible');readFailure=false;
 await page.getByRole('button',{name:'Refresh from game',exact:true}).click();await page.waitForFunction(()=>!calc.campaignPreparation.loading);await page.getByRole('button',{name:'Find match plan',exact:true}).click();await page.waitForFunction(()=>!calc.searchBusy&&!!calc.campaignPreparation.result);
 mode='changed';await page.evaluate(()=>validateCalculatorCampaignKickoff());assert.equal(await page.locator('.calc-opening-forecast').count(),0);assert(await page.getByText('The game changed. Refresh from game.',{exact:true}).isVisible());assert.equal(await page.locator('.calc-consequence-goal-allowed:visible').count(),0);
 mode='unavailable';await page.getByRole('button',{name:'Refresh from game',exact:true}).click();await page.waitForFunction(()=>!calc.campaignPreparation.loading);assert(await page.getByText('Kickoff forecasting requires a single-player career.',{exact:true}).isVisible());assert.equal(await page.locator('.calc-opening-forecast').count(),0);
 mode='current';await page.getByRole('button',{name:'Refresh from game',exact:true}).click();await page.waitForFunction(()=>!calc.campaignPreparation.loading);await page.evaluate(async()=>{calc.campaignPreparation.kickoff.expiresAt=Date.now()-1;await validateCalculatorCampaignKickoff();});assert(await page.getByText('Opening expired. Refresh from game before starting.',{exact:true}).isVisible());assert.equal(await page.locator('.calc-opening-forecast').count(),0);
 await page.getByRole('button',{name:'Refresh from game',exact:true}).click();await page.waitForFunction(()=>!calc.campaignPreparation.loading);mode='in_match';await page.evaluate(()=>validateCalculatorCampaignKickoff());assert(await page.getByRole('button',{name:'Open live advice',exact:true}).isVisible());assert(await page.getByRole('button',{name:'Rebuild plan',exact:true}).isDisabled());
 assert.deepEqual(errors,[]);fs.writeFileSync('test-output/game-squads-unified-ui-result.json',JSON.stringify({passed:true,plans,captureReads,forecasts,layouts,errors},null,2));console.log('PASS formation refresh rebuilds advice; every refresh regenerates the first AI round; failures clear stale outcomes; expiry and match handoff');
}finally{await browser.close();}})().catch(e=>{console.error(e);process.exitCode=1;});
