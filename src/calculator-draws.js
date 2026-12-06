'use strict';
// Captured generator state stays in memory, separate from persisted scenarios/saves.
function calculatorDrawPanel(){
 const s=calc.drawSnapshot;
 if(!s)return '<p class="calc-draw-note">Refresh the match to capture its random generators.</p>';
 return `<details class="calc-draw-meta-details"><summary>Captured draw state · ${calc.drawCaptured||'live'}</summary><div class="calc-draw-meta"><span>Seed<strong>${s.generator.seed}</strong></span><span>Draw count<strong>${s.generator.index}</strong></span><span>Mode<strong>${['Normal','Reduced','Favourable','Reduced+'][s.low_random]}</strong></span></div>${calculatorTurnStatus()}<p class="calc-draw-note">${s.balanced?'Balanced roll history is included.':'Unbalanced draws.'} Refresh after a real play.</p></details><h3 class="calc-individual-prediction-title">Selected play prediction</h3><div id="calc-draw-result" aria-live="polite">${calc.drawResult||'<p class="calc-draw-note">Select a legal play on the board.</p>'}</div>`;
}
function calculatorTurnStatus(){
 const c=calc.contactContext,t=c?.turn_state;if(!t)return '';
 const phase=calculatorRestartPhase();if(phase)return `<p class="calc-draw-note" id="calc-turn-status">${phase.active_team===0?'Home':'Away'} placements · ${c.restarts[phase.active_team].turns_remaining} left · ${Math.floor(c.game.duration+(t.duration_base||0))} min · Period ${t.period}</p>`;
 const active=c.restarts?.findIndex(r=>r.turns_remaining>0),side=active>=0?active:c.game.ball_team_turn,moves=c.restarts?.[side]?.turns_remaining,minute=Math.floor(c.game.duration+(t.duration_base||0));
 return `<p class="calc-draw-note" id="calc-turn-status">${side===0?'Home':'Away'} turn · ${moves} ${moves===1?'move':'moves'} left · ${minute} min · Period ${t.period}</p>`;
}
function bindCalculatorDraws(){
 $('#calc-draw-refresh')?.addEventListener('click',()=>$('#calc-live').click());
 $('#calc-draw-mode')?.addEventListener('change',e=>{calc.drawCustom=e.target.value==='custom';calc.drawResult='';render();});
 for(let i=0;i<2;i++){
  $(`#calc-draw-potential-${i}`)?.addEventListener('input',e=>{if(!e.target.checkValidity())return;calc.drawPotentials||=[10,4];calc.drawPotentials[i]=Number(e.target.value);updateCalculatorDraws();});
  $(`#calc-draw-gift-${i}`)?.addEventListener('change',e=>{calc.drawGifts||=[0,0];calc.drawGifts[i]=Number(e.target.value);updateCalculatorDraws();});
 }
 $('#calc-draw-attempts')?.addEventListener('change',e=>{calc.drawAttempts=Number(e.target.value);updateCalculatorDraws();});
}
async function updateCalculatorDraws(){
 const el=$('#calc-draw-result'),snapshot=calc.drawSnapshot;
 if(!el||!snapshot||calc.panel!=='draw')return;
 if(calculatorRestartPhase()){el.innerHTML='<p class="calc-draw-note">Placements do not consume RNG draws. The recommended opponent reply above includes the proposed setup; individual-play inspection is available after completing placements.</p>';return;}
 const seq=calc.drawSeq=(calc.drawSeq||0)+1,s=calc.scene,a=s.players.find(p=>p.id===s.actor);
 if(!calc.drawCustom&&(['kickaway','clearance','header_clearance','am_feint','hard_tackle','swap','end_turn','hold','pressing','precision','power','pass','lofted','move','dribble','flankrun','breakin','olympic','throwin','rollup','feint','nutmeg','cannon','longpass','layoff'].includes(s.action)||(s.action==='tackle'&&calc.contactContext))){
  if(!calc.analysis?.legal){el.textContent=calc.analysis?.reason||'Select a legal play.';return;}
  if(!calc.contactContext){el.textContent='Read the running game to capture player contact state and the independent injury-duration generator.';return;}
  el.textContent='Replaying the selected play…';
  try{const f=await invoke('forecast_play',{scene:clone(s),snapshot:clone(snapshot),context:clone(calc.contactContext)});if(seq!==calc.drawSeq||state.page!=='calculator'||calc.panel!=='draw')return;calc.drawResult=calculatorMovementReplayResult(f);$('#calc-draw-result').innerHTML=calc.drawResult;}
  catch(e){if(seq===calc.drawSeq&&$('#calc-draw-result'))$('#calc-draw-result').textContent=e.message||String(e);}
  return;
 }
 if(!calc.drawCustom&&s.action==='cross'){
  if(!calc.analysis?.legal){el.textContent=calc.analysis?.reason||'Select a legal cross.';return;}
  el.textContent='Replaying the full cross…';
  try{const f=await invoke('forecast_cross',{scene:clone(s),snapshot:clone(snapshot),context:calc.contactContext?clone(calc.contactContext):null});if(seq!==calc.drawSeq||state.page!=='calculator'||calc.panel!=='draw')return;calc.drawResult=calculatorCrossReplayResult(f);$('#calc-draw-result').innerHTML=calc.drawResult;}
  catch(e){if(seq===calc.drawSeq&&$('#calc-draw-result'))$('#calc-draw-result').textContent=e.message||String(e);}
  return;
 }
 let duel,label;
 if(calc.drawCustom){duel={potentials:calc.drawPotentials||[10,4],giftedness:calc.drawGifts||[0,0],teams:[a.team,1-a.team],attempts:calc.drawAttempts||1};label='Custom duel';}
 else{
  const c=calc.analysis?.legal&&!calc.skillPreview&&!['lofted','cross'].includes(s.action)?calc.analysis.contests[0]:null;
  if(!c){el.innerHTML='<p class="calc-draw-note">Choose a supported play, or use custom displayed potentials.</p>';return;}
  const d=s.players.find(p=>p.id===c.players[0]);
  duel={potentials:[c.attack_potential,c.defence_potential],giftedness:[a.giftedness,d?.giftedness||0],teams:[a.team,d?.team??1-a.team],attempts:1};
  label=c.label;
 }
 if(duel.potentials.some(v=>!Number.isInteger(v)||v<1||v>10000)){el.innerHTML='<p class="calc-draw-note">Potentials must be whole numbers from 1 to 10000.</p>';return;}
 el.innerHTML='<p class="calc-draw-note">Replaying captured draws…</p>';
 try{
  const f=await invoke('forecast_draws',{snapshot:clone(snapshot),duel});
  if(seq!==calc.drawSeq||state.page!=='calculator'||calc.panel!=='draw')return;
  calc.drawResult=`<div class="calc-draw-verdict ${f.won?'win':'loss'}"><small>CONDITIONAL DUEL FORECAST</small><strong>${f.won?'Attacker succeeds':'Defender stops play'}</strong><span>${esc(label)} · potential ${duel.potentials.join(' vs ')}</span><div class="calc-draw-rolls">${f.attempts.map((r,i)=>`<div class="calc-draw-score"><small>${f.attempts.length>1?'Try '+(i+1):'Draw'}</small><strong><b>${r.rolls[0]}</b><span>:</span><b>${r.rolls[1]}</b></strong></div>`).join('')}</div></div><small class="calc-draw-note">${f.raw.length} draws consumed · next index ${f.next_index}</small>`;
  $('#calc-draw-result').innerHTML=calc.drawResult;
 }catch(e){if(seq===calc.drawSeq&&$('#calc-draw-result'))$('#calc-draw-result').textContent=e.message||String(e);}
}

