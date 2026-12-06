// Rendering contract uses an intentionally unsafe fixture; native tests prove exclusion.
const fs=require('fs'),path=require('path'),assert=require('assert/strict');
const {chromium}=require('playwright'),{pathToFileURL}=require('url');
const c=JSON.parse(fs.readFileSync('tests/fixtures/one-ap-scoring-search.json','utf8'));
const step={actor:10,name:'Mioc',action:'tackle',target:[9,2],target_player_name:'Marchinski',outcome:'Free kick',draws:[],contacts:[{offender:10,offender_name:'Mioc <img src=x onerror=window.badContact=1>',victim:105,victim_name:'Marchinski',resolution:{foul:true,card:2,second_yellow:false,injured:true,injury_duration:48,recovery_days:51}}]};
const result={human_team:0,initial_points:1,replays:10,red_card_exclusions:3,pruned:0,rejected_replays:0,rejected_reasons:[],warnings:[],lines:[{score:-900,complete:true,stop:'Opponent turn',goals:[0,0],steps:[step]}]};
(async()=>{const browser=await chromium.launch({channel:'msedge',headless:true});try{
 const page=await browser.newPage({viewport:{width:1366,height:768}}),errors=[];page.on('pageerror',e=>errors.push(e.message));
 await page.exposeFunction('backendCall',n=>n==='app_version'?'0.18.2':n==='evaluate_turn'?result:n==='calculate_play'?{legal:true}:[]);
 await page.addInitScript(()=>window.__TAURI__={core:{invoke:(n,a)=>window.backendCall(n,a)}});
 await page.goto(pathToFileURL(path.resolve('src/index.html')).href);
 await page.evaluate(c=>{state.page='calculator';calc.scene=c.scene;calc.contactContext=c.context;calc.drawSnapshot=c.snapshot;render();},c);
 await page.locator('#calc-analyze').click();await page.locator('.calc-search-dialog[open]').waitFor();
 assert.match(await page.locator('.calc-search-dialog').textContent(),/Own red cards excluded: 3/);
 assert.match(await page.locator('.calc-search-consequences').textContent(),/Red card: Mioc/);
 assert.match(await page.locator('.calc-search-consequences').textContent(),/Injury: Marchinski \/ 48 days/);
 await page.locator('.calc-search-line > summary').click();
 assert.match(await page.locator('.calc-search-line > summary').textContent(),/Red card: Mioc/);
 assert.match(await page.locator('.calc-search-line > summary').textContent(),/Marchinski \/ 48 days/);
 assert.equal(await page.locator('.calc-search-dialog img').count(),0);assert.equal(await page.evaluate(()=>window.badContact),undefined);
 const types=await page.evaluate(()=>calculatorSearchConsequences({contacts:[{offender_name:'Player',resolution:{card:2,second_yellow:true}},{offender_name:'Other',resolution:{card:1}}]}).map(c=>c.text));
 assert.deepEqual(types,['Second yellow / red card: Player','Yellow card: Other']);
 for(const width of [1366,1050]){await page.setViewportSize({width,height:768});assert(await page.locator('.calc-search-dialog').evaluate(e=>e.scrollWidth<=e.clientWidth+2));}
 await page.locator('.calc-search-line > summary').click();await page.screenshot({path:'test-output/contact-consequences-ui.png'});
 assert.deepEqual(errors,[]);console.log('PASS: explicit card, second-yellow and injury-duration labels, collapsed summary, exclusion count, escaping and compact layout.');
}finally{await browser.close();}})().catch(e=>{console.error(e);process.exitCode=1;});
