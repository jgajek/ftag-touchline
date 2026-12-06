const assert=require('node:assert/strict'),fs=require('node:fs'),path=require('node:path');
const {chromium}=require('playwright');
(async()=>{
 const browser=await chromium.connectOverCDP('http://127.0.0.1:'+process.argv[2]);
 try {
  const page=browser.contexts()[0].pages()[0],errors=[];
  page.on('pageerror',e=>errors.push(e.message));
  await page.locator('#welcome-calculator').waitFor({state:'visible'});
  await page.evaluate(file=>loadSave(file),path.resolve('test-output/dlc3_single_1.original'));
  await page.waitForFunction(()=>roleOpponentPool?.data?.rng_settings);
  const poolProof=await page.evaluate(()=>({mode:roleOpponentPool.data.rng_settings.low_random,clubs:roleOpponentPool.data.opponents.length,valid:roleOpponentPool.data.opponents.every(c=>c.players.every(p=>Number.isInteger(p.ordinary_interception_potential)&&p.ordinary_interception_potential>0)),keeper:roleOpponentPool.data.opponents.every(c=>c.players.filter(p=>FTAGRules.classInfo(p).category==='G').every(p=>Number.isInteger(p.precision_goalkeeper_potential)))}));
  assert(poolProof.valid&&poolProof.keeper);assert(poolProof.clubs>0);
  const before=await page.evaluate(()=>JSON.stringify(state.save));
  await page.locator('[data-page="development"]').click();
  await page.locator('#role-tab-coverage').click();
  await page.locator('#role-matchup-opponent').waitFor({state:'visible'});
  assert.equal(await page.locator('#role-development-panel table').count(),0);
  assert.equal(await page.locator('.role-flex-section').first().locator(':scope > .role-flex-priorities > article').count(),3);
  assert.doesNotMatch(await page.locator('#role-development-panel').innerText(),/nominal|ungated|route families|raw Accuracy/);
  for(const width of [1366,1050]){
   await page.setViewportSize({width,height:900});
   assert(await page.locator('#main').evaluate(e=>e.scrollWidth<=e.clientWidth+2));
   await page.screenshot({path:`test-output/accuracy-investment-native-${width}.png`});
  }
  const opponent=await page.locator('#role-matchup-opponent option').last().getAttribute('value');
  await page.locator('#role-matchup-opponent').selectOption(opponent);
  assert.equal(await page.locator('[data-role-compare-opponent]').count(),1);
  assert.equal(await page.locator('[data-role-compare-opponent]').getAttribute('data-role-compare-opponent'),opponent);
  assert.equal(await page.evaluate(()=>JSON.stringify(state.save)),before);
  await page.locator('[data-role-compare-opponent]').click();
  await page.waitForFunction(id=>state.page==='calculator'&&calc.savedPreparation?.draft?.away===Number(id),opponent);
  await page.evaluate(()=>go('development'));
  await page.locator('[data-development-tab="advice"]').click();
  assert.equal(await page.locator('#role-development-panel table').count(),0);
  await page.locator('[data-development-tab="recruitment"]').click();
  await page.locator('#role-recruit-profile').selectOption('cannon');
  assert.equal(await page.locator('.role-skill-plan li').count(),3);
  assert(await page.locator('.pd-emphasis').isVisible());
  await page.locator('[data-development-tab="xp"]').click();
  await page.locator('[data-xp-matches="5"]').click();
  assert.equal(await page.locator('#pd-bulk-matches').inputValue(),'5');
  const name=await page.evaluate(()=>state.save.players[0].name);
  await page.locator('#pd-xp-search').fill(name);
  assert.equal(await page.locator('.pd-xp-player:visible').count(),1);
  await page.locator('.pd-xp-player:visible [data-role-open]').click();
  assert(await page.locator('#tab-learning').isVisible());
  await page.locator('#player-form [data-close="player-dialog"]').last().click();
  await page.locator('#pd-xp-search').fill('');
  assert.equal(await page.evaluate(()=>JSON.stringify(state.save)),before,'browsing and cancelling do not stage changes');
  for(const tab of ['advice','recruitment','xp']){
   await page.locator(`[data-development-tab="${tab}"]`).click();
   for(const width of [1366,1050]){
    await page.setViewportSize({width,height:900});
    assert(await page.locator('#main').evaluate(e=>e.scrollWidth<=e.clientWidth+2));
    await page.screenshot({path:`test-output/accuracy-investment-native-${tab}-${width}.png`});
   }
  }
  await page.locator('[data-xp-matches="5"]').click();
  await page.locator('#development-form button[type="submit"]').click();
  await page.waitForFunction(()=>state.save.players.filter(p=>p.development).every(p=>p.development.specialization_matches===5));
  assert(await page.evaluate(()=>dirtyCount()>0));
  assert.notEqual(await page.evaluate(()=>JSON.stringify(state.save)),before,'XP submit stages the requested bonus');
  await page.evaluate(()=>{state.save=clone(state.original);render();});
  assert.equal(await page.evaluate(()=>JSON.stringify(state.save)),before);
  await page.locator('[data-development-tab="coverage"]').click();
  // In-memory UI fixture: a trained forward with an unlocked Cannon Shot course.
  // This makes the named training action testable even though the source squad
  // consists of untrained players. Nothing is staged or written to disk.
  const player=await page.evaluate(()=>{
   window.squadUiOriginal=state.save;state.save=clone(state.save);
   const p=state.save.players[0];p.class=p.class2=FTAGRules.classCodes.indexOf('FW');p.class_star=2;
   p.skills=[{id:'',level:0,progress:null},{id:'',level:0,progress:null}];
   p.skill_plan=[{id:'skill_cannon_kick',months:12}];p.skill_caps=[3,3];
   render();return {id:p.id,name:p.name};
  });
  const training=page.locator(`[data-role-open="${player.id}"][data-role-tab="talents"]`).first();
  assert(await training.isVisible());
  assert((await training.locator('xpath=..').innerText()).includes(player.name));
  await page.setViewportSize({width:1366,height:900});
  await page.locator('#main').evaluate(e=>e.scrollTop=0);
  await page.screenshot({path:'test-output/development-ui-named-training-fixture.png'});
  await training.click();assert(await page.locator('#tab-talents').isVisible());
  await page.locator('#player-form [data-close="player-dialog"]').last().click();
  await page.evaluate(()=>{state.save=window.squadUiOriginal;delete window.squadUiOriginal;render();});
  assert.equal(await page.evaluate(()=>JSON.stringify(state.save)),before);
  assert.deepEqual(errors,[]);
  const result={errors,attribute_pool:poolProof,opponents:await page.locator('#role-matchup-opponent option').count(),named_training_action:true,xp_presets_and_search:true,xp_edit_cancel:true,xp_squad_staging:true,native_planner_handoff:true,readonly:true,widths:[1366,1050]};
  fs.writeFileSync('test-output/accuracy-investment-native-result.json',JSON.stringify(result,null,2)+'\n');
  console.log(JSON.stringify(result));
 }finally{await browser.close();}
})().catch(e=>{console.error(e);process.exitCode=1;});
