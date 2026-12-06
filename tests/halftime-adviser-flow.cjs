const fs=require('fs'),path=require('path'),assert=require('node:assert/strict');
const {pathToFileURL}=require('url'),{chromium}=require('playwright');
const read=p=>JSON.parse(fs.readFileSync(p,'utf8').replace(/^\uFEFF/,''));
const half=read('test-output/live-halftime-advisor-fixed.json');
(async()=>{const browser=await chromium.launch({channel:'msedge',headless:true});
 try{const page=await browser.newPage({viewport:{width:1050,height:720}}),calls=[],errors=[];let phase='half';
  page.on('pageerror',e=>errors.push(e.message));
  await page.exposeFunction('backendCall',async(name)=>{
   calls.push(name);if(name==='app_version')return 'test';if(name==='discover_saves')return [];
   if(name==='read_live_match'){
    const v=structuredClone(half);
    if(phase==='play'){delete v.halftime_advice;v.contact_context.turn_state.terminated=false;v.contact_context.turn_state.period=2;}
    return v;
   }
   if(name==='calculate_play')return {legal:false,reason:'Test second-half position',notes:[]};
   throw Error('Unexpected backend command '+name);
  });
  await page.addInitScript(()=>window.__TAURI__={core:{invoke:(n,a)=>window.backendCall(n,a)}});
  await page.goto(pathToFileURL(path.resolve('src/index.html')).href);
  await page.evaluate(()=>{state.page='calculator';render();});
  await page.locator('#calc-evaluate').click();
  await page.getByRole('heading',{name:'Half-time advice',exact:true}).waitFor();
  assert(await page.getByText('Keep the current XI.',{exact:false}).isVisible());
  assert(await page.getByRole('heading',{name:'Manager talk',exact:true}).isVisible());
  assert(!calls.some(n=>/evaluate_turn|evaluate_match_policy|forecast_play|calculate_play/.test(n)));
  await page.evaluate(()=>{calc.halftimeAdvice.fatigue=[{name:'Wojtyra',energy:48,reason:'Keep for now under this priority. Andrzejczak has 100 energy but a lower current role score. Choose Conserve energy priority to give rest more weight.'}];render();});
  assert(await page.getByText('Wojtyra · 48 energy',{exact:true}).isVisible());
  assert(await page.getByText('No substitution selected under this priority.',{exact:true}).isVisible());
  assert(await page.getByText(/Andrzejczak has 100 energy/).isVisible());
  const fatigueSize=await page.locator('#main').evaluate(e=>({h:e.clientHeight,sh:e.scrollHeight}));assert(fatigueSize.sh<=fatigueSize.h+2,JSON.stringify(fatigueSize));
  await page.evaluate(()=>{calc.halftimeAdvice.substitutions=[{outgoing_name:'Tired player',incoming_name:'Fresh reserve',outgoing_energy:35,incoming_energy:95,reason:'Rest a tired player while retaining role coverage'}];render();});
  assert(await page.getByText('Tired player → Fresh reserve',{exact:true}).isVisible());
  await page.locator('#calc-halftime-priority').selectOption('player_development');await page.waitForFunction(()=>calc.searchPriority==='player_development'&&!!calc.halftimeAdvice);assert.equal(await page.locator('#calc-halftime-priority').inputValue(),'player_development');
  const size=await page.locator('#main').evaluate(e=>({w:e.clientWidth,sw:e.scrollWidth,h:e.clientHeight,sh:e.scrollHeight}));
  assert(size.sw<=size.w+2);assert(size.sh<=size.h+2,JSON.stringify(size));
  phase='play';await page.locator('#calc-live').click();
  await page.waitForFunction(()=>!calc.halftimeAdvice);
  assert.equal(await page.getByRole('heading',{name:'Half-time advice',exact:true}).count(),0);
  assert(await page.locator('#calc-pitch').isVisible());
  assert.deepEqual(errors,[]);console.log('PASS: halftime read, substitutions, manager options, compact layout, no field search, second-half transition');
 }finally{await browser.close();}
})().catch(e=>{console.error(e);process.exitCode=1;});
