const assert=require('node:assert/strict'),fs=require('node:fs'),path=require('node:path');
const {chromium}=require('playwright');
(async()=>{const browser=await chromium.connectOverCDP('http://127.0.0.1:'+process.argv[2]);try{
 const page=browser.contexts()[0].pages()[0],errors=[];page.on('pageerror',e=>errors.push(e.message));
 await page.locator('#welcome-calculator').waitFor({state:'visible'});
 await page.evaluate(file=>loadSave(file),path.resolve('test-output/dlc3_single_1.original'));
 await page.locator('[data-page="imports"]').click();
 assert.equal(await page.locator('#nav [data-page="roster"],#nav [data-page="league"]').count(),0);
 await page.locator('#roster-provider').selectOption('local');
 await page.locator('#roster-file').setInputFiles({name:'native-roster.json',mimeType:'application/json',buffer:Buffer.from(JSON.stringify({club:'Import Preview FC',season:'UI validation',players:[{name:'Preview Keeper',surname:'Keeper',position:'GK'}]}))});
 await page.locator('#fetch-roster').click();await page.waitForFunction(()=>!state.busy);
 assert.equal(await page.evaluate(()=>dirtyCount()),0);
 assert.equal(await page.locator('#import-portraits').isChecked(),false);
 await page.locator('#stage-roster').click();await page.waitForFunction(()=>!state.busy);
 const playerIds=await page.evaluate(()=>edits().players.map(p=>p.id));assert.equal(playerIds.length,1);
 await page.locator('[data-import-scope="league"]').click();await page.locator('#load-domestic').click();await page.waitForFunction(()=>!state.busy);
 const pool=await page.evaluate(()=>({country:state.save.league.country,count:state.save.league.clubs.length,human:state.save.league.clubs.find(c=>c.id===state.save.league.human_team),clubs:state.save.league.clubs.filter(c=>c.id!==state.save.league.human_team)}));
 assert.equal(pool.human.name,'Import Preview FC');assert(pool.human.players.some(p=>p.id===playerIds[0]&&p.name==='Keeper'));
 const first=pool.clubs[0],second=pool.clubs.find(c=>c.level!==first.level);assert(second,'native source includes multiple divisions');
 const clubs=[first,second].map(c=>({name:c.name+' United',level:c.level,players:[{name:'Native Example',surname:'Example',position:'GK'}]}));
 await page.locator('#league-file').setInputFiles({name:'native-league.json',mimeType:'application/json',buffer:Buffer.from(JSON.stringify({country:pool.country,clubs}))});await page.waitForFunction(()=>!!state.leagueDraft);
 await page.locator('#fetch-league-rosters').click();await page.waitForFunction(()=>!state.busy);
 for(const width of [1366,1050]){await page.setViewportSize({width,height:900});await page.evaluate(()=>{$('#toast').className='';$('#main').scrollTop=0;});assert(await page.locator('#main').evaluate(e=>e.scrollWidth<=e.clientWidth+2));await page.screenshot({path:`test-output/unified-import-native-league-${width}.png`});}
 await page.locator('#stage-league').click();await page.locator('#stage-league-rosters').click();
 const changes=await page.evaluate(()=>({league:leagueDiff(),players:edits().players.length}));assert.equal(changes.league.length,2);assert(changes.league.every(c=>c.name.endsWith(' United')&&Object.keys(c.players).length===1));
 const preview=await page.evaluate(()=>invoke('preview_edits',{edits:edits()}));assert(preview);
 await page.locator('[data-import-scope="club"]').click();
 for(const width of [1366,1050]){await page.setViewportSize({width,height:900});await page.evaluate(()=>{$('#toast').className='';$('#main').scrollTop=0;});assert(await page.locator('#main').evaluate(e=>e.scrollWidth<=e.clientWidth+2));await page.screenshot({path:`test-output/unified-import-native-club-${width}.png`});}
 await page.locator('.import-staged [data-go="review"]').click();assert.equal(await page.evaluate(()=>state.page),'review');
 assert.deepEqual(errors,[]);
 const result={errors,domestic_clubs:pool.count,my_club_stage:true,late_league_load_sync:true,league_stage:true,roster_stage:true,native_edits_preview:true,review_handoff:true,source_save_written:false,widths:[1366,1050]};
 fs.writeFileSync('test-output/unified-import-native-result.json',JSON.stringify(result,null,2)+'\n');console.log(JSON.stringify(result));
}finally{await browser.close();}})().catch(e=>{console.error(e);process.exitCode=1;});
