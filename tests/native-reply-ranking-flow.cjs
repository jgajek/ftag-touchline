// Real Rust ranking bridge plus browser rendering, using an isolated captured match.
const fs=require('fs'),path=require('path'),assert=require('assert/strict');
const {execFileSync}=require('child_process'),{pathToFileURL}=require('url'),{chromium}=require('playwright');
const capture=JSON.parse(fs.readFileSync('tests/fixtures/native-ai-reply.json','utf8'));
const cli=path.resolve(process.env.FTAG_EVALUATE_CLI||'src-tauri/target/debug/examples/evaluate_turn.exe');
(async()=>{
 const browser=await chromium.launch({channel:'msedge',headless:true});
 try{
  const page=await browser.newPage({viewport:{width:1366,height:768}}),errors=[];
  let result,reads=0,calls=0;page.setDefaultTimeout(120000);page.on('pageerror',e=>errors.push(e.message));
  await page.exposeFunction('backendCall',(name,args)=>{
   if(name==='app_version')return 'test';if(name==='discover_saves')return [];
   if(name==='read_live_match'){reads++;return capture;}
   if(name==='evaluate_turn'){
    calls++;assert.deepEqual(args.nativeAiSnapshot,capture.native_ai_snapshot);
    result=JSON.parse(execFileSync(cli,[],{input:JSON.stringify({...args,options:{...args.options,replay_budget:100,beam_width:3,max_actions:4}}),encoding:'utf8',maxBuffer:30*1024*1024}));
    return result;
   }
   throw Error(name);
  });
  await page.addInitScript(()=>window.__TAURI__={core:{invoke:(n,a)=>window.backendCall(n,a)}});
  await page.goto(pathToFileURL(path.resolve('src/index.html')).href);
  await page.evaluate(()=>{calculateScene=()=>{};readCalculatorPenaltyAdvice=async()=>{};state.page='calculator';render();});
  await page.locator('#calc-evaluate').click();
  await page.locator('.calc-advice-line[open]').waitFor();
  assert.equal(calls,1);assert.equal(reads,2,'one press reads then verifies current game state');
  assert(result.lines.length>0);
  const replies=result.lines.map(l=>l.opponent_reply).filter(Boolean);
  assert(replies.length>0);assert(replies.every(r=>r.policy_samples===0),'native capture bypasses sampled reply policy');
  assert(replies.some(r=>r.native_ai.available),'at least one complete native reply');
  for(const r of replies.filter(r=>r.native_ai.available)){
   assert.equal(r.completed_probability,1);assert.equal(typeof r.native_ai.opponent_scores,'boolean');
   assert(r.example.length>0);assert.equal(r.example_probability,1);
  }
  const detail=page.locator('.calc-search-valuation').first();
  await detail.locator(':scope > summary').click();
  assert(await detail.locator('.calc-native-reply').isVisible());
  assert.match(await detail.textContent(),/Native opponent reply prediction|Native reply incomplete/);
  assert.match(await detail.textContent(),/Pressure/);
  assert.match(await detail.textContent(),/Motivation/);
  assert.doesNotMatch(await detail.textContent(),/Sampled policy only|not executable yet/);
  for(const width of [1366,1050]){await page.setViewportSize({width,height:768});assert(await page.locator('.calc-adviser-sidebar').evaluate(e=>e.scrollWidth<=e.clientWidth+2));}
  await page.setViewportSize({width:1366,height:768});await page.screenshot({path:'test-output/native-reply-ranking-ui.png'});
  assert.deepEqual(errors,[]);
  console.log('PASS: one press reads and verifies native state; Rust ranks complete native replies without sampling; named reply details render at 1366/1050px.');
 }finally{await browser.close();}
})().catch(e=>{console.error(e);process.exitCode=1;});
