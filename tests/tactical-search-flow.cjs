// Native capture regression for the one-point Arak position that recommended swaps.
const fs=require('fs'),path=require('path'),assert=require('assert/strict');
const {execFileSync}=require('child_process'),{pathToFileURL}=require('url'),{chromium}=require('playwright');
const c=JSON.parse(fs.readFileSync('tests/fixtures/one-ap-scoring-search.json','utf8'));
const capture={scene:c.scene,draw_snapshot:c.snapshot,contact_context:c.context,source:'Captured one-point regression',notices:[]};
(async()=>{
 const browser=await chromium.launch({channel:'msedge',headless:true});
 try{
  const page=await browser.newPage({viewport:{width:1366,height:768}});page.setDefaultTimeout(120000);
  const errors=[];page.on('pageerror',e=>errors.push(e.message));let result,reads=0;
  await page.exposeFunction('backendCall',(n,a)=>{
   if(n==='app_version')return '0.18.1';if(n==='discover_saves')return [];
   if(n==='read_live_match'){reads++;return capture;}
   if(n==='evaluate_turn')return result=JSON.parse(execFileSync(path.resolve('src-tauri/target/release/examples/evaluate_turn.exe'),[],{input:JSON.stringify(a),encoding:'utf8',maxBuffer:20*1024*1024}));
   if(n==='calculate_play')return JSON.parse(execFileSync(path.resolve('src-tauri/target/release/examples/calculate_play.exe'),[],{input:JSON.stringify(a.scene),encoding:'utf8'}));
   throw Error(n);
  });
  await page.addInitScript(()=>window.__TAURI__={core:{invoke:(n,a)=>window.backendCall(n,a)}});
  await page.goto(pathToFileURL(path.resolve('src/index.html')).href);await page.evaluate(()=>{state.page='calculator';render();});
  await page.locator('#calc-evaluate').click();await page.locator('.calc-search-dialog[open]').waitFor();
  assert.equal(reads,2,'one click captures and checks the live state');
  assert.deepEqual(result.lines[0].goals,[1,0]);assert.deepEqual(result.lines[1].goals,[1,0]);
  assert.equal(result.lines[0].steps[0].name,'Arak');
  assert.deepEqual(new Set(result.lines.slice(0,2).map(l=>l.steps[0].action)),new Set(['precision','power']));
  assert.equal(result.positioning_replays,0);assert.equal(result.rejected_replays,0);assert.ok(result.replays<50);
  assert.match(await page.locator('.calc-search-dialog').textContent(),/tactical \/ 0 positioning/);
  assert.deepEqual(errors,[]);
  await page.screenshot({path:'test-output/tactical-scoring-recommendation.png'});
  fs.writeFileSync('test-output/tactical-scoring-recommendation.json',JSON.stringify(result,null,2));
  console.log('PASS: one-click native analysis ranks both Arak scoring shots ahead of swaps; '+result.replays+' tactical replays.');
 }finally{await browser.close();}
})().catch(e=>{console.error(e);process.exitCode=1;});
