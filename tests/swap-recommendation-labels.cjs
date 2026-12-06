// Rendering contract; native turn_simplify tests verify replay, XP and swap metadata.
const fs=require('fs'),path=require('path'),assert=require('assert/strict'),{execFileSync}=require('child_process'),{pathToFileURL}=require('url'),{chromium}=require('playwright');
const capture=JSON.parse(fs.readFileSync('tests/fixtures/cross-live-header.json','utf8')),s=capture.scene,r=capture.snapshot,a=s.players.find(p=>p.id===s.actor),team=a.team;
s.receiver??=null;
const context={players:{},restarts:[0,1].map(i=>({ball_slot:i===team?s.actor%100-1:-1,turns_remaining:i===team?3:0,corner:false,throw_in:false,free_kick:false})),ball_hand:false,ball_head:false};
const result={human_team:team,initial_points:3,initial_phase:null,replays:1,pruned:0,rejected_replays:0,rejected_reasons:[],budget_exhausted:false,warnings:[],lines:[{complete:true,stop:'Opponent turn',goals:team===0?[1,0]:[0,1],ball_owner:null,score:100,steps:[{actor:s.actor,name:a.name,action:'swap',receiver_name:'Teammate <img src=x onerror=window.badLabel=1>',positional_xp_gain:2,target:s.target,receiver:s.receiver||null,outcome:capture.observed.outcome,points_remaining:0,draws:[],draw_labels:['Crosser · delivery','Header <img src=x onerror="window.badLabel=1"> · header','Keeper · goalkeeper']}]}]};
(async()=>{const browser=await chromium.launch({channel:'msedge',headless:true});try{
 const page=await browser.newPage({viewport:{width:1366,height:768}}),errors=[];page.on('pageerror',e=>errors.push(e.message));
 await page.exposeFunction('backendCall',(n,args)=>{if(n==='app_version')return '0.14.0';if(n==='discover_saves')return [];if(n==='evaluate_turn')return result;if(n==='calculate_play')return JSON.parse(execFileSync(path.resolve('src-tauri/target/release/examples/calculate_play.exe'),[],{input:JSON.stringify(args.scene),encoding:'utf8'}));throw Error(n);});
 await page.addInitScript(()=>window.__TAURI__={core:{invoke:(n,a)=>window.backendCall(n,a)}});await page.goto(pathToFileURL(path.resolve('src/index.html')).href);
 await page.evaluate(({s,r,c})=>{state.page='calculator';calc.scene=s;calc.contactContext=c;calc.drawSnapshot=r;calc.selected=s.actor;render();},{s,r,c:context});
 const before=await page.evaluate(()=>JSON.stringify({context:calc.contactContext,snapshot:calc.drawSnapshot}));
 await page.locator('#calc-analyze').click();await page.waitForSelector('.calc-search-dialog[open]');
 const text=await page.locator('.calc-search-lines').textContent();assert.ok(text.includes('↔ Teammate <img src=x onerror=window.badLabel=1> · Swap positions'));assert.match(text,/\+2.0 positional XP/);assert.doesNotMatch(await page.locator('ol > li > div').textContent(),/ → [A-L][1-7]/);
 assert.equal(await page.locator('.calc-search-line img').count(),0);assert.equal(await page.evaluate(()=>window.badLabel),undefined);
 for(const width of [1366,1050]){await page.setViewportSize({width,height:768});assert(await page.locator('.calc-search-dialog').evaluate(e=>e.scrollWidth<=e.clientWidth+2));}
 await page.screenshot({path:'test-output/swap-recommendation-labels-ui.png'});
 await page.locator('[data-search-preview="0"]').click();await page.waitForSelector('.calc-search-dialog',{state:'detached'});
 assert.equal(await page.evaluate(()=>JSON.stringify({context:calc.contactContext,snapshot:calc.drawSnapshot})),before);assert.deepEqual(errors,[]);
 console.log('PASS: swap names, escaped recipient, step XP, compact rendering and non-mutating preview');
}finally{await browser.close();}})().catch(e=>{console.error(e);process.exitCode=1;});
