const fs=require('fs'),path=require('path'),assert=require('assert/strict'),crypto=require('crypto');
const {pathToFileURL}=require('url'),{chromium}=require('playwright');
const prefix='direct-finishing-skills-v1';
const final=process.argv.includes('--final');
(async()=>{
 const study=JSON.parse(fs.readFileSync(`test-output/${prefix}-verification.json`,'utf8'));
 const browser=await chromium.launch({channel:'msedge',headless:true});
 try{
  for(const row of study.rows){
   const r=JSON.parse(fs.readFileSync(`test-output/${row.output}`,'utf8'));
   const page=await browser.newPage({viewport:{width:1050,height:1000}}),errors=[];page.on('pageerror',e=>errors.push(e.message));
   await page.addInitScript(()=>window.__TAURI__={core:{invoke:async n=>n==='discover_saves'?[]:'test'}});
   await page.goto(pathToFileURL(path.resolve('src/index.html')).href);
   await page.waitForFunction(()=>typeof calculatorPreparationFinishingSkills==='function');
   const boundary=await page.evaluate(m=>{
    const fixture=document.createElement('div');fixture.id='skill-fixture';fixture.style.cssText='width:min(560px,calc(100vw - 32px));padding:16px;background:#19283b;color:#eef5ff;font:14px/1.5 sans-serif';fixture.innerHTML=calculatorPreparationFinishingSkills(m);document.body.append(fixture);
    const old={...m};delete old.finishing_skills;delete old.opponent_finishing_skills;delete old.finishing_skill_issues;
    const sample=structuredClone((m.finishing_skills||m.opponent_finishing_skills)[0]);sample.name='<img src=x onerror=alert(1)>';sample.keeper_name='<script>bad()</script>';
    const box=document.createElement('div');box.innerHTML=calculatorPreparationFinishingSkills({finishing_skills:[sample]});
    const gates={};for(const gate of ['weakness_success','motivation_skip','other_luck_stop']){const s=structuredClone(sample);s.budget.gate=gate;gates[gate]=calculatorPreparationFinishingSkills({finishing_skills:[s]});}
    const permitted=structuredClone(sample);permitted.geometry_available=true;permitted.keeper_on_goal=true;
    return {text:fixture.textContent,legacy:calculatorPreparationMatchup({matchup:old}),integrated:calculatorPreparationMatchup({matchup:m}),injections:box.querySelectorAll('img,script').length,safe:box.textContent,gates,permitted:calculatorPreparationFinishingSkills({finishing_skills:[permitted]}),issue:calculatorPreparationFinishingSkills({finishing_skill_issues:['No captured goalkeeper']})};
   },r.matchup);
   const all=[...(r.matchup.finishing_skills||[]),...(r.matchup.opponent_finishing_skills||[])];
   for(const s of all){assert(boundary.text.includes(s.name));assert(boundary.text.includes(s.keeper_name));}
   assert.match(boundary.text,/Conditional current-state/);assert.match(boundary.text,/not executable deliveries or goal forecasts/);
   if(all.some(s=>s.budget.gate==='motivation_stop'))assert.match(boundary.text,/Motivation stops/);
   if(all.some(s=>s.budget.gate==='no_attempts'))assert.match(boundary.text,/removes all nominal attempts/);
   assert.match(boundary.integrated,/calc-finishing-skills/);assert.doesNotMatch(boundary.legacy,/calc-finishing-skills/);
   assert.equal(boundary.injections,0);assert.match(boundary.safe,/<img src=x/);
   assert.match(boundary.gates.weakness_success,/Weakness overrides/);assert.match(boundary.gates.motivation_skip,/Motivation skips/);assert.match(boundary.gates.other_luck_stop,/modifier stops/);
   assert.match(boundary.permitted,/possession and turn legality still need checking/);assert.match(boundary.issue,/No captured goalkeeper/);
   await page.addStyleTag({content:'body>*:not(#skill-fixture){display:none!important} #skill-fixture{position:absolute;top:0;left:0;box-sizing:border-box}'});
   assert(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth+2));
   if(row===study.rows[0])await page.locator('#skill-fixture').screenshot({path:`test-output/${prefix}-ui${final?'-final':''}.png`});
   await page.setViewportSize({width:600,height:1000});assert(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth+2));
   assert.deepEqual(errors,[]);await page.close();
  }
  assert.equal(study.rows.length,4);const proof=`test-output/${prefix}-ui${final?'-final':''}-verification.json`;assert(!fs.existsSync(proof));
  fs.writeFileSync(proof,JSON.stringify({contexts:4,frontend_sha256:crypto.createHash('sha256').update(fs.readFileSync('src/calculator-preparation.js')).digest('hex')}));
  console.log('PASS: four source-backed skill/counter displays, named actors/keepers, nominal attempts versus current gates, geometry caveats, legacy reports, escaping, issue fallback and 1050/600px layout.');
 }finally{await browser.close();}
})().catch(e=>{console.error(e);process.exitCode=1;});
