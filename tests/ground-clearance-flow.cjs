const fs=require('fs'),path=require('path'),assert=require('assert/strict'),{execFileSync}=require('child_process'),{pathToFileURL}=require('url'),{chromium}=require('playwright');
const base=JSON.parse(fs.readFileSync('test-output/ordinary-shots-live.json','utf8'));

function backend(n,a){return JSON.parse(execFileSync(path.resolve('src-tauri/target/release/examples/'+n+'.exe'),[],{input:JSON.stringify(n==='calculate_play'?a.scene:a),encoding:'utf8',maxBuffer:30*1024*1024}));}

function fixture(kind){const live=structuredClone(base),s=live.scene,c=live.contact_context;
 s.actor=108;s.ball=108;s.action='clearance';s.target=kind==='corner'?[4,0]:kind==='short'?[8,0]:kind==='long'?[8,2]:[5,3];
 const actor=kind==='corner'?[0,0]:['short','long'].includes(kind)?[8,-1]:[8,3];
 const enemySquares=[];for(let x=5;x<=6;x++)for(let y=0;y<=6;y++)if(y!==3)enemySquares.push([x,y]);
 let own=0,enemy=0;
 for(const p of s.players){let at;if(p.id===108)at=actor;else if(p.id===101)at=[11,3];else if(p.team===1){at=[(kind==='corner'?10:1)+Math.floor(own/7)*(kind==='corner'?-1:1),own++%7];}else if(p.id===1)at=[0,3];else at=enemySquares[enemy++];
 p.x=at[0];p.y=at[1];c.players[p.id].position=at;if(c.players[p.id].attribute_model)c.players[p.id].attribute_model.position=at;
 }
 s.players.find(p=>p.id===108).abilities.skill_throw_in=kind==='long'?2:0;
 for(const r of c.restarts)Object.assign(r,{first_move:false,free_kick:false,corner:false,throw_in:false,goal_kick:false,phase:null});
 c.restarts[0].turns_remaining=0;c.restarts[0].ball_slot=-1;c.restarts[1].turns_remaining=2;c.restarts[1].ball_slot=7;
 c.restarts[1].corner=kind==='corner';c.restarts[1].throw_in=['short','long'].includes(kind);
 c.ball_hand=false;c.ball_head=false;c.ball_reflect=null;c.ball_position=actor;
 for(const n of Object.values(c.players))n.unavailable=false;
 live.draw_snapshot.balanced=false;live.draw_snapshot.generator.words.fill(0);live.draw_snapshot.generator.cursor=0;
 return live;}
(async()=>{const browser=await chromium.launch({...(process.env.FTAG_TEST_BROWSER?{executablePath:process.env.FTAG_TEST_BROWSER}:{channel:'msedge'}),headless:true});try{
 let live,result;const errors=[];const page=await browser.newPage({viewport:{width:1366,height:768}});page.on('pageerror',e=>errors.push(e.message));
 await page.exposeFunction('backendCall',(n,a)=>{if(n==='app_version')return '0.14.0';if(n==='discover_saves')return [];if(n==='read_live_match')return live;if(['calculate_play','forecast_play','forecast_draws'].includes(n)){const r=backend(n,a);if(n==='forecast_play')result=r;return r;}throw Error(n);});
 await page.addInitScript(()=>window.__TAURI__={core:{invoke:(n,a)=>window.backendCall(n,a)}});
 await page.goto(pathToFileURL(path.resolve('src/index.html')).href);await page.evaluate(()=>{state.page='calculator';render();});
 for(const kind of ['normal','corner','short','long']){live=fixture(kind);result=null;
 await page.evaluate(()=>document.querySelector('#calc-live').onclick());
 await page.evaluate(target=>{calc.scene.action='clearance';calc.scene.target=target;calc.panel='draw';calc.menu=true;render();},live.scene.target);
 await page.waitForFunction(()=>document.querySelector('#calc-draw-result .calc-cross-replay strong')?.textContent==='Ball cleared into space',null,{timeout:30000});
 assert.equal(await page.locator('[data-calc-play="clearance"]').count(),1,kind+' target menu');
 assert.equal(result.ball_owner,null);assert.deepEqual(result.ball_position,live.scene.target);
 assert.doesNotMatch(await page.locator('#calc-draw-result').textContent(),/Throw received|Lofted pass is on target/);
 assert.equal(result.contact_context.restarts[1].turns_remaining,1);
 assert.equal(result.raw.length,kind==='short'?0:2,kind+' native draw count');
 assert.ok(result.players.find(p=>p.id===108).energy<live.scene.players.find(p=>p.id===108).energy);
 await page.screenshot({path:'test-output/ground-clearance-'+kind+'-ui.png'});
 if(kind==='normal'){await page.evaluate(()=>{const mate=calc.scene.players.find(p=>p.id===109);mate.x=8;mate.y=2;render();});assert.equal(await page.locator('[data-calc-play="clearance"]').count(),0,'nearby outfield teammate suppresses fallback');}
 }
 assert.deepEqual(errors,[]);console.log('Four native-backed clearance UI cases passed: ordinary, corner, short throw fallback, long throw fallback; draw counts, target menu, energy, action points and pass suppression checked.');
}finally{await browser.close();}})().catch(e=>{console.error(e);process.exitCode=1;});
