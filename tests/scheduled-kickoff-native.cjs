const fs=require('node:fs'),assert=require('node:assert/strict'),{chromium}=require('playwright');
const read=p=>JSON.parse(fs.readFileSync(p,'utf8').replace(/^\uFEFF/,''));
(async()=>{const browser=await chromium.connectOverCDP(process.env.FTAG_CDP_WS);try{
const page=browser.contexts()[0].pages()[0],errors=[];page.on('pageerror',e=>errors.push(e.message));
assert.equal(await page.evaluate(()=>invoke('app_version')),'0.23.13');
const loaded=await page.evaluate(p=>invoke('open_save',{path:p}),process.env.FTAG_TEST_SAVE);
const registered=await page.evaluate(async()=>{try{await invoke('forecast_campaign_kickoff',{priority:'balanced'});return {ok:true};}catch(e){return {ok:false,error:String(e)};}});
assert(!registered.ok,'The live game must remain beyond its planning boundary during this check');assert(!/not found|unknown command/i.test(registered.error));assert(/tactical|planning|Opponent|match/i.test(registered.error));
const f=read('test-output/release-0.23.13-opening.json');
await page.evaluate(({save,f})=>{state.page='calculator';state.original=save;state.save=structuredClone(save);calc.preparationMode='campaign';calc.campaignPreparation={capture:{club:'Polonia Bytom',opponent:'Gierloz FC',date:{year:2027,month:8,day:15}},draft:{priority:'balanced',action_seed:1,global_seed:2,tour:4,weather:'normal',competition:'amateur',manager_decisions:true,use_observed_fixture:false,cup:calculatorSavedCupDefaults()},kickoff:{result:{opening:f,scope:'Back → To the Match → Play.'},expiresAt:Date.now()+60000}};render();},{save:loaded,f});
assert(await page.getByText('First play:',{exact:true}).isVisible());assert(await page.getByRole('button',{name:'Refresh kickoff forecast'}).isVisible());
const layouts=[];for(const width of [1050,1366]){await page.setViewportSize({width,height:720});const size=await page.locator('#main').evaluate(e=>({w:e.clientWidth,sw:e.scrollWidth,h:e.clientHeight,sh:e.scrollHeight}));assert(size.sw<=size.w+2);layouts.push({width,...size});await page.screenshot({path:`test-output/release-0.23.13-native-${width}.png`});}
await page.evaluate(()=>{calc.campaignPreparation.kickoff.expiresAt=Date.now()-1;render();});assert(await page.getByText('Forecast expired.',{exact:true}).isVisible());assert.equal(await page.getByText('First play:',{exact:true}).count(),0);assert.deepEqual(errors,[]);
const result={passed:true,version:'0.23.13',compiled_assets:true,command_registered:true,active_match_guard:registered.error,layouts,errors};fs.writeFileSync('test-output/release-0.23.13-native-ui-result.json',JSON.stringify(result,null,2));console.log(JSON.stringify(result));
}finally{await browser.close();}})().catch(e=>{console.error(e);process.exitCode=1;});
