const assert=require('assert/strict'),fs=require('fs');
global.FTAGRules=require('../src/rules.js');
global.AllocationProfiles=require('../src/allocation-profiles.js');
global.RoleTrainingData=JSON.parse(fs.readFileSync('src/role-training-data.js','utf8').match(/const RoleTrainingData=(.*);/)[1]);
global.RoleProfiles=require('../src/role-profiles.js');
const R=require('../src/roster-flexibility.js');
const own=JSON.parse(fs.readFileSync('test-output/role-advisor-v1-save.json','utf8')).players;
const pool=JSON.parse(fs.readFileSync('test-output/tactical-flexibility-native-pool.json','utf8'));
const before=JSON.stringify({own,pool}),start=performance.now(),a=R.analyse(own,pool.opponents),elapsed=performance.now()-start;
assert.equal(a.rows.length,pool.opponents.length);assert.equal(JSON.stringify({own,pool}),before,'native roster data must remain unchanged');
assert.equal(JSON.stringify(R.analyse(own,pool.opponents)),JSON.stringify(a),'same roster and opponent pool produce the same advice');
for(const row of a.rows)for(const r of row.routes){
 assert(own.some(p=>p.id===r.pack.actor.id));assert(!r.pack.provider||r.pack.provider.id!==r.pack.actor.id);
 assert(r.attempts===null||r.attempts>=0);assert(r.status!=='gated'||r.attempts===0);
}
const report={opponents:a.rows.length,opponent_players:pool.opponents.reduce((n,c)=>n+c.players.length,0),elapsed_ms:elapsed,
 scoring_families:a.families,priorities:a.priorities.map(p=>({id:p.id,required:p.required,affected_clubs:p.clubs.length,prospects:p.prospects.length})),
 single_player_dependencies:a.fragility.length,deterministic:true,read_only:true};
fs.writeFileSync('test-output/tactical-flexibility-save-analysis.json',JSON.stringify(report,null,2)+'\n');
console.log('PASS: real-save roster analysis '+JSON.stringify(report));
