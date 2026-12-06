const fs=require('fs'),path=require('path'),assert=require('node:assert/strict');
const {pathToFileURL}=require('url'),{chromium}=require('playwright');
const read=p=>JSON.parse(fs.readFileSync(p,'utf8').replace(/^\uFEFF/,''));
(async()=>{const browser=await chromium.launch({channel:'msedge',headless:true});try{
 const page=await browser.newPage({viewport:{width:1366,height:900}}),errors=[],calls=[];page.on('pageerror',e=>errors.push(e.message));
 await page.exposeFunction('backendCall',async(n,args)=>{calls.push({n,args});if(n==='app_version')return 'test';if(n==='discover_saves')return [];if(n==='load_visuals')return {logo:null,portraits:{}};if(n==='forecast_campaign_kickoff')return {opening:{human_starts:false,goals:[0,1],steps:[],reply:[],complete:true,stop:'Human turn'},expires_in_seconds:60,scope:'Back → To the Match → Play.'};throw Error('Unexpected '+n);});
 await page.addInitScript(()=>window.__TAURI__={core:{invoke:(n,a)=>window.backendCall(n,a)}});
 await page.goto(pathToFileURL(path.resolve('src/index.html')).href);
 await page.evaluate(save=>{state.page='calculator';state.original=save;state.save=structuredClone(save);calc.preparationMode='campaign';calc.campaignPreparation={capture:{club:'Polonia',opponent:'Gierloz',date:{year:2027,month:8,day:15}},draft:{priority:'balanced',action_seed:1,global_seed:2,tour:4,weather:'normal',competition:'amateur',manager_decisions:true,use_observed_fixture:false,cup:calculatorSavedCupDefaults()}};render();},read('test-output/saved-preparation-snapshot.json'));
 assert(await page.getByRole('heading',{name:'Upcoming kickoff'}).isVisible());await page.getByRole('button',{name:'Predict kickoff',exact:true}).click();await page.waitForFunction(()=>!!calc.campaignPreparation.kickoff?.result);
 assert(await page.locator('.calc-consequence-goal-allowed').isVisible());assert(await page.getByText('Current displayed XI',{exact:false}).isVisible());
 await page.screenshot({path:'test-output/scheduled-kickoff-ui.png'});
 await page.evaluate(()=>{calc.campaignPreparation.kickoff.expiresAt=Date.now()-1;render();});assert(await page.getByText('Forecast expired.',{exact:true}).isVisible());assert.equal(await page.locator('.calc-consequence-goal-allowed').count(),0);
 await page.getByRole('button',{name:'Refresh kickoff forecast'}).click();await page.waitForFunction(()=>!!calc.campaignPreparation.kickoff?.result);await page.locator('#calc-campaign-priority').selectOption('win');assert(await page.getByRole('button',{name:'Predict kickoff',exact:true}).isVisible());
 assert.equal(calls.filter(c=>c.n==='forecast_campaign_kickoff').length,2);assert.deepEqual(errors,[]);fs.writeFileSync('test-output/scheduled-kickoff-ui-result.json',JSON.stringify({passed:true,errors,calls:calls.filter(c=>c.n==='forecast_campaign_kickoff')},null,2));console.log('PASS kickoff forecast, goal badge, expiry, refresh and priority invalidation');
}finally{await browser.close();}})().catch(e=>{console.error(e);process.exitCode=1;});
