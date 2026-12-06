const fs=require('fs'),path=require('path'),assert=require('assert/strict'),{execFileSync}=require('child_process'),{pathToFileURL}=require('url'),{chromium}=require('playwright');
const rng=JSON.parse(fs.readFileSync('tests/fixtures/draw-snapshot.json','utf8'));rng.balanced=false;rng.low_random=0;rng.generator.words.fill(0);rng.generator.cursor=0;
const p=(id,team,x,y,cls='M',abilities={})=>({id,team,x,y,class:cls,name:'Player '+id,attributes:[1,10,1,10],giftedness:0,energy:100,max_energy:100,class_active:true,abilities});
const scene=(players,action,target)=>({players,actor:1,ball:1,target,action,rng:'normal',weather:'normal',genius_factor:3});
function context(s){const side=s.players.find(p=>p.id===s.ball).team;return {campaign_generator:structuredClone(rng.generator),game:{teams:[{},{}],duration:20,action_duration:2,ball_team_turn:side,injuries_enabled:false,injury_limit:null,easy_start:false,difficult_start:false,objective:null,force_foul:false,force_injury:false,force_card:0,tutorial_foul:0,tutorial_injury:0},players:Object.fromEntries(s.players.map(p=>[p.id,{id:p.id,team:p.team,position:[p.x,p.y],energy:100}])),restarts:[0,1].map(i=>({throw_in:false,corner:false,free_kick:false,turns_remaining:i===side?3:0,ball_slot:i===side?0:-1})),ball_hand:false,ball_head:false,ball_position:s.players.filter(p=>p.id===s.ball).map(p=>[p.x,p.y])[0]};}
function mirror(s){const next=structuredClone(s),id=n=>n>=100?n-100:n+100;for(const p of next.players){p.team=1-p.team;p.x=11-p.x;p.y=6-p.y;p.id=id(p.id);}next.actor=id(next.actor);next.ball=id(next.ball);next.target=[11-next.target[0],6-next.target[1]];return next;}
function backend(n,a){return JSON.parse(execFileSync(path.resolve('src-tauri/target/release/examples/'+n+'.exe'),[],{input:JSON.stringify(n==='calculate_play'?a.scene:a),encoding:'utf8',maxBuffer:8*1024*1024,stdio:['pipe','pipe','pipe']}));}
(async()=>{const browser=await chromium.launch({channel:'msedge',headless:true});try{
 const page=await browser.newPage({viewport:{width:1366,height:768}}),errors=[];page.on('pageerror',e=>errors.push(e.message));
 await page.exposeFunction('backendCall',(n,a)=>{if(n==='app_version')return '0.14.0';if(n==='discover_saves')return [];if(n==='calculate_play')return backend(n,a);throw Error(n);});
 await page.addInitScript(()=>window.__TAURI__={core:{invoke:(n,a)=>window.backendCall(n,a)}});await page.goto(pathToFileURL(path.resolve('src/index.html')).href);
 const load=async(s,c)=>{await page.evaluate(({s,c})=>{state.page='calculator';calc.scene=s;calc.contactContext=c;calc.drawSnapshot=null;calc.selected=s.actor;calc.panel='player';render();},{s,c});await page.waitForFunction(()=>!!calc.analysis);};
 const offered=target=>page.evaluate(t=>calculatorAvailablePlays(t),target);
 for(const flipped of [false,true]){
  let s=scene([p(1,0,2,-1,'M',{skill_throw_in:2}),p(2,0,1,2,'GK'),p(3,0,3,2)],'throwin',[1,2]);if(flipped)s=mirror(s);let c=context(s),team=s.players[0].team;c.restarts[team].throw_in=true;
  await load(s,c);assert.equal((await offered(s.target)).includes('throwin'),false);assert.equal(await page.evaluate(()=>calc.analysis.legal),false);assert.throws(()=>backend('forecast_play',{scene:s,snapshot:rng,context:c}),/protected area/);
  s.target=[s.players[2].x,s.players[2].y];await load(s,c);assert((await offered(s.target)).includes('throwin'));assert.equal(await page.evaluate(()=>calc.analysis.legal),true);backend('forecast_play',{scene:s,snapshot:rng,context:c});
  s=scene([p(1,0,10,6,'RF'),p(101,1,4,3)],'breakin',[10,4]);if(flipped)s=mirror(s);c=context(s);team=s.players[0].team;
  await load(s,c);assert((await offered(s.target)).includes('breakin'));backend('forecast_play',{scene:s,snapshot:rng,context:c});
  for(const flag of ['movement_blocked','ball_head','ball_hand','corner','free_kick']){
   const blocked=structuredClone(c);if(flag==='movement_blocked')blocked.players[s.actor][flag]=true;else if(['corner','free_kick'].includes(flag))blocked.restarts[team][flag]=true;else blocked[flag]=true;
   await load(s,blocked);assert.equal((await offered(s.target)).includes('breakin'),false,flag);assert.equal(await page.evaluate(()=>calc.analysis.legal),false);assert.throws(()=>backend('forecast_play',{scene:s,snapshot:rng,context:blocked}));
  }
  s=scene([p(1,0,11,0,'M',{skill_corner_maple:1}),p(101,1,11,3,'GK')],'olympic',[11,3]);if(flipped)s=mirror(s);c=context(s);team=s.players[0].team;
  await load(s,c);assert.equal((await offered(s.target)).includes('olympic'),false);assert.equal(await page.evaluate(()=>calc.analysis.legal),false);assert.throws(()=>backend('forecast_play',{scene:s,snapshot:rng,context:c}),/active corner/);
  c.restarts[team].corner=true;await load(s,c);assert((await offered(s.target)).includes('olympic'));backend('forecast_play',{scene:s,snapshot:rng,context:c});
  for(const flag of ['unavailable','card']){const blocked=structuredClone(c);blocked.players[s.actor][flag]=flag==='card'?2:true;await load(s,blocked);assert.deepEqual(await offered(s.target),[]);assert.equal(await page.evaluate(()=>calc.analysis.legal),false);assert.throws(()=>backend('forecast_play',{scene:s,snapshot:rng,context:blocked}),/unavailable/);}
 }
 assert.deepEqual(errors,[]);console.log('PASS: both orientations match native replay for protected-keeper throw targets, blocked/aerial/restart break-ins, active-corner Olympic kicks and unavailable/red-card actors');
}finally{await browser.close();}})().catch(e=>{console.error(e);process.exitCode=1;});
