const fs=require('fs'),path=require('path'),assert=require('assert/strict'),{execFileSync}=require('child_process'),{pathToFileURL}=require('url'),{chromium}=require('playwright');
const base=JSON.parse(fs.readFileSync('test-output/ordinary-shots-live.json','utf8'));

function backend(n,a){return JSON.parse(execFileSync(path.resolve('src-tauri/target/release/examples/'+n+'.exe'),[],{input:JSON.stringify(n==='calculate_play'?a.scene:a),encoding:'utf8',maxBuffer:30*1024*1024}));}
(async()=>{const browser=await chromium.launch({...(process.env.FTAG_TEST_BROWSER?{executablePath:process.env.FTAG_TEST_BROWSER}:{channel:'msedge'}),headless:true});try{
 const live=structuredClone(base),s=live.scene,c=live.contact_context;s.actor=108;s.ball=108;s.action='header_clearance';s.target=[6,6];
 for(const r of c.restarts)Object.assign(r,{first_move:false,free_kick:false,corner:false,throw_in:false,goal_kick:false,phase:null});
 c.restarts[0].turns_remaining=0;c.restarts[0].ball_slot=-1;c.restarts[1].turns_remaining=2;c.restarts[1].ball_slot=7;
 c.ball_hand=false;c.ball_head=true;c.ball_reflect=null;c.ball_position=[6,4];
 for(const n of Object.values(c.players))n.unavailable=false;
 let result;const errors=[];const page=await browser.newPage({viewport:{width:1366,height:768}});page.on('pageerror',e=>errors.push(e.message));
 await page.exposeFunction('backendCall',(n,a)=>{if(n==='app_version')return '0.14.0';if(n==='discover_saves')return [];if(n==='read_live_match')return live;if(['calculate_play','forecast_play','forecast_draws'].includes(n)){const r=backend(n,a);if(n==='forecast_play')result=r;return r;}throw Error(n);});
 await page.addInitScript(()=>window.__TAURI__={core:{invoke:(n,a)=>window.backendCall(n,a)}});
 await page.goto(pathToFileURL(path.resolve('src/index.html')).href);await page.evaluate(()=>{state.page='calculator';render();});
 await page.evaluate(()=>document.querySelector('#calc-live').onclick());
 await page.evaluate(()=>{calc.scene.action='header_clearance';calc.scene.target=[6,6];calc.panel='draw';calc.menu=true;render();});
 await page.waitForFunction(()=>document.querySelector('#calc-draw-result .calc-cross-replay strong')?.textContent==='Header cleared into space',{timeout:30000});
 assert.equal(await page.locator('[data-calc-play="header_clearance"]').count(),1);
 assert.equal(result.ball_owner,null);assert.deepEqual(result.ball_position,[6,6]);
 assert.equal(result.contact_context.ball_head,false);assert.equal(result.contact_context.restarts[1].turns_remaining,1);
 assert.equal(result.raw.length,1);assert.ok(result.players.find(p=>p.id===108).energy<live.scene.players.find(p=>p.id===108).energy);
 assert.deepEqual(errors,[]);await page.screenshot({path:'test-output/header-clearance-ui.png'});
 await page.evaluate(()=>{calc.contactContext.ball_head=false;render();});
 assert.equal(await page.locator('[data-calc-play="header_clearance"]').count(),0);
 console.log('Header clearance UI passed with actual Rust forecast: target menu, seeded draw, loose ball, energy, action point and aerial restriction.');
}finally{await browser.close();}})().catch(e=>{console.error(e);process.exitCode=1;});
