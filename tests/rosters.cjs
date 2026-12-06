const assert=require('node:assert/strict'),fs=require('node:fs');
const r=require('../src/roster-ui.js');
const roster=r.csv('name,position,number,birthdate,club\r\n"Łukasz, Test",MF,8,2000-02-29,Polonia Bytom\r\nWojciech Banasik,GK,1,2006-01-01,Polonia Bytom');
assert.equal(roster.players[0].name,'Łukasz, Test');assert.equal(roster.club,'Polonia Bytom');
assert.equal(r.fold('ŁÓDŹ'),'lodz');assert.equal(r.group('G'),'GK');assert.equal(r.group('D'),'DF');assert.equal(r.group('M'),'MF');assert.equal(r.group('F'),'FW');
assert.throws(()=>r.csv('name,position\n"oops,GK'));assert.throws(()=>r.normalise({players:[{name:'Coach',position:'Manager'}]}));
const b=r.birth('2000-02-29','2026-11-07');assert.equal(b.birthday,59);assert.equal(b.age,26);assert.equal(r.birth('2000-03-01','2026-02-28').age,25);assert.equal(r.birth('2000-03-01','2026-03-01').birthday,60);assert.equal(r.birth('2025-02-29','2026-03-01'),null);
const real=r.normalise({club:'Example FC',players:[{name:'A Keeper',position:'GK',number:1},{name:'B Defender',position:'DF',number:4},{name:'C Midfielder',position:'MF',number:8},{name:'D Forward',position:'FW',number:9}]}).players;
const squad=[{id:1,name:'Keeper',class:0},{id:2,name:'Defender',class:4},{id:3,name:'Midfielder',class:8},{id:4,name:'Forward',class:13},{id:5,name:'Second keeper',class:0}];
const mapped=r.match(squad,real);assert.deepEqual(mapped,{1:0,2:1,3:2,4:3});assert.equal(new Set(Object.values(mapped)).size,4);assert.equal(mapped[5],undefined,'keep surplus players after exhausting the real roster');
assert.equal(r.match([{id:7,name:'Keeper',class:0}],[{name:'Jan Kowalski',position:'FW'}])[7],0);
assert.equal(r.surname('Jan van der Meer'),'van der Meer');assert.equal(r.surname('Wojciech Banasik'),'Banasik');assert.equal(r.surname('Full Name','de la Cruz'),'de la Cruz');assert.equal(r.normalise([{name:'Jan Kowalski'}]).players[0].surname,'Kowalski');
const versatile=r.match([{id:9,name:'Versatile',class:1,secondary_classes:['dm']}],[{name:'A Midfielder',position:'MF'}]);assert.equal(versatile[9],0);
if(fs.existsSync('research/espn-roster.json')){const sample=JSON.parse(fs.readFileSync('research/espn-roster.json'));const parsed=r.normalise({club:'Arsenal',players:sample.athletes});assert.equal(parsed.players.length,sample.athletes.length);assert.ok(parsed.players.every(p=>p.birthdate));assert.ok(parsed.players.every(p=>p.portrait_url.startsWith('https://a.espncdn.com/')));}
console.log('Roster checks passed: Unicode/quoted CSV, positional matching, unique assignments, unmatched preservation, leap-day birthdays, campaign ages and ESPN records.');
