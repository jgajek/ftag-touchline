const {execFileSync}=require('node:child_process'),assert=require('node:assert/strict'),path=require('node:path'),fs=require('node:fs');
const source=path.resolve('test-output/dlc3_single_1.original'),exe=path.resolve('src-tauri/target/release/examples/preview_action.exe'),id=JSON.parse(fs.readFileSync('test-output/player-rules-initial.json','utf8')).players[0].id;
const run=body=>JSON.parse(execFileSync(exe,[source],{input:JSON.stringify(body),encoding:'utf8',maxBuffer:4*1024*1024,stdio:['pipe','pipe','pipe']})).players[0];
const capped=run({edits:{players:[{id,fields:{level:99,experience:0},attributes:[1,1,300,12],actions:[{kind:'class',code:'G',grant_xp:true}]}]},player:id,action:{kind:'class',code:'GK',grant_xp:true}});assert.equal(capped.level,100);assert.equal(capped.attributes.reduce((a,b)=>a+b,0),317);
assert.throws(()=>run({edits:{players:[{id,fields:{experience:13}}]},player:id,action:null}));console.log('Level cap and XP bound checks passed.');
