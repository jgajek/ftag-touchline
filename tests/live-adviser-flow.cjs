const fs=require('fs'),path=require('path'),assert=require('assert/strict');
const {pathToFileURL}=require('url'),{chromium}=require('playwright');
const live=JSON.parse(fs.readFileSync('test-output/corner-defense-fixed-capture.json','utf8').replace(/^\uFEFF/,''));
const result=JSON.parse(fs.readFileSync('test-output/live-adviser-default-corner-result.json','utf8').replace(/^\uFEFF/,''));
result.lines[0].steps[0].automatic_moves=[{player:1,name:'Banasik',from:[1,2],to:[0,3],reason:'Goalkeeper returns to the goal tile before the next turn'}];
result.lines[0].steps[0].events=['Automatic CD tackle: Zybała → Labojko · failed (2–4)'];
result.lines[0].opponent_reply.ending={kind:'half_time',title:'Half-time',detail:'The first half ends after this sequence.'};
result.lines[0].opponent_reply.example[0].events=['Automatic CD tackle: Calavera → Sobczuk · failed (1–4)'];
(async()=>{const browser=await chromium.launch({channel:'msedge',headless:true});try{
 const page=await browser.newPage({viewport:{width:1366,height:900}}),errors=[];
 page.on('pageerror',e=>errors.push(e.message));
 await page.exposeFunction('backendCall',(name,args)=>{
  if(name==='app_version')return 'test';if(name==='discover_saves')return [];
  if(name==='read_live_match')return structuredClone(live);
  if(name==='evaluate_turn')return result;
  if(name==='calculate_play')return {legal:false,reason:'Restart setup',notes:[]};
  throw Error(name);
 });
 await page.addInitScript(()=>window.__TAURI__={core:{invoke:(n,a)=>window.backendCall(n,a)}});
 await page.goto(pathToFileURL(path.resolve('src/index.html')).href);
 await page.evaluate(()=>{state.page='calculator';render();});
 assert(await page.locator('.calc-start-options').isVisible());
 await page.locator('#calc-evaluate').click();
 await page.locator('.calc-advice-line').first().waitFor();
 assert(await page.locator('.calc-advice-line .calc-automatic-moves').first().isVisible());
 assert((await page.locator('.calc-advice-line .calc-automatic-moves').first().textContent()).includes('Banasik'));
 assert((await page.locator('.calc-advice-line .calc-play-event').first().textContent()).includes('Zybała'));
 assert.equal(await page.locator('.calc-search-dialog').count(),0);
 assert.equal(await page.locator('[data-calc-preset],#calc-rng,#calc-weather,#calc-player-form,[data-calc-mode],#calc-restart-place,#calc-restart-skip').count(),0);
 assert.equal(await page.locator('.calc-coordinates text').count(),38);
 assert(await page.locator('.calc-recommendation-overlay .calc-plan-step').count()>0);
 await page.locator('[data-advice-step]').first().click();
 assert(await page.locator('.calc-plan-step.focused').count()>0);
 for(const width of [1366,1050]){
  await page.setViewportSize({width,height:768});
  assert(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth+2));
  await page.screenshot({path:`test-output/live-adviser-${width}.png`,fullPage:true});
 }
 await page.locator('[data-plan-side=reply]').click();
 assert(await page.locator('.calc-draw-container').isVisible());
 assert(await page.locator('.calc-draw-container .calc-native-reply').isVisible());
 assert.equal(await page.locator('.calc-draw-container [data-ending=half_time] strong').textContent(),'Half-time');
 assert((await page.locator('.calc-draw-container .calc-play-event').first().textContent()).includes('Calavera'));
 for(const [kind,title] of [['corner','Corner kick · Opponent'],['full_time','Full-time']]){
  await page.evaluate(({kind,title})=>{calc.recommendations.result.lines[0].opponent_reply.ending={kind,title,detail:'Next match phase'};render();},{kind,title});
  assert.equal(await page.locator('.calc-draw-container .calc-reply-ending strong').textContent(),title);
 }
 assert(await page.locator('.calc-plan-step.reply').count()>0);
 assert.equal(await page.locator('#calc-draw-mode,#calc-draw-potential-0').count(),0);
 await page.screenshot({path:'test-output/live-adviser-reply.png',fullPage:true});
 await page.locator('[data-plan-side=human]').click();
 assert(await page.locator('.calc-advice-line').first().isVisible());
 assert.deepEqual(errors,[]);
 console.log('Live adviser: inline rankings, coordinate labels, board overlays, no scenario builder or modal; 1366/1050 layouts passed.');
}finally{await browser.close();}})().catch(e=>{console.error(e);process.exit(1)});