function calculatorMovementReplayResult(f){
 const name=id=>calc.scene.players.find(p=>p.id===id)?.name||String(id);
 const updates=new Set(['restart-move','offside-move','availability','action-effect','turn-effect']);
 const row=t=>`<div class="${!t.rolls&&!t.contact?.checks?.length&&!t.contact?.injured&&!t.contact?.card?'calc-trace-state':''}"><span>${esc(name(t.actor))}${t.kind==='delivery'?' / landing factor':t.kind==='aerial-intercept'?' / shared landing factor':t.opponent!=null?' / '+esc(name(t.opponent)):''}<small>${esc(t.detail)}</small></span><b>${t.rolls?t.rolls.join(' : '):''}</b></div>${t.contact&&(t.contact.injured||t.contact.card)?`<div class="calc-contact-result"><span>${t.contact.injured?'Injury · '+t.contact.recovery_days+(t.contact.recovery_days===1?' day':' days'):''}${t.contact.card?(t.contact.injured?' · ':'')+(t.contact.card===2?'Red card':'Yellow card'):''}${t.contact.second_yellow?' (second yellow)':''}</span></div>`:''}${t.contact?.checks?.length?`<details><summary>Contact checks</summary>${t.contact.checks.map(c=>`<p>${esc(c.kind)}: ${c.roll.toFixed(2)} / ${c.chance.toFixed(2)}%</p>`).join('')}</details>`:''}`;
 const steps=f.stages.filter(t=>!updates.has(t.kind)&&!(t.kind==='possession'&&t.detail===f.outcome)),changes=f.stages.filter(t=>updates.has(t.kind));
 return `<div class="calc-cross-replay ${f.success?'win':'loss'}"><small>SEEDED PLAY REPLAY · CONDITIONAL</small><strong>${esc(f.outcome)}</strong><div class="calc-cross-trace">${steps.map(row).join('')}</div>${changes.length?`<details class="calc-player-updates"><summary>Player updates · ${changes.length}</summary><div class="calc-cross-trace">${changes.map(row).join('')}</div></details>`:''}<p>${f.raw.length} match draws · index ${f.start_index} → ${f.next_index}${f.campaign_raw.length?' · '+f.campaign_raw.length+' injury-duration '+(f.campaign_raw.length===1?'draw':'draws'):''}</p></div><details class="calc-draw-history"><summary>Replay limits</summary>${f.warnings.map(w=>`<p>${esc(w)}</p>`).join('')}</details>`;
}
