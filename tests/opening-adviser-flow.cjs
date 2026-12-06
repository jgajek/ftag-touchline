const fs=require('fs'),path=require('path'),assert=require('node:assert/strict');
const {pathToFileURL}=require('url'),{chromium}=require('playwright');
const read=p=>JSON.parse(fs.readFileSync(p,'utf8').replace(/^\uFEFF/,''));
const half=read('test-output/wojtyra-halftime-live.json');
half.halftime_advice=read('test-output/halftime-opening-advice.json');
(async()=>{const browser=await chromium.launch({channel:'msedge',headless:true});
 try{const page=await browser.newPage(),errors=[];page.on('pageerror',e=>errors.push(e.message));
  await page.exposeFunction('backendCall',async(name)=>{if(name==='app_version')return 'test';if(name==='discover_saves')return [];if(name==='read_live_match')return half;throw Error('Unexpected '+name);});
  await page.addInitScript(()=>window.__TAURI__={core:{invoke:(n,a)=>window.backendCall(n,a)}});
  await page.goto(pathToFileURL(path.resolve('src/index.html')).href);
  await page.evaluate(()=>{state.page='calculator';calc.searchPriority='energy';render();});await page.locator('#calc-evaluate').click();
  await page.getByRole('heading',{name:'Half-time advice',exact:true}).waitFor();
  const layouts=[];
  for(const width of [1050,1366]){
   await page.setViewportSize({width,height:720});
   assert(await page.getByText('First play:',{exact:true}).first().isVisible());
   assert(await page.getByText('Wojtyra → Andrzejczak',{exact:true}).isVisible());
   const size=await page.locator('#main').evaluate(e=>({w:e.clientWidth,sw:e.scrollWidth,h:e.clientHeight,sh:e.scrollHeight}));
   assert(size.sw<=size.w+2,JSON.stringify(size));assert(size.sh<=size.h+2,JSON.stringify(size));layouts.push({width,...size});
   await page.screenshot({path:`test-output/opening-adviser-${width}.png`});
  }
  await page.getByRole('tab',{name:'Manager talk',exact:true}).click();assert(await page.getByRole('heading',{name:'Manager talk',exact:true}).isVisible());
  await page.getByRole('tab',{name:'Opening forecast',exact:true}).click();
  await page.evaluate(()=>{calc.halftimeAdvice.opening.selected={...calc.halftimeAdvice.opening.selected,goals:[0,1],complete:true};render();});
  assert(await page.locator('.calc-consequence-goal-allowed').isVisible());
  await page.evaluate(()=>{calc.halftimeAdvice.opening.selected={...calc.halftimeAdvice.opening.selected,goals:[0,0],complete:false,stop:'Setup decision next'};render();});
  assert.equal(await page.locator('.calc-opening-forecast').first().getByText('No goal in this opening',{exact:true}).count(),0);
  assert(await page.getByText('Set-piece setup next · refresh after placements',{exact:true}).first().isVisible());
  await page.evaluate(()=>{calc.halftimeAdvice=null;document.getElementById('main').innerHTML=calculatorAdviceSteps([{name:'Forward',action:'precision',target:[11,3],outcome:'Saved',draws:[[5,10],[3,8]],draw_labels:['Shot vs goalkeeper','Rebound'],contacts:[]}],{scene:{players:[]}},0);});
  const rolls=page.locator('.calc-step-rolls');assert(await rolls.isVisible());assert.match(await rolls.innerText(),/5 : 10.*3 : 8/);assert.match(await rolls.getAttribute('title'),/Shot vs goalkeeper: 5 vs 10/);
  assert.equal(await page.evaluate(()=>calculatorStepRolls({draws:[]})),'');
  assert.deepEqual(errors,[]);fs.writeFileSync('test-output/opening-adviser-ui-result.json',JSON.stringify({passed:true,layouts,errors},null,2));console.log('PASS opening forecast, substitutions, manager tab, goal badge, setup boundary and compact layout');
 }finally{await browser.close();}
})().catch(e=>{console.error(e);process.exitCode=1;});
