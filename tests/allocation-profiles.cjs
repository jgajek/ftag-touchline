const assert=require('node:assert/strict');globalThis.FTAGRules=require('../src/rules.js');const store=new Map();globalThis.localStorage={getItem:k=>store.get(k)||null,setItem:(k,v)=>store.set(k,v)};let profiles=require('../src/allocation-profiles.js');
const path='C:\\Campaign\\single_1',p={id:10,name:'Old Name',look:'baltic+123456',class:13,level:40,skills:[]};
assert.equal(profiles.get(p,path),'adaptive');profiles.set(p,path,'defensiveForward');assert.equal(profiles.preset(p,path).id,'defensiveForward');
const renamed={...p,id:400,name:'New surname',birthday:95,age:28,level:50};assert.equal(profiles.get(renamed,'c:/campaign/single_1'),'defensiveForward','identity survives name, birthday, level and record changes');
delete require.cache[require.resolve('../src/allocation-profiles.js')];profiles=require('../src/allocation-profiles.js');assert.equal(profiles.get(renamed,path),'defensiveForward','selection survives app/module reload');
assert.equal(profiles.get(p,'C:/Other Campaign/single_1'),'adaptive','campaigns are isolated');profiles.copy([p],path,'C:/Export/copy');assert.equal(profiles.get(p,'C:/Export/copy'),'defensiveForward');
assert.equal(profiles.preset({...p,class:4},path).id,'adaptive','unavailable role safely resolves to Recommended');assert.equal(profiles.get({...p,class:4},path),'defensiveForward','stored preference is retained');
const before=JSON.stringify([...store]);assert.throws(()=>profiles.set(p,path,'made-up'));assert.equal(JSON.stringify([...store]),before);
console.log('Allocation profile checks passed: persistence, stable player identity, campaign isolation, export copies and safe class fallback.');
