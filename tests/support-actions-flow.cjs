const fs=require('fs'),path=require('path'),assert=require('assert/strict'),{execFileSync}=require('child_process'),{pathToFileURL}=require('url'),{chromium}=require('playwright');
const base=JSON.parse(fs.readFileSync('test-output/ordinary-shots-live.json','utf8'));
function fixture(action){const l=structuredClone(base),s=l.scene,c=l.contact_context;
 s.actor=108;s.action=action;c.restarts[0].turns_remaining=0;c.restarts[1].turns_remaining=2;
 for(const r of c.restarts){Object.assign(r,{first_move:false,free_kick:false,corner:false,throw_in:false,goal_kick:false,phase:null});}
 c.ball_hand=false;c.ball_head=false;
 for(const n of Object.values(c.players))n.unavailable=false;
 if(['pressing','hard_tackle'].includes(action)){s.ball=8;c.restarts[0].ball_slot=7;c.restarts[1].ball_slot=-1;}
 if(action==='hard_tackle'){c.players[108].luck_bonus=1;c.players[108].native_patches.push({id:'luck',action_age:3,luck_delta:1,modeled:true});l.draw_snapshot.balanced=false;l.draw_snapshot.generator.words.fill(0);l.draw_snapshot.generator.cursor=0;}
 if(action==='am_feint'){const a=s.players.find(p=>p.id===108),d=s.players.find(p=>p.id===9);a.class='AM';a.x=5;a.y=3;d.x=7;d.y=3;c.players[108].position=[5,3];c.players[108].attribute_model.class='am';c.players[108].attribute_model.tier=2;c.players[9].position=[7,3];c.restarts[1].trick_used=0;}
 if(action==='tackle'){s.actor=101;s.ball=10;const k=s.players.find(p=>p.id===101),mate=s.players.find(p=>p.id===102),d=s.players.find(p=>p.id===10);k.goalkeeper=true;mate.x=10;mate.y=4;d.x=10;d.y=3;c.players[102].position=[10,4];c.players[10].position=[10,3];c.restarts[0].ball_slot=9;c.restarts[1].ball_slot=-1;c.restarts[1].capture_gk_used=false;l.draw_snapshot.balanced=false;l.draw_snapshot.generator.words.fill(0);l.draw_snapshot.generator.cursor=0;}
 if(action==='swap'){const p=s.players.find(p=>p.id===110);p.x=7;p.y=4;c.players[110].position=[7,4];s.target=[7,4];}
 else s.target=['pressing','hard_tackle'].includes(action)?[5,4]:[6,4];
 c.ball_position=s.players.filter(p=>p.id===s.ball).map(p=>[p.x,p.y])[0];return l;}
function backend(n,a){return JSON.parse(execFileSync(path.resolve('src-tauri/target/release/examples/'+n+'.exe'),[],{input:JSON.stringify(n==='calculate_play'?a.scene:a),encoding:'utf8',maxBuffer:30*1024*1024}));}
(async()=>{const browser=await chromium.launch({...(process.env.FTAG_TEST_BROWSER?{executablePath:process.env.FTAG_TEST_BROWSER}:{channel:'msedge'}),headless:true});try{let live,result;const errors=[];const page=await browser.newPage({viewport:{width:1366,height:768}});page.on('pageerror',e=>errors.push(e.message));
 await page.exposeFunction('backendCall',(n,a)=>{if(n==='app_version')return '0.14.0';if(n==='discover_saves')return [];if(n==='read_live_match')return live;if(['calculate_play','forecast_play','forecast_draws'].includes(n)){const r=backend(n,a);if(n==='forecast_play')result=r;return r;}throw Error(n);});
 await page.addInitScript(()=>window.__TAURI__={core:{invoke:(n,a)=>window.backendCall(n,a)}});await page.goto(pathToFileURL(path.resolve('src/index.html')).href);await page.evaluate(()=>{state.page='calculator';render();});
 for(const action of ['hold','pressing','swap','end_turn','hard_tackle','am_feint','tackle']){live=fixture(action);result=null;await page.evaluate(()=>document.querySelector('#calc-live').onclick());await page.evaluate(action=>{calc.scene.action=action;calc.scene.target=['pressing','hard_tackle'].includes(action)?[5,4]:action==='swap'?[7,4]:action==='am_feint'?[7,3]:action==='tackle'?[10,3]:[6,4];calc.panel='draw';render();},action);
 await page.waitForFunction(expected=>document.querySelector('#calc-draw-result .calc-cross-replay strong')?.textContent===expected,action==='hold'?'Ball held':action==='pressing'?'Opponent pressed':action==='swap'?'Positions swapped':action==='hard_tackle'?'Aggressive Tackle won':action==='am_feint'?'AM false kick draws the defender':action==='tackle'?'Ball won':'Turn ended early',{timeout:30000});
 assert.ok(result,action+' uses actual Rust forecast');assert.equal(result.contact_context.restarts[1].turns_remaining,action==='end_turn'?0:['am_feint','tackle'].includes(action)?2:1);assert.ok(result.players.find(p=>p.id===live.scene.actor).energy<=live.scene.players.find(p=>p.id===live.scene.actor).energy);
 assert.match(await page.locator('#calc-draw-result').textContent(),new RegExp(action==='hold'?'Ball held':action==='pressing'?'Opponent pressed':action==='swap'?'Positions swapped':action==='hard_tackle'?'Aggressive Tackle won':action==='am_feint'?'AM false kick draws the defender':action==='tackle'?'Ball won':'Turn ended early','i'));
 if(['end_turn','am_feint','tackle'].includes(action))assert.equal(result.contact_context.game.duration,live.contact_context.game.duration);
 if(action==='am_feint'){assert.equal(await page.locator('.calc-play-arrow').getAttribute('d'),'M462 152 L402 152');assert.equal(result.contact_context.restarts[1].trick_used,1);assert.deepEqual(result.players.filter(p=>p.id===108).map(p=>[p.x,p.y])[0],[5,3]);assert.deepEqual(result.players.filter(p=>p.id===9).map(p=>[p.x,p.y])[0],[6,3]);}
 if(action==='tackle'){assert.equal(result.contact_context.restarts[1].capture_gk_used,true);assert.deepEqual(result.players.filter(p=>p.id===101).map(p=>[p.x,p.y])[0],[11,3]);}
 await page.screenshot({path:'test-output/support-actions-'+action+'.png'});
 }
 assert.deepEqual(errors,[]);console.log('Seven action UI cases passed with actual Rust forecasts: hold, pressing, swap, End Turn, Aggressive Tackle, AM false kick and free goalkeeper tackle.');
}finally{await browser.close();}})().catch(e=>{console.error(e);process.exitCode=1;});
