'use strict';
function calculatorHeadRank(p){const rank=p.abilities?.skill_head_play||0,active=p.class==='CF'&&p.class_active;return p.head_class_bonus_included?(active?rank:Math.max(0,rank-1)):rank+(active?1:0);}
function calculatorCrossPlan(){
 const s=calc.scene,a=s.players.find(p=>p.id===s.actor),front=a.team===0?10:1,back=a.team===0?9:2,step=a.team===0?-1:1;
 const corner=a.x===(a.team===0?11:0)&&[0,6].includes(a.y);
 if(calc.contactContext?.ball_hand||calc.contactContext?.ball_head||(!corner&&(![front,back].includes(a.x)||![0,1,5,6].includes(a.y))))return null;
 const candidates=[];
 for(let y=2;y<=4;y++){
  if(Math.abs(y-a.y)<2)continue;
  const at=depth=>s.players.find(p=>!p.wall&&p.id!==a.id&&p.x===front+depth*step&&p.y===y),wall=depth=>s.players.some(p=>p.wall&&p.team!==a.team&&p.x===front+depth*step&&p.y===y),f=at(0),m=at(1),b=at(2);
  if(f)candidates.push(f);
  if(m&&!wall(0)&&calculatorHeadRank(m)>0&&(!f||f.team!==m.team))candidates.push(m);
  if(b&&!wall(0)&&!wall(1)&&b.team===a.team&&calculatorHeadRank(b)>0&&f?.team!==a.team&&!(m?.team===a.team&&calculatorHeadRank(m)>0)&&!(f&&m))candidates.push(b);
 }
 if(!candidates.some(p=>p.team===a.team))return null;
 return {target:[front,a.y<3?5:1],factor:corner?25:a.x===front?([0,6].includes(a.y)?15:5):([0,6].includes(a.y)?40:30),candidates};
}
function calculatorSkillPotential(p){
 const gf=calc.scene.genius_factor??3,m=p.skill_modifiers||{base:5+p.giftedness*gf,before_weather:0,after_weather:0};
 const f=Math.fround,base=f(f(f(m.base)*f(p.energy))/f(p.max_energy));
 const reference=Math.max(1,Math.floor(f(f(base+f(m.before_weather))+.5)));
 const snow=calc.scene.weather==='snow'?(m.snow_penalty??Math.min(f(f(gf)*2),Math.max(reference-3,0))):0;
 const addition=f(m.before_weather+m.after_weather+(m.initial_only??0)-snow);
 return Math.max(1,Math.floor(f(f(base+addition)+.5)));

}
function calculatorSkillModifiersPanel(p){
 const gf=calc.scene.genius_factor??3,m=p.skill_modifiers||{base:5+p.giftedness*gf,before_weather:0,after_weather:0};
 return `<details class="calc-skill-modifiers"><summary>Skill potential <b>${calculatorSkillPotential(p)}</b> · modifiers</summary><div class="calc-ability-grid">${[['base','Base potential'],['before_weather','Pre-weather bonus'],['after_weather','Active skill bonus']].map(([k,n])=>`<label class="field"><span>${n} ${help(k==='base'?'Defaults to 5 + giftedness × factor. Live import includes talent and nationality bonuses.':k==='before_weather'?'Skill bonus applied before the snow adjustment. Imported from the active nationality perk.':'Skill bonus applied after the weather adjustment. Live import includes focus and active effects such as pressing penalties.',n)}</span><input data-skill-modifier="${k}" type="number" step="0.01" min="${k==='base'?1:-1000}" max="1000" value="${m[k]}"></label>`).join('')}<label class="field">Giftedness factor<select id="calc-genius-factor">${[1,2,3,4,5].map(v=>`<option value="${v}" ${v===gf?'selected':''}>${v}</option>`).join('')}</select></label></div><button class="text-button" id="calc-skill-auto">Use automatic potential</button></details>`;
}
function bindCalculatorSkillModifiers(){
 $$('[data-skill-modifier]').forEach(input=>input.onchange=()=>{
  if(!input.checkValidity())return;
  const p=calc.scene.players.find(p=>p.id===calc.selected);
  p.skill_modifiers??={base:5+p.giftedness*(calc.scene.genius_factor??3),before_weather:0,after_weather:0,head_class_bonus_included:false};
  p.skill_modifiers[input.dataset.skillModifier]=Number(input.value);p.skill_modifiers.snow_penalty=null;if(calc.contactContext?.players?.[p.id])calc.contactContext.players[p.id].skill_baseline=null;calculateScene();
 });
 $('#calc-genius-factor')?.addEventListener('change',e=>{calc.scene.genius_factor=Number(e.target.value);for(const p of calc.scene.players)if(p.skill_modifiers)p.skill_modifiers.snow_penalty=null;if(calc.contactContext?.players?.[p.id])calc.contactContext.players[p.id].skill_baseline=null;calculateScene();});
 $('#calc-skill-auto')?.addEventListener('click',()=>{const p=calc.scene.players.find(p=>p.id===calc.selected);p.skill_modifiers=null;if(calc.contactContext?.players?.[p.id])calc.contactContext.players[p.id].skill_baseline=null;render();});
}

function calculatorCrossResults(r){
 return `<div class="calc-outcome-head"><span>CROSS OUTCOMES</span><strong>${(r.success*100).toFixed(1)}% <small>Goal from cross</small></strong></div><div class="calc-cross-outcomes">${r.outcomes.map((o,i)=>`<div class="calc-cross-outcome" ${i>0&&r.contests[i-1]?.players.length?`data-calc-contest="${i-1}" tabindex="0"`:''}><span>${esc(o.label)}</span><b>${(o.probability*100).toFixed(2)}%</b><div class="calc-prob-track"><i style="width:${o.probability*100}%;--outcome-color:${i===0?'#9dcec1':'#d4aa8b'}"></i></div></div>`).join('')}</div><details class="calc-cross-ranges"><summary>Cross and heading potentials</summary>${r.contests.map(c=>`<p>${esc(c.label)}: ${c.attack_min}–${c.attack} / ${c.defence_min}–${c.defence}</p>`).join('')}</details>`;
}

function calculatorCrossReplayResult(f){
 return `<div class="calc-cross-replay ${f.success?'win':'loss'}"><small>SEEDED CROSS REPLAY · CONDITIONAL</small><strong>${esc(f.outcome)}</strong><div class="calc-cross-trace">${f.stages.map(t=>`<div><span title="${esc(t.label)} · potential ${t.potential}">${esc(t.label)}</span><b>${t.potential===0?'':t.potential===1&&t.against==null?Number(t.roll.toFixed(4)):t.roll}${t.against!=null?` <small>vs ${t.against}</small>`:''}</b></div>`).join('')}</div><p>${f.turn_summary?esc(f.turn_summary)+' · ':''}${f.raw.length} generator values · index ${f.start_index} → ${f.next_index}</p>${f.warnings?.length?`<details><summary>Replay limits</summary>${f.warnings.map(w=>`<p>${esc(w)}</p>`).join('')}</details>`:''}</div>`;
}
