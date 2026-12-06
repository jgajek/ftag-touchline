// Render actual residual-review DTOs through the app's existing components.
const fs=require('fs'),path=require('path'),assert=require('assert/strict');
const {pathToFileURL}=require('url'),{chromium}=require('playwright');
const prefix='residual-finishing-v1',pilot=process.argv.includes('--pilot');
(async()=>{
 const proof=pilot?{rows:fs.readdirSync('test-output').filter(n=>n.startsWith(prefix+'-')&&n.endsWith('-verified.json')).map(n=>JSON.parse(fs.readFileSync('test-output/'+n,'utf8')))}:JSON.parse(fs.readFileSync(`test-output/${prefix}-verification.json`,'utf8'));
 const browser=await chromium.launch({channel:'msedge',headless:true});
 try{
  let rendered=0;
  for(const row of proof.rows){
   const r=JSON.parse(fs.readFileSync(`test-output/${row.output}`,'utf8')),arm=r.arms.find(a=>a.kind==='residual'),review=arm.result.formation.finishing_reserve;
   if(!review.trial)continue;
   const page=await browser.newPage({viewport:{width:1050,height:1000}}),errors=[];
   page.on('pageerror',e=>errors.push(e.message));
   await page.addInitScript(()=>window.__TAURI__={core:{invoke:async n=>n==='discover_saves'?[]:'test'}});
   await page.goto(pathToFileURL(path.resolve('src/index.html')).href);
   await page.waitForFunction(()=>typeof calculatorPreparationAttackTradeoffs==='function');
   const boundary=await page.evaluate(({review,formation,inherited})=>{
    const box=document.createElement('section');box.id='finishing-fixture';box.style.cssText='width:min(560px,calc(100vw - 32px));padding:16px;background:#19283b;color:#eef5ff;font:14px/1.5 sans-serif';
    box.innerHTML=calculatorPreparationAttackTradeoffs(review,0,inherited,true);document.body.append(box);
    const evil=structuredClone(review);evil.trial.proposal.members[0].name='<img src=x onerror=alert(1)>';
    const safe=document.createElement('div');safe.innerHTML=calculatorPreparationAttackTradeoffs(evil,0,false,true);
    const unknown=structuredClone(review);unknown.trial.comparison=null;unknown.trial.selected=true;
    const old=calculatorFollowRefinementControl({human_side:0,follow:{scored:true,completed:1,formation:{directed_attack:formation.directed_attack}}});
    const actual=calculatorFollowRefinementControl({human_side:0,follow:{scored:true,completed:1,formation}});
    return {text:box.textContent,unknown:calculatorPreparationAttackTradeoffs(unknown,0,false,true),inherited:calculatorPreparationAttackTradeoffs(review,0,true,true),injections:safe.querySelectorAll('img,script').length,safe:safe.textContent,old,actual};
   },{review,formation:arm.result.formation,inherited:arm.inherited_broad});
   assert.match(boundary.text,/Finishing depth tradeoffs/);assert.match(boundary.text,/best completed plan after coordinated review/);
   assert.match(boundary.text,/unused budget/);for(const m of review.trial.proposal.members)assert(boundary.text.includes(m.name));
   if(review.trial.selected&&!arm.inherited_broad)assert.match(boundary.text,/Selected setup/);
   else assert.doesNotMatch(boundary.text,/Selected setup/);
   assert.doesNotMatch(boundary.inherited,/Selected setup/);assert.match(boundary.unknown,/Unscored/);assert.doesNotMatch(boundary.unknown,/Combined priority score/);
   assert.equal(boundary.injections,0);assert.match(boundary.safe,/<img src=x/);
   assert.doesNotMatch(boundary.old,/Finishing depth tradeoffs/);assert.match(boundary.actual,/Finishing depth tradeoffs/);
   await page.addStyleTag({content:'body>*:not(#finishing-fixture){display:none!important} #finishing-fixture{position:absolute;top:0;left:0;box-sizing:border-box}'});
   await page.locator('#finishing-fixture summary').click();
   assert(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth+2));
   if(rendered===0)await page.locator('#finishing-fixture').screenshot({path:`test-output/${prefix}-ui-${pilot?'pilot':'final'}.png`});
   await page.setViewportSize({width:600,height:1000});assert(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth+2));
   assert.deepEqual(errors,[]);await page.close();rendered++;
  }
  assert(rendered>=1);if(!pilot)assert.equal(proof.rows.length,6);
  console.log(`PASS: ${rendered} actual finishing-depth reviews (${pilot?'pilot':'full study'}), named participants, selection/inheritance, unknowns, escaping, legacy reports and 1050/600px layout.`);
 }finally{await browser.close();}
})().catch(e=>{console.error(e);process.exitCode=1;});
