const fs=require('fs'),path=require('path'),{pathToFileURL}=require('url'),{execFileSync}=require('child_process'),{chromium}=require('playwright'),assert=require('assert/strict');
const cli=n=>path.resolve('src-tauri/target/release/examples/'+n+'.exe');
const snapshot=JSON.parse(fs.readFileSync('tests/fixtures/draw-snapshot.json','utf8'));
snapshot.balanced=false;snapshot.low_random=0;snapshot.generator.words=Array(624).fill(0);snapshot.generator.cursor=0;
const player=(id,team,x,y,cls,name,attributes)=>({id,team,x,y,class:cls,name,attributes,giftedness:0,energy:100,max_energy:100,class_active:true,abilities:{}});
const scene={players:[player(1,0,5,3,'M','Passer',[1,100,10,40]),player(2,0,7,3,'F','Receiver',[30,10,10,40]),player(101,1,9,5,'D','Defender',[1,10,10,40])],actor:1,ball:1,target:[7,3],action:'lofted',rng:'normal',weather:'normal',genius_factor:3};
const context={campaign_generator:structuredClone(snapshot.generator),game:{teams:[{},{}],duration:20,action_duration:2,ball_team_turn:0,injuries_enabled:true,injury_limit:null,easy_start:false,difficult_start:false,objective:null,force_foul:false,force_injury:false,force_card:0,tutorial_foul:0,tutorial_injury:0},players:Object.fromEntries(scene.players.map(p=>[p.id,{id:p.id,team:p.team,position:[p.x,p.y],energy:100,native_patches:[],attribute_model:{base:p.attributes,class:p.class.toLowerCase(),tier:1,team:p.team,position:[p.x,p.y],team_turn:p.team===0,has_ball:p.id===1}}])),restarts:[{throw_in:false,corner:false,free_kick:false,turns_remaining:3,ball_slot:0},{throw_in:false,corner:false,free_kick:false,turns_remaining:0,ball_slot:-1}],ball_hand:false,ball_head:false,ball_position:[5,3]};
function word(y){let x=y;for(let i=0;i<2;i++)x=(y^(x>>>18))>>>0;y=x;for(let i=0;i<3;i++)x=(y^((x<<15)&0xefc60000))>>>0;y=x;for(let i=0;i<5;i++)x=(y^((x<<7)&0x9d2c5680))>>>0;y=x;for(let i=0;i<3;i++)x=(y^(x>>>11))>>>0;return x;}
(async()=>{const browser=await chromium.launch({channel:'msedge',headless:true});try{
 const page=await browser.newPage({viewport:{width:1366,height:768}}),errors=[];let latest;
 page.on('pageerror',e=>errors.push(e.message));
 await page.exposeFunction('backendCall',(name,args)=>{
  if(name==='app_version')return '0.14.0';
  if(name==='discover_saves')return [];
  if(name==='calculate_play')return JSON.parse(execFileSync(cli(name),[],{input:JSON.stringify(args.scene),encoding:'utf8'}));
  if(name==='forecast_play')return latest=JSON.parse(execFileSync(cli(name),[],{input:JSON.stringify(args),encoding:'utf8'}));
  throw Error(name);
 });
 await page.addInitScript(()=>window.__TAURI__={core:{invoke:(n,a)=>window.backendCall(n,a)}});
 await page.goto(pathToFileURL(path.resolve('src/index.html')).href);
 await page.evaluate(({s,c,r})=>{state.page='calculator';calc.scene=s;calc.contactContext=c;calc.drawSnapshot=r;calc.selected=1;calc.panel='draw';calc.drawCustom=false;render();},{s:scene,c:context,r:snapshot});
 await page.waitForFunction(()=>calc.drawResult?.includes('Lofted pass received'));
 assert.deepEqual(latest.stages[0].potentials,[100,25]);assert.equal(latest.raw.length,2);
 assert.equal(latest.players[0].energy,94);assert.equal(latest.ball_owner,2);assert.equal(latest.contact_context.ball_head,false);
 assert.equal(latest.contact_context.players[2].native_patches.find(p=>p.id==='lofted_pass').action_age,1);
 assert.match(await page.locator('#calc-summary').textContent(),/seeded play/);
 assert.equal(await page.evaluate(()=>calc.contactContext.players[2].native_patches.length),0,'forecast preserves the capture');
 await page.evaluate(()=>{calc.contactContext.players[1].nice_lofted_pass_nation=true;render();});
 await page.waitForFunction(()=>document.querySelector('#calc-draw-result')?.textContent.includes('Lofted pass received'));
 await page.waitForTimeout(300);assert.deepEqual(latest.stages[0].potentials,[100,15]);
 await page.evaluate(raw=>{calc.contactContext.players[1].nice_lofted_pass_nation=false;calc.scene.players[2].x=6;calc.scene.players[2].y=3;calc.contactContext.players[101].position=[6,3];calc.drawSnapshot.generator.words[2]=raw;render();},word(0xffffffff));
 await page.waitForFunction(()=>calc.drawResult?.includes('Lofted pass intercepted'));
 assert.equal(latest.raw.length,5);assert.equal(latest.players[2].energy,95);assert.match(await page.locator('#calc-draw-result').textContent(),/shared landing factor/);
 assert.deepEqual(latest.stages.find(s=>s.kind==='aerial-intercept').rolls,[24,1]);
 for(const [width,height] of [[1366,768],[1050,720]]){
  await page.setViewportSize({width,height});await page.screenshot({path:`test-output/lofted-pass-${width}.png`});assert.ok(await page.locator('main').evaluate(e=>e.scrollHeight<=e.clientHeight+2),'compact '+width+' '+await page.locator('main').evaluate(e=>[e.clientHeight,e.scrollHeight]));
 }
 await page.evaluate(()=>{calc.contactContext.ball_head=true;render();});
 await page.waitForFunction(()=>calc.analysis?.legal===false);assert.match(await page.locator('#calc-summary').textContent(),/aerial possession/);
 assert.equal(await page.evaluate(()=>calculatorAvailablePlays([7,3]).includes('lofted')),false);
 await page.evaluate(()=>{calc.contactContext.ball_head=false;calc.scene.players[1].class='GK';calc.scene.players[1].x=1;calc.scene.target=[1,3];render();});
 await page.waitForFunction(()=>calc.analysis?.legal===false);assert.match(await page.locator('#calc-summary').textContent(),/protected area/);
 assert.equal(await page.evaluate(()=>calculatorAvailablePlays([1,3]).includes('lofted')),false);
 await page.evaluate(()=>{calc.scene.players[1].class='F';calc.scene.players[1].x=7;calc.scene.players[2].x=9;calc.scene.players[2].y=5;calc.scene.target=[7,3];calc.scene.weather='hot';calc.contactContext.ball_reflect=[4,3];render();});
 await page.waitForFunction(()=>calc.drawResult?.includes('Lofted pass received'));
 assert.equal(latest.players[0].energy,91,'heat adds its native energy surcharge');
 assert.deepEqual(errors,[]);console.log('Lofted pass UI passed with actual Rust replay: neutral factor sharing, nationality, interception, reception effect, contextual restrictions, heat and compact layouts.');
}finally{await browser.close();}})().catch(e=>{console.error(e);process.exitCode=1;});
