'use strict';

// Preview ranges use the installed skill definitions. These are visual aids;
// action legality and seeded replays are handled separately by the Rust backend.
const calculatorAbilities={
 skill_corner_maple:{name:'Olympic Kick',icon:'↶',range:4,min:1,goal:true},
 skill_throw_in:{name:'Long Throw',icon:'⇢',range:4,min:1},
 skill_head_play:{name:'Head play',icon:'⬡',range:1,min:0},
 skill_intercept:{name:'Interception',icon:'⛨',range:1,min:0},
 skill_avoid_trick:{name:'Rainbow Feint',icon:'✦',range:1,min:1},
 skill_roll_up:{name:'Slide Tackle',icon:'↗',range:1,min:1},
 skill_cannon_kick:{name:'Cannon Shot',icon:'✦',range:4,min:1,goal:true},
 skill_far_pass:{name:'Long Pass',icon:'⇢',range:5,min:4},
 skill_pass_forward:{name:'Layoff Pass',icon:'⇢',range:3,min:1},
 skill_kick_forward:{name:'Nutmeg',icon:'⇥',range:3,min:2}
};
const calcXY=(x,y)=>[42+x*60,32+y*40];
const calcDistance=(a,b)=>Math.max(Math.abs(a[0]-b[0]),Math.abs(a[1]-b[1]));
function calculatorPitchContents(){return calculatorPitch()+calculatorTargetMenu()+'<div id="calc-hover-info" class="calc-hover-info" hidden></div>';}
function calculatorAbilityPanel(p){
 return calculatorSkillModifiersPanel(p)+`<p class="calc-preview-note">Range previews omit duel odds. Choose a supported action on the board, then open Draws for its seeded sequence.</p><div class="calc-ability-grid">${Object.entries(calculatorAbilities).map(([id,v])=>`<label class="field"><span>${esc(v.name)} ${help(FTAGRules.skillHelp[id]||v.name,v.name)}</span><input type="number" min="0" max="10" step="1" data-calc-ability="${id}" value="${p.abilities?.[id]||0}" aria-label="${esc(v.name)} level"></label>`).join('')}</div><label class="field">Preview selected player's ability<select id="calc-preview-ability"><option value="">No skill preview</option>${Object.entries(calculatorAbilities).filter(([id])=>p.abilities?.[id]>0).map(([id,v])=>`<option value="${id}" ${calc.skillPreview?.player===p.id&&calc.skillPreview?.skill===id?'selected':''}>${esc(v.name)} · Lv ${p.abilities[id]}</option>`).join('')}</select></label>`;
}
function calculatorPreviewSkills(){
 const s=calc.scene,p=s.players.find(p=>p.id===s.actor),d=calcDistance([p.x,p.y],s.target);
 return Object.entries(calculatorAbilities).filter(([id,v])=>p.abilities?.[id]>0&&d>=v.min&&d<=v.range&&(!v.goal||s.target[0]===(p.team===0?11:0)&&s.target[1]===3));
}
function calculatorPreviewMessage(){
 const preview=calc.skillPreview,p=calc.scene.players.find(p=>p.id===preview?.player),skill=calculatorAbilities[preview?.skill];
 if(!p||!skill||!p.abilities?.[preview.skill]){calc.skillPreview=null;return '';}
 return `<div class="calc-skill-summary"><span>✦ ${esc(skill.name)} · Lv ${p.abilities[preview.skill]} · ${esc(p.name)}</span><strong>Range preview — skill outcome odds unavailable</strong><button class="text-button" data-clear-skill>Return to play calculation</button></div>`;
}
function calculatorEffectsStatus(){
 if(calculatorShowingAdvice())return '<span class="calc-current-play">'+(calc.planSide==='reply'?'Predicted AI response':'Recommended sequence')+' · Select a numbered instruction to highlight it on the pitch.</span>';
 const s=calc.scene,p=s.players.find(p=>p.id===s.actor),t=s.action==='layoff'?s.players.find(p=>p.id===s.receiver):s.players.find(p=>!p.wall&&p.x===s.target[0]&&p.y===s.target[1]),tile=String.fromCharCode(65+s.target[0])+(s.target[1]+1);
 return `<span class="calc-current-play"><b>${esc(p.name)}</b> <span>→</span> <b>${esc(t?.name||tile)}</b> <span>· ${esc(calc.skillPreview?calculatorAbilities[calc.skillPreview.skill]?.name+' · range preview':calculatorActions[s.action])}</span></span><span class="calc-effects-key"><i class="actor"></i>Actor <i class="target"></i>Target <i class="contest"></i>Contest <i class="preview"></i>Preview</span>`;
}
function calculatorFieldEffects(){
 if(calculatorShowingAdvice())return '';
 const s=calc.scene,analysis=calc.analysis,a=s.players.find(p=>p.id===s.actor),[tx,ty]=s.target,[ax,ay]=calcXY(a.x,a.y),[dx,dy]=calcXY(tx,ty);
 let svg=`<g class="calc-effects-layer" pointer-events="none"><rect class="calc-origin-tile" x="${12+a.x*60}" y="${12+a.y*40}" width="60" height="40"/><circle class="calc-target-ring" cx="${dx}" cy="${dy}" r="24"/></g>`;
 if(s.action==='layoff'){
  const receiver=s.players.find(p=>p.id===s.receiver);
  if(receiver){const [rx,ry]=calcXY(receiver.x,receiver.y);svg+=`<g pointer-events="none" role="img" aria-label="Layoff receiver movement"><title>${esc(receiver.name)} moves to ${String.fromCharCode(65+tx)}${ty+1}</title><circle cx="${rx}" cy="${ry}" r="23" fill="none" stroke="#9dcec1" stroke-width="2"/><path d="M${rx} ${ry} L${dx} ${dy}" fill="none" stroke="#9dcec1" stroke-width="2" stroke-dasharray="4 3" marker-end="url(#calc-arrow)"/></g>`;}
 }
 if(calc.skillPreview){
  const p=s.players.find(p=>p.id===calc.skillPreview.player),skill=calculatorAbilities[calc.skillPreview.skill];
  if(p&&skill&&p.abilities?.[calc.skillPreview.skill]){
   const [px,py]=calcXY(p.x,p.y),tiles=[];
   for(let y=0;y<7;y++)for(let x=0;x<12;x++){const d=calcDistance([p.x,p.y],[x,y]);if(d>=skill.min&&d<=skill.range&&(!skill.goal||x===(p.team===0?11:0)&&y===3))tiles.push(`<rect x="${12+x*60}" y="${12+y*40}" width="60" height="40"/>`);}
   svg+=`<g class="calc-skill-effect" pointer-events="none" role="img" aria-label="${esc(skill.name)} range preview"><title>${esc(skill.name)} Lv ${p.abilities[calc.skillPreview.skill]} — range preview only; skill odds unavailable</title><g class="calc-skill-zone">${tiles.join('')}</g><path d="M${px} ${py} Q${(px+dx)/2} ${Math.max(20,Math.min(py,dy)-55)} ${dx} ${dy}"/><circle cx="${px}" cy="${py}" r="23"/><text x="${Math.max(80,Math.min(650,px))}" y="${Math.max(23,py-28)}">✦ ${esc(skill.name)} ${p.abilities[calc.skillPreview.skill]}</text></g>`;
  }
  return svg;
 }
 if(analysis?.legal&&s.action!=='lofted'){
  analysis.contests.forEach((c,i)=>{
   const tile=c.tile||s.target,[x,y]=calcXY(...tile),chance=analysis.outcomes[i+1]?.probability??0;
   svg+=`<g class="calc-contest-effect" data-calc-effect="${i}" data-effect-players="${c.players.join(',')}" pointer-events="none" role="img" aria-label="${esc(c.label)}"><title>${esc(c.label)} · ${c.defence} defence/control · ${(chance*100).toFixed(1)}% modeled failure</title><rect class="calc-contest-tile" x="${12+tile[0]*60}" y="${12+tile[1]*40}" width="60" height="40"/>${c.players.map(id=>{const p=s.players.find(p=>p.id===id);if(!p)return '';const[px,py]=calcXY(p.x,p.y);return `<path class="calc-cover-link" d="M${px} ${py} L${x} ${y}"/><circle class="calc-contester-ring" cx="${px}" cy="${py}" r="21"/>`;}).join('')}<g class="calc-contest-number" transform="translate(${x+22} ${y-13})"><circle r="8"/><text y="3">${i+1}</text></g></g>`;
  });
 }
 const cross=calculatorCrossPlan();
 if(cross){const[x,y]=calcXY(...cross.target);svg+=`<g class="calc-cross-marker" pointer-events="none"><rect x="${x-28}" y="${y-18}" width="56" height="36" rx="6"/><text x="${x}" y="${y+3}">CROSS</text></g>`;}
 if(s.action==='cross'&&analysis?.legal){svg+=`<g class="calc-cross-flight" pointer-events="none"><path d="M${ax} ${ay} Q${(ax+dx)/2+45} ${(ay+dy)/2} ${dx} ${dy}"/><text x="${Math.min(675,dx-10)}" y="${Math.max(20,ay-12)}">CROSS FACTOR ${cross?.factor??''}</text></g>`;}
 if(s.action==='lofted'){
  const path=analysis?.route||[],prior=path.at(-2),positions=[s.target,...(prior?[prior]:[])];
  const participants=s.players.filter(p=>p.id!==a.id&&positions.some(t=>p.x===t[0]&&p.y===t[1]));
  svg+=`<g class="calc-air-effect" pointer-events="none" role="img" aria-label="Aerial contest preview; landing odds only"><path class="calc-flight-arc" d="M${ax} ${ay} Q${(ax+dx)/2} ${Math.max(5,Math.min(ay,dy)-90)} ${dx} ${dy}"/><ellipse class="calc-air-landing" cx="${dx}" cy="${dy}" rx="29" ry="18"/>${participants.map(p=>{const[x,y]=calcXY(p.x,p.y),level=p.abilities?.skill_head_play||0;return `<g class="calc-air-contender" data-air-player="${p.id}"><path d="M${x} ${y} Q${(x+dx)/2} ${Math.min(y,dy)-24} ${dx} ${dy}"/><circle cx="${x}" cy="${y}" r="22"/><text x="${x-20}" y="${y-18}">⬡${level}</text></g>`;}).join('')}<text class="calc-air-caption" x="${Math.max(110,Math.min(620,(ax+dx)/2))}" y="${Math.max(16,Math.min(ay,dy)-42)}">AIR · ${participants.length>1?'contest preview':'landing preview'}</text></g>`;
 }
 return svg;
}
function calculatorHoverInfo(player,contest){
 const p=calc.scene.players.find(p=>p.id===player);
 if(contest!=null){const c=calc.analysis?.contests[contest],o=calc.analysis?.outcomes[contest+1];if(c)return `<strong>${esc(c.label)}</strong><span>Attack ${c.attack_min}–${c.attack} · Defence ${c.defence_min}–${c.defence}</span><b>${((o?.probability||0)*100).toFixed(1)}% failure at this contest</b>`;}
 if(!p)return '';
 const attrs=calc.analysis?.effective_attributes?.[p.id]||p.attributes;
 const roles=[p.id===calc.scene.actor?'Acting player':'',p.id===calculatorBallPlayer()?.id?'Ball carrier':'',...((calc.analysis?.contests||[]).filter(c=>c.players.includes(p.id)).map(c=>c.kind==='save'?'Goalkeeper contest':c.kind==='duel'?'Attribute duel':c.kind==='cross_header'?'Aerial contender':c.kind==='cross_keeper'?'Header goalkeeper':c.kind==='cross_delivery'?'Cross delivery':'Interception contributor'))].filter(Boolean);
 const contestIndex=calc.analysis?.contests.findIndex(c=>c.players.includes(p.id))??-1,c=calc.analysis?.contests[contestIndex],chance=calc.analysis?.outcomes[contestIndex+1]?.probability;
 return `<strong>${esc(p.name)} <small>${esc(p.class)}</small></strong><span>${esc([...new Set(roles)].join(' · ')||'Target / position')}</span><span>Energy ${Number(p.energy.toFixed(1))} · Acc ${Number(attrs[0].toFixed(1))} · Pas ${Number(attrs[1].toFixed(1))} · Def ${Number(attrs[2].toFixed(1))} · Ctr ${Number(attrs[3].toFixed(1))}</span>${c?`<b>Contest ${contestIndex+1} · group potential ${c.defence} · ${((chance||0)*100).toFixed(1)}% failure</b>`:''}${Object.entries(p.abilities||{}).filter(([,level])=>level>0).slice(0,4).map(([id,level])=>`<em>${esc(human(id))} ${level}</em>`).join('')}`;
}
function bindCalculatorEffects(){
 $$('[data-clear-skill]').forEach(b=>b.onclick=()=>{calc.skillPreview=null;render();});
 $$('[data-calc-ability]').forEach(input=>input.onchange=()=>{if(!input.checkValidity())return;const p=calc.scene.players.find(p=>p.id===calc.selected);p.abilities??={};const level=Number(input.value);if(level)p.abilities[input.dataset.calcAbility]=level;else delete p.abilities[input.dataset.calcAbility];render();});
 $('#calc-preview-ability')?.addEventListener('change',e=>{calc.skillPreview=e.target.value?{player:calc.selected,skill:e.target.value}:null;calc.menu=false;render();});
 $$('[data-preview-skill]').forEach(b=>b.onclick=()=>{calc.skillPreview={player:calc.scene.actor,skill:b.dataset.previewSkill};calc.menu=false;render();});
 const pitch=$('#calc-pitch'),hint=$('#calc-hover-info');if(!pitch||!hint)return;
 const highlight=(player,index)=>{
  $$('[data-calc-effect]').forEach(e=>e.classList.toggle('emphasis',index!=null?Number(e.dataset.calcEffect)===index:player!=null&&e.dataset.effectPlayers.split(',').includes(String(player))));
  $$('[data-calc-contest]').forEach(e=>e.classList.toggle('emphasis',index!=null?Number(e.dataset.calcContest)===index:player!=null&&calc.analysis?.contests[Number(e.dataset.calcContest)]?.players.includes(player)));
  hint.innerHTML=calculatorHoverInfo(player,index);hint.hidden=!hint.innerHTML||calc.menu;
 };
 pitch.onpointerover=e=>{const p=e.target.closest('[data-calc-player]');if(p)highlight(Number(p.dataset.calcPlayer),null);else if(!e.target.closest('.calc-target-menu'))highlight(null,null);};
 pitch.onpointerleave=()=>highlight(null,null);
 pitch.onfocusin=e=>{const p=e.target.closest('[data-calc-player]');if(p)highlight(Number(p.dataset.calcPlayer),null);};
 $$('[data-calc-contest]').forEach(row=>{row.onpointerenter=()=>highlight(null,Number(row.dataset.calcContest));row.onpointerleave=()=>highlight(null,null);row.onfocus=()=>highlight(null,Number(row.dataset.calcContest));row.onblur=()=>highlight(null,null);});
}
