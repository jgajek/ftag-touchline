// Tactical evidence must remain readable and escaped in the real app renderer.
const fs=require('fs'),path=require('path'),assert=require('assert/strict');
const {pathToFileURL}=require('url'),{chromium}=require('playwright');
(async()=>{
 const browser=await chromium.launch({channel:'msedge',headless:true});
 try{
  const page=await browser.newPage();
  await page.addInitScript(()=>window.__TAURI__={core:{invoke:async name=>name==='app_version'?'test':name==='discover_saves'?[]:Promise.reject(Error(name))}});
  await page.goto(pathToFileURL(path.resolve('src/index.html')).href);
  await page.waitForFunction(()=>typeof calculatorPreparationMatchup==='function');
  const result=await page.evaluate(()=>{
   const box=document.createElement('div');
   const matchup={shape:[1,4,3,3],opponent_shape:[1,5,2,3],reasoning:[{
    objective:'Defend',route:'head_play_l',players:['<img src=x onerror=alert(1)>','Header'],
    advice:'Compare aerial defenders and goalkeeper Playing Out. <script>bad()</script>'
   },{objective:'Build',route:'ordinary_finishing',players:['<b>Finisher</b>'],advice:'The starting positions need at least 3 ordinary ground passes. This does not guarantee delivery.'}]};
   box.innerHTML=calculatorPreparationMatchup({matchup});
   const current={text:box.textContent,injected:box.querySelectorAll('script,img').length};
   delete matchup.reasoning;box.innerHTML=calculatorPreparationMatchup({matchup});
   return {...current,legacy:box.textContent};
  });
  assert.equal(result.injected,0);
  assert.match(result.text,/Tactical reasoning/);
  assert.match(result.text,/Defend: crosses and headed finishes/);
  assert.match(result.text,/Playing Out/);
  assert.match(result.text,/<img src=x/);
  assert.match(result.text,/Build: ordinary shooting and supply/);
  assert.match(result.text,/<b>Finisher<\/b>/);
  assert.match(result.text,/at least 3 ordinary ground passes/);
  assert.doesNotMatch(result.text,/ordinary_finishing/);
  assert.doesNotMatch(result.legacy,/Tactical reasoning/);
  console.log('PASS: route-specific tactical reasoning renders safely; older plans remain supported.');
 }finally{await browser.close();}
})().catch(e=>{console.error(e);process.exitCode=1;});
