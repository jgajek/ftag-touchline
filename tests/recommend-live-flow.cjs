const fs=require('fs'),path=require('path'),assert=require('assert/strict');
const {spawn,execFileSync}=require('child_process'),{createInterface}=require('readline'),{pathToFileURL}=require('url'),{chromium}=require('playwright');
const clone=x=>JSON.parse(JSON.stringify(x));
let active=JSON.parse(fs.readFileSync('test-output/continuation-current.json','utf8').replace(/^\uFEFF/,''));
const native=spawn(path.resolve('src-tauri/target/release/examples/recommendation_session.exe'),[],{stdio:['pipe','pipe','pipe']});
const pending=[];let stderr='';native.stderr.on('data',d=>stderr+=d);
createInterface({input:native.stdout}).on('line',line=>{const q=pending.shift(),r=JSON.parse(line);if(r.Err)q.reject(Error(r.Err));else q.resolve(r.Ok);});
native.on('exit',code=>{while(pending.length)pending.shift().reject(Error('Native exit '+code+' '+stderr));});
const evaluate=input=>new Promise((resolve,reject)=>{pending.push({resolve,reject});native.stdin.write(JSON.stringify(input)+'\n');});
(async()=>{
 const browser=await chromium.launch({channel:'msedge',headless:true});
 try{
  const page=await browser.newPage({viewport:{width:1366,height:768}});page.setDefaultTimeout(120000);
  const errors=[];page.on('pageerror',e=>errors.push(e.message));
  let reads=0,evals=0,last,changeAt=0,failRead=false,warmMs;
  await page.exposeFunction('backendCall',async(n,a)=>{
   if(n==='app_version')return '0.18.0';if(n==='discover_saves')return [];
   if(n==='read_live_match'){
    reads++;if(failRead)throw Error('Test game unavailable');
    if(reads===changeAt){active=clone(active);active.contact_context.game.duration+=2;active.source='Updated planning position';}
    return clone(active);
   }
   if(n==='evaluate_turn'){evals++;last=await evaluate(a);return last;}
   if(n==='calculate_play')return JSON.parse(execFileSync(path.resolve('src-tauri/target/release/examples/calculate_play.exe'),[],{input:JSON.stringify(a.scene),encoding:'utf8'}));
   throw Error(n);
  });
  await page.addInitScript(()=>window.__TAURI__={core:{invoke:(n,a)=>window.backendCall(n,a)}});
  await page.goto(pathToFileURL(path.resolve('src/index.html')).href);await page.evaluate(()=>{state.page='calculator';render();});
  assert.equal(await page.locator('#calc-evaluate').isEnabled(),true,'one-click recommendation needs no prior import');
  assert.equal(await page.locator('#calc-analyze').isDisabled(),true);
  await page.locator('#calc-evaluate').click();
  await page.waitForFunction(()=>calc.searchBusy&&calc.drawSnapshot);
  assert.equal(await page.locator('#calc-evaluate').isDisabled(),true);
  await page.evaluate(()=>{evaluateCalculatorTurn();evaluateCalculatorTurn();});
  await page.locator('.calc-search-dialog[open]').waitFor();
  assert.equal(reads,2);assert.equal(evals,1,'duplicate presses do not dispatch more work');assert.equal(last.cache_hit,false);
  const first=clone(last);assert.ok(first.lines.some(l=>l.complete));
  assert.equal(await page.locator('#calc-evaluate').isEnabled(),true);
  await page.locator('[data-search-refresh]').click();await page.locator('.calc-search-dialog[open]').waitFor();
  assert.equal(evals,2);assert.equal(reads,4,'even cached requests read and verify the current game');assert.equal(last.cache_hit,true);warmMs=last.elapsed_ms;
  assert.match(await page.locator('.calc-search-dialog').textContent(),/result reused/);
  assert.ok(last.elapsed_ms<first.elapsed_ms,'unchanged capture avoids a new search');
  const cleaned=r=>{r=clone(r);delete r.cache_hit;delete r.elapsed_ms;return r;};assert.deepEqual(cleaned(last),cleaned(first));
  // Change the live state at verification: automatically refresh and evaluate it.
  changeAt=6;
  await page.locator('[data-search-refresh]').click();await page.locator('.calc-search-dialog[open]').waitFor();
  assert.equal(evals,4,'a changing position is searched again automatically');assert.equal(reads,7);assert.equal(last.cache_hit,false);
  assert.equal(await page.evaluate(()=>calc.contactContext.game.duration),active.contact_context.game.duration);
  assert.match(await page.locator('#calc-source').textContent(),/Updated planning position/);
  await page.screenshot({path:'test-output/recommend-live-flow.png'});
  await page.locator('[data-search-close]').click();failRead=true;
  await page.locator('#calc-evaluate').click();await page.waitForFunction(()=>!calc.searchBusy);
  assert.equal(await page.locator('.calc-search-dialog[open]').count(),0);assert.equal(await page.locator('#calc-evaluate').isEnabled(),true);
  assert.deepEqual(errors,[]);
  fs.writeFileSync('test-output/recommend-live-timings.json',JSON.stringify({first_ms:first.elapsed_ms,warm_ms:warmMs,cache_reused:true,reads,evals},null,2));
  console.log('PASS: one press imports and evaluates, duplicate guard, native exact-cache reuse, live-state verification/retry, repeat button and reader failure recovery.');
 }finally{await browser.close();native.stdin.end();}
})().catch(e=>{console.error(e);native.kill();process.exitCode=1;});
