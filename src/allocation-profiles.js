'use strict';
const AllocationProfiles=(()=>{
 const storageKey='touchline.allocationProfiles.v1';
 function key(player,path){const campaign=String(path||'').replaceAll('\\','/').toLowerCase();return JSON.stringify([campaign,player.look?'appearance:'+player.look:'record:'+player.id]);}
 function read(){try{const data=JSON.parse(globalThis.localStorage?.getItem(storageKey)||'{}');return data&&typeof data==='object'&&!Array.isArray(data)?data:{};}catch{return {};}}
 function get(player,path){const value=read()[key(player,path)];return typeof value==='string'?value:'adaptive';}
 function preset(player,path){const list=FTAGRules.presets(player);return list.find(r=>r.id===get(player,path))||list.find(r=>r.id==='adaptive');}
 function set(player,path,id){if(!FTAGRules.presets(player).some(r=>r.id===id))throw Error('Choose a profile available for this player’s class.');const data=read();data[key(player,path)]=id;try{globalThis.localStorage.setItem(storageKey,JSON.stringify(data));}catch{throw Error('The allocation profile could not be stored. Check that Touchline can save its local settings.');}}
 function copy(players,from,to){const data=read();let changed=0;for(const p of players){const previous=key(p,from),next=key(p,to);if(previous!==next&&Object.prototype.hasOwnProperty.call(data,previous)){data[next]=data[previous];changed++;}}if(changed)globalThis.localStorage.setItem(storageKey,JSON.stringify(data));return changed;}
 return {key,get,preset,set,copy};
})();
if(typeof module!=='undefined'&&module.exports)module.exports=AllocationProfiles;
