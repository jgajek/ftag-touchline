const fs=require('fs'),path=require('path'),assert=require('assert/strict');
const {execFileSync}=require('child_process'),{pathToFileURL}=require('url'),{chromium}=require('playwright');
const fixture=JSON.parse(fs.readFileSync('tests/fixtures/loose-ball-search.json','utf8'));
const live={scene:fixture.scene,draw_snapshot:fixture.snapshot,contact_context:fixture.context,source:'Captured loose-ball turn',notices:[]};
const cli=n=>path.resolve('src-tauri/target/release/examples/'+n+'.exe');
(async()=>{
 const browser=await chromium.launch({channel:'msedge',headless:true});
 try{
  const page=await browser.newPage({viewport:{width:1366,height:768}}),errors=[];
  page.setDefaultTimeout(120000);page.on('pageerror',e=>errors.push(e.message));
  let result,reads=0;
  await page.exposeFunction('backendCall',(n,a)=>{
   if(n==='app_version')return '0.18.6';if(n==='discover_saves')return [];
   if(n==='read_live_match'){reads++;return live;}
   if(n==='evaluate_turn')return result=JSON.parse(execFileSync(cli(n),[],{input:JSON.stringify(a),encoding:'utf8',maxBuffer:20*1024*1024}));
   if(n==='calculate_play')return JSON.parse(execFileSync(cli(n),[],{input:JSON.stringify(a.scene),encoding:'utf8'}));
   throw Error(n);
  });
  await page.addInitScript(()=>window.__TAURI__={core:{invoke:(n,a)=>window.backendCall(n,a)}});
  await page.goto(pathToFileURL(path.resolve('src/index.html')).href);
  await page.evaluate(()=>{state.page='calculator';render();});
  await page.locator('#calc-live').click();await page.locator('.calc-loose-ball').waitFor();
  assert.equal(await page.locator('.calc-loose-ball').getAttribute('transform'),'translate(642,32)');
  assert.equal(await page.locator('.calc-footballer.ball-owner').count(),0);
  assert.equal(await page.locator('#calc-action').inputValue(),'move');
  assert.equal(await page.evaluate(()=>calculatorBallPlayer()),null);
  assert.doesNotMatch(await page.evaluate(()=>calculatorHoverInfo(calc.scene.actor)),/Ball carrier/);
  await page.locator('#calc-evaluate').click();await page.locator('.calc-search-dialog[open]').waitFor();
  assert.equal(reads,3);assert(result.lines.length>0);
  assert(result.lines.every(l=>l.complete&&l.steps[0].action==='move'&&l.steps[0].outcome==='Loose ball collected'));
  assert.deepEqual(await page.evaluate(()=>calc.contactContext),fixture.context);
  assert.equal(await page.evaluate(()=>calculatorBallPlayer()),null,'reviewing a forecast does not move the real ball');
  await page.screenshot({path:'test-output/loose-ball-recommendation.png'});
  assert.deepEqual(errors,[]);
  console.log('PASS: live loose-ball marker, no false carrier, one-click collection sequences and unchanged capture.');
 }finally{await browser.close();}
})().catch(e=>{console.error(e);process.exitCode=1;});
