const fs=require('fs'),path=require('path'),assert=require('assert/strict'),{execFileSync}=require('child_process');
global.FTAGRules=require('../src/rules.js');global.RoleTrainingData=JSON.parse(fs.readFileSync('src/role-training-data.js','utf8').match(/const RoleTrainingData=(.*);/)[1]);
const R=require('../src/role-profiles.js'),initial=JSON.parse(fs.readFileSync('test-output/role-advisor-v1-save.json','utf8')),id=initial.players[0].id;
const source=path.resolve('test-output/dlc3_single_1.original'),exe=path.resolve(process.env.FTAG_PREVIEW_ACTION_CLI||'src-tauri/target/release/examples/preview_action.exe');
const run=body=>JSON.parse(execFileSync(exe,[source],{input:JSON.stringify(body),encoding:'utf8',maxBuffer:8*1024*1024,windowsHide:true}));
const rows=[];
for(const [gift,level,rank,slot,index=slot] of [[0,0,0,0],[5,0,0,1],[0,1,0,0],[5,2,0,1],[0,0,2,1],[3,1,2,0],[3,0,0,0,2],[5,2,2,1,2]]){
 const actions=[{kind:'class',code:'G',grant_xp:true},{kind:'class',code:'GK',grant_xp:true},{kind:'learn',node:'talent1',grant_xp:true},{kind:'learn',node:'talent2',grant_xp:true},...Array.from({length:rank},(_,i)=>({kind:'learn',node:'talent_length'+(i+1),grant_xp:true}))];
 const edit={id,fields:{genius:gift},actions},setup=run({edits:{players:[edit]},player:id,action:null}).players.find(p=>p.id===id),skill=setup.skill_plan[index].id;
 const skills=structuredClone(setup.skills);if(level>0)skills[slot]={id:skill,level,progress:null};
 const before=run({edits:{players:[{...edit,skills}]},player:id,action:null}).players.find(p=>p.id===id);
 const result=run({edits:{players:[{...edit,skills}]},player:id,action:{kind:'train',slot,skill}}).players.find(p=>p.id===id);
 const days=result.skills[slot].progress[0];assert.equal(R.trainingDays(before,skill,level),days);rows.push({gift,level,rank,slot,index,days});
}
fs.writeFileSync('test-output/role-advisor-v1-native-training.json',JSON.stringify(rows,null,2)+'\n');
console.log('PASS: eight actual native training comparisons cover all three draw positions, both slots, first courses, level 2/3 upgrades, giftedness 0/3/5 and talent-length perks 0/2.');
