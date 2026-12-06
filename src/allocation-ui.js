'use strict';
function help(text,label='Help'){return `<span class="help-dot" tabindex="0" role="button" aria-label="${esc(label+': '+text)}" data-help="${esc(text)}">?</span>`;}
function allocationPanel(p){return `<div class="allocation-budget"><div><span class="eyebrow">LEVEL-BASED ATTRIBUTE BUDGET</span><strong id="allocation-total"></strong></div><button class="text-button" type="button" id="allocation-reset">Reset allocation & level</button></div><label class="field player-allocation-profile">Develop as<select id="player-allocation-profile" name="allocation_profile"></select><small>This choice stays with the player in Touchline and is used by Apply squad allocations.</small></label><div class="attribute-edit">${FTAGRules.names.map((name,i)=>`<label class="field"><span>${name} ${help(FTAGRules.attributeHelp[i],name)}</span><span class="point-stepper"><button type="button" data-point="${i}" data-step="-1" aria-label="Decrease ${name}">−</button><input name="attr-${i}" aria-label="${name} points" type="number" min="1" max="300" step="1" required value="${p.attributes[i]}"><button type="button" data-point="${i}" data-step="1" aria-label="Increase ${name}">+</button></span></label>`).join('')}</div><div id="allocation-feedback" role="status" aria-live="polite"></div><div class="allocation-heading"><h3>Development roles</h3><span>ACC / PAS / DEF / CTR</span></div><div id="allocation-presets" class="allocation-presets"></div><div id="allocation-reason" class="allocation-reason"></div><p class="allocation-footnote">Presets are tactical recommendations. Opponents, position and skill counters affect results. Giftedness changes progression and skill potential, not this point budget.</p>`;}
function bindAllocation(p){
 const form=$('#player-form'),input=i=>form.elements.namedItem(`attr-${i}`),read=()=>[0,1,2,3].map(i=>Number(input(i).value));
 let values=[...p.attributes],selected=p._selected_profile||RoleProfiles.preset(p,state.save.path).id,presetPage=0;
 function context(){return {...p,level:Number(form.elements.namedItem('level').value),class:Number(form.elements.namedItem('class').value),skills:p.skills.map((s,i)=>({...s,id:form.elements.namedItem(`skill-${i}`).value,level:Number(form.elements.namedItem(`skill-level-${i}`).value)}))};}
 function options(){return RoleProfiles.presets(context());}
 function weight(){const list=options();return (list.find(r=>r.id===selected)||list[0]).w;}
 function write(v,message){values=[...v];v.forEach((n,i)=>input(i).value=n);$('#allocation-feedback').textContent=message;refresh();}
 function summary(before,after){const changes=after.map((n,i)=>n===before[i]?'':`${FTAGRules.names[i]} ${n-before[i]>0?'+':''}${n-before[i]}`).filter(Boolean);return changes.length?changes.join(' · '):'No points moved.';}
 function refresh(){
  const c=context();let total;try{total=FTAGRules.budget(c.level);}catch{return;}
  const used=read().reduce((a,b)=>a+b,0);
  $('.profile-heading .muted').textContent=`Level ${c.level} · Age ${form.elements.namedItem('age').value}`;
  $('.profile-heading .class-badge').textContent=FTAGRules.classInfo(c).label;
  $('#allocation-total').textContent=`${used} / ${total} points · Level ${c.level}`;
  $('#allocation-total').classList.toggle('budget-invalid',used!==total);
  const list=options();if(!list.some(r=>r.id===selected))selected=RoleProfiles.preset(c,state.save.path).id;const selector=$('#player-allocation-profile');selector.innerHTML=list.map(r=>`<option value="${r.id}" ${r.id===selected?'selected':''}>${esc(r.name)}</option>`).join('');
  const pages=Math.ceil(list.length/6);presetPage=Math.min(presetPage,pages-1);
  const heading=$('.allocation-heading>span');
  heading.innerHTML='ACC / PAS / DEF / CTR'+(pages>1?` <button type="button" id="preset-previous" aria-label="Previous role presets" ${presetPage===0?'disabled':''}>‹</button> ${presetPage+1}/${pages} <button type="button" id="preset-next" aria-label="Next role presets" ${presetPage===pages-1?'disabled':''}>›</button>`:'');
  $('#preset-previous')?.addEventListener('click',()=>{presetPage--;refresh();});
  $('#preset-next')?.addEventListener('click',()=>{presetPage++;refresh();});
  $('#allocation-presets').innerHTML=list.slice(presetPage*6,presetPage*6+6).map(r=>{const v=FTAGRules.allocate(total,r.w);return `<button type="button" class="allocation-preset ${selected===r.id?'selected':''}" data-preset="${r.id}" aria-pressed="${selected===r.id}"><span>${esc(r.name)}</span><strong>${v.join(' / ')}</strong></button>`;}).join('');
  $('#allocation-reason').textContent=list.find(r=>r.id===selected).why;
  $$('[data-preset]').forEach(b=>b.onclick=()=>{const before=read();selected=b.dataset.preset;const r=options().find(r=>r.id===selected),next=FTAGRules.allocate(total,r.w);write(next,`${r.name} applied. ${summary(before,next)}`);});
 }
 function change(i,n){try{const total=FTAGRules.budget(context().level),next=FTAGRules.transfer(values,i,n,total,weight());write(next,summary(values,next));}catch(e){toast(e.message,true);}}
 [0,1,2,3].forEach(i=>input(i).addEventListener('change',()=>change(i,input(i).value)));
 $$('[data-point]').forEach(b=>b.onclick=()=>change(Number(b.dataset.point),Number(input(Number(b.dataset.point)).value)+Number(b.dataset.step)));
 form.elements.namedItem('level').addEventListener('change',()=>{try{const total=FTAGRules.budget(context().level);const next=FTAGRules.normalize(values,total,weight());write(next,`Level budget updated. ${summary(values,next)}`);}catch(e){toast(e.message,true);}});
 form.elements.namedItem('class').addEventListener('change',()=>{refresh();$('#class-help').dataset.help=FTAGRules.classDescription(context());});
 $$('select[name^="skill-"],input[name^="skill-level-"]').forEach(el=>el.addEventListener('change',()=>{refresh();$$('[data-skill-help]').forEach(h=>{const s=form.elements.namedItem(`skill-${h.dataset.skillHelp}`).value;h.dataset.help=FTAGRules.skillHelp[s]||'Empty skill slot. Set level and training days to zero.';});}));
 $('#player-allocation-profile').onchange=e=>{selected=e.target.value;const r=options().find(r=>r.id===selected);write(FTAGRules.allocate(FTAGRules.budget(context().level),r.w),r.name+' applied. Stage player changes to remember this profile.');};
 $('#allocation-reset').onclick=()=>{form.elements.namedItem('level').value=p.level;selected=RoleProfiles.preset(p,state.save.path).id;write(p.attributes,'Original staged allocation and level restored.');};
 refresh();
}
function installTooltips(){let tip=null,source=null;function hide(){tip?.remove();tip=null;source?.removeAttribute('aria-describedby');source=null;}function show(el){if(source===el)return;hide();source=el;tip=document.createElement('div');tip.id='rule-tooltip';tip.className='rule-tooltip';tip.setAttribute('role','tooltip');tip.textContent=el.dataset.help;el.setAttribute('aria-describedby',tip.id);(el.closest('dialog')||document.body).append(tip);const box=el.getBoundingClientRect(),size=tip.getBoundingClientRect();tip.style.left=Math.max(12,Math.min(innerWidth-size.width-12,box.left))+'px';tip.style.top=(box.bottom+size.height+12<innerHeight?box.bottom+8:Math.max(12,box.top-size.height-8))+'px';}
 document.addEventListener('pointerover',e=>{const el=e.target.closest('[data-help]');if(el)show(el);else if(!e.target.closest('.rule-tooltip'))hide();});document.addEventListener('focusin',e=>{const el=e.target.closest('[data-help]');if(el)show(el);else hide();});document.addEventListener('click',e=>{const el=e.target.closest('[data-help]');if(el){e.preventDefault();show(el);}else hide();});document.addEventListener('keydown',e=>{if(e.key==='Escape')hide();});document.addEventListener('scroll',hide,true);document.addEventListener('close',hide,true);window.addEventListener('resize',hide);
}

