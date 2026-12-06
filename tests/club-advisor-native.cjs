const fs=require('node:fs'),path=require('node:path'),assert=require('node:assert/strict'),{chromium}=require('playwright');
(async()=>{const browser=await chromium.connectOverCDP(process.env.FTAG_CDP_WS||'http://127.0.0.1:'+process.argv[2]);try{
 const page=browser.contexts()[0].pages()[0],errors=[],views=[];page.on('pageerror',e=>errors.push(e.message));
 await page.evaluate(file=>loadSave(file,{discard:true}),path.resolve('test-output/club-advisor-test-save.original'));
 assert.equal(await page.evaluate(()=>invoke('app_version')),'0.22.0');
 const baseline=await page.evaluate(()=>JSON.stringify(state.save));
 await page.getByRole('tab',{name:'Contracts & Transfers',exact:true}).click();
 await page.getByRole('heading',{name:'Recommended next actions',exact:true}).waitFor();
 const inputs=await page.evaluate(()=>({players:clubAdvisorState.data.scanned_players,targets:clubAdvisorState.data.targets.length,window:clubAdvisorState.data.window_open,resources:clubAdvisorState.data.resources,date:clubAdvisorState.data.date,types:[...new Set(clubAdvisorState.data.targets.map(t=>t.source))]}));
 assert(inputs.players>1000&&inputs.targets>0);assert(inputs.types.includes('Transfer market'));
 for(const viewport of [{width:1050,height:720},{width:1366,height:900}]){await page.setViewportSize(viewport);
  for(const tab of ['actions','contracts','sales','targets','investment','budget']){await page.locator('.ca-tabs [data-ca-tab='+tab+']').click();
   const layout=await page.locator('#main').evaluate(e=>({w:e.clientWidth,h:e.clientHeight,sw:e.scrollWidth,sh:e.scrollHeight}));views.push({tab,width:viewport.width,...layout});
  }
 }
 await page.locator('.ca-tabs [data-ca-tab=actions]').click();
 await page.screenshot({path:'test-output/club-advisor-native.png'});
 assert.equal(await page.evaluate(()=>JSON.stringify(state.save)),baseline);
 assert.equal(await page.evaluate(()=>dirtyCount()),0);
 assert.deepEqual(views.filter(v=>v.sw>v.w+2||v.sh>v.h+2),[]);
 assert.deepEqual(errors,[]);
 const ms=await page.evaluate(()=>{const t=performance.now();clubAdvisorRecalculate();return performance.now()-t;});
 assert(ms<2000);
 const report={source_override:false,live_game_accessed:false,readonly:true,inputs,views,analysis_ms:ms,errors};
 fs.writeFileSync('test-output/club-advisor-native-result.json',JSON.stringify(report,null,2));console.log(JSON.stringify({...report,views:views.length}));
}finally{await browser.close();}})().catch(e=>{console.error(e);process.exitCode=1;});
