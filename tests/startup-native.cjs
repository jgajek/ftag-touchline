const assert=require('node:assert/strict'),fs=require('node:fs'),path=require('node:path');
const {chromium}=require('playwright');
(async()=>{
 const browser=await chromium.connectOverCDP('http://127.0.0.1:'+process.argv[2]);
 try {
  const page=browser.contexts()[0].pages()[0],errors=[];
  page.on('pageerror',e=>errors.push(e.message));
  await page.locator('#welcome-calculator').waitFor({state:'visible'});
  const welcome=await page.evaluate(()=>({slots:state.slots.length,busy:state.busy,version:document.querySelector('#app-version').textContent}));
  const start=Date.now();
  await page.locator('#open-button').click();
  await page.locator('#open-dialog').waitFor({state:'visible'});
  const libraryMs=Date.now()-start;
  await page.locator('[data-close="open-dialog"]').click();
  const load=Date.now();
  const save=await page.evaluate(async file=>{await loadSave(file);return {team:state.save?.team,players:state.save?.players.length,busy:state.busy}},path.resolve('test-output/dlc3_single_1.original'));
  assert.equal(save.team,'Bytom');assert.equal(save.players,18);assert.equal(save.busy,false);
  const saveMs=Date.now()-load;
  await page.locator('[data-page="development"]').click();
  await page.locator('#role-tab-advice').waitFor({state:'visible'});
  assert.deepEqual(errors,[]);
  fs.writeFileSync('test-output/startup-fix-native-ui.json',JSON.stringify({welcome,libraryMs,saveMs,save,errors},null,2)+'\n');
  console.log(JSON.stringify({welcome,libraryMs,saveMs,save,errors}));
 }finally{await browser.close();}
})().catch(e=>{console.error(e);process.exitCode=1;});
