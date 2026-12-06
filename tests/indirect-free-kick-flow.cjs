const fs=require('fs'),path=require('path'),assert=require('assert/strict');
const {execFileSync}=require('child_process'),{pathToFileURL}=require('url'),{chromium}=require('playwright');
const fixture=JSON.parse(fs.readFileSync('tests/fixtures/indirect-free-kick-search.json','utf8'));
const live={scene:fixture.scene,draw_snapshot:fixture.snapshot,contact_context:fixture.context,source:'Captured indirect free kick',notices:[]};
const cli=n=>path.resolve('src-tauri/target/release/examples/'+n+'.exe');
(async()=>{
 const browser=await chromium.launch({channel:'msedge',headless:true});
 try{
  const page=await browser.newPage({viewport:{width:1366,height:768}}),errors=[];
  page.setDefaultTimeout(120000);page.on('pageerror',e=>errors.push(e.message));
  let result,reads=0;
  await page.exposeFunction('backendCall',(n,a)=>{
   if(n==='app_version')return '0.18.5';if(n==='discover_saves')return [];
   if(n==='read_live_match'){reads++;return live;}
   if(n==='evaluate_turn')return result=JSON.parse(execFileSync(cli(n),[],{input:JSON.stringify(a),encoding:'utf8',maxBuffer:20*1024*1024}));
   if(n==='calculate_play')return JSON.parse(execFileSync(cli(n),[],{input:JSON.stringify(a.scene),encoding:'utf8'}));
   throw Error(n);
  });
  await page.addInitScript(()=>window.__TAURI__={core:{invoke:(n,a)=>window.backendCall(n,a)}});
  await page.goto(pathToFileURL(path.resolve('src/index.html')).href);
  await page.evaluate(()=>{state.page='calculator';render();});
  await page.locator('#calc-evaluate').click();
  await page.locator('.calc-search-dialog[open]').waitFor();
  assert.equal(reads,2,'one press imports the free kick and checks capture stability');
  assert.equal(result.human_team,1);assert.equal(result.initial_points,3);
  assert(result.lines.length>0&&result.lines.every(l=>l.complete),'captured free kick yields completed recommendations');
  assert(result.lines.every(l=>l.steps[0].actor===fixture.scene.ball));
  assert.equal(await page.locator('.calc-search-line').count(),result.lines.length);
  assert.doesNotMatch(await page.locator('.calc-search-dialog').textContent(),/no readable planning state|unsupported native roster value/i);
  assert.deepEqual(await page.evaluate(()=>calc.contactContext),fixture.context,'recommendation leaves the captured state untouched');
  await page.screenshot({path:'test-output/indirect-free-kick-recommendation.png'});
  assert.deepEqual(errors,[]);
  console.log('PASS: one-click indirect free-kick import, complete native recommendations, stable capture and unchanged inputs.');
 }finally{await browser.close();}
})().catch(e=>{console.error(e);process.exitCode=1;});