function tierSkillCap(p,i){return p.skill_caps?.[i]??(FTAGRules.classInfo(p).tier===0?0:FTAGRules.classInfo(p).tier===1?(i===0?1:0):Math.min(3,(p.skills[i]?.level||0)+(p.skills[i]?.progress?1:0)));}
function validatePlayerTierEdits(old,next){
 const ids=next.skills.map(s=>s.id).filter(Boolean);if(new Set(ids).size!==ids.length)throw Error('A player cannot learn the same talent in two slots.');
 for(const key of ['class','class2','class_star'])if(!(next._actions?.length)&&(next[key]!==old[key]))throw Error('Class, tier and specialisation points must remain synchronized with the native perk tree.');
 for(let i=0;i<next.skills.length;i++){const skill=next.skills[i],original=old.skills[i],cap=tierSkillCap(old,i);if(JSON.stringify(skill)===JSON.stringify(original))continue;if(skill.id&&skill.id!==original.id&&old.skill_plan&&!old.skill_plan.some(o=>o.id===skill.id))throw Error('Choose a talent from this player’s native skill draw.');if((skill.id&&cap===0)||skill.level>cap||(skill.progress&&skill.level>=cap))throw Error(`Talent ${i+1}: this tier and perk tree allow maximum level ${cap}. Training requires an unlocked next level.`);}
}
function bindTierControls(p){
 const form=$('#player-form');
 p.skills.forEach((skill,i)=>{const selector=form.elements.namedItem('skill-'+i),row=selector?.closest('.skill-row');if(!row)return;const cap=tierSkillCap(p,i),level=form.elements.namedItem('skill-level-'+i),remaining=form.elements.namedItem('skill-progress-'+i),total=form.elements.namedItem('skill-total-'+i);level.max=cap;
 const note=document.createElement('small');note.className='tier-lock-note';note.textContent=cap?`Current tier / perk-tree limit: level ${cap}.`:'Locked by current tier / perk tree.';row.append(note);
 if(!cap){selector.hidden=true;const display=document.createElement('input');display.readOnly=true;display.value=skill.id?human(skill.id):'Locked slot';selector.after(display);level.readOnly=true;remaining.readOnly=true;total.readOnly=true;}
 const update=()=>{const locked=!cap||Number(level.value)>=cap;remaining.readOnly=locked;total.readOnly=locked;remaining.min=0;total.min=0;if(locked&&Number(level.value)!==skill.level){remaining.value=0;total.value=0;}};
 level.addEventListener('change',update);update();
 });
}
