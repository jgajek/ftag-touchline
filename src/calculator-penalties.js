// Read-only advice: the actual aim or dive is selected in the game.
function penaltyWorkspaceActive(){return !!calc.penaltyReadout&&calc.penaltyView!==false;}
async function readCalculatorPenaltyAdvice(){
  calc.penaltyAdvice=null;calc.penaltyError='';calc.penaltyPlanStep=null;
  if(!calc.penaltyReadout||!calc.drawSnapshot)return;
  const follow=calc.matchPlan||null,captured=calculatorSearchCapture(true),penalty=clone(calc.penaltyReadout);
  const key=JSON.stringify([captured,penalty]);
  const current=()=>follow===(calc.matchPlan||null)&&key===JSON.stringify([calculatorSearchCapture(),calc.penaltyReadout]);
  if(follow)follow.last=null; // A penalty interrupts any passive end-turn cycle.
  try{
    const advice=await invoke('forecast_penalty',{scene:captured.scene,snapshot:captured.snapshot,penalty});
    if(!current())return;
    if(follow&&!penalty.shootout){
      if(!captured.nativeAiSnapshot||!captured.context?.restarts?.some(r=>r.phase?.kind==='penalty'))
        throw new Error('Refresh the match to capture the penalty decision before following this plan. Stop following the plan to use immediate penalty advice.');
      const next=await invoke('evaluate_match_policy',{...captured,plan:follow.plan,clubs:follow.clubs,allowEndTurn:true});
      if(!current())return;
      const step=next.lines[0]?.steps[0],cell=step?.restart_choice?.kind==='penalty_cell'?step.restart_choice.cell:null;
      calc.penaltyPlanStep=step;calc.recommendations={result:next,captured};calc.recommendationIndex=0;calc.recommendationStep=null;
      if(cell==null)throw new Error('The match plan requests a manager decision before the kick. Select Match board to inspect that decision, then refresh.');
      const chosen=advice.candidates.find(c=>c.cell===cell);
      if(!chosen)throw new Error('The match-plan penalty target is unavailable. Refresh the match.');
      advice.recommended_cell=cell;
      for(const candidate of advice.candidates)candidate.recommended=candidate.cell===cell;
      advice.guaranteed_success=advice.ai_cell!=null&&chosen.favourable;
      advice.summary=`Match plan: ${chosen.label}. Captured rolls predict ${chosen.outcome.replace('_',' ')}. Alternatives show their current outcomes.`;
    }
    if(current())calc.penaltyAdvice=advice;
  }
  catch(e){if(current())calc.penaltyError=e.message||String(e);}
}
async function refreshPenaltyWorkspace(){
  if(calc.searchBusy)return;calc.searchBusy=true;render();
  try{
    let next;
    for(let attempt=0;attempt<2;attempt++){
      const live=next||await invoke('read_live_match',{priority:calc.searchPriority}),key=calculatorLiveKey(live);
      await applyCalculatorLive(live);
      const latest=await invoke('read_live_match',{priority:calc.searchPriority});
      if(key===calculatorLiveKey(latest))break;
      if(attempt===1)throw new Error('The penalty position kept changing. Leave it at your choice and refresh.');
      next=latest;
    }
  }catch(e){calc.penaltyError=e.message||String(e);render();}
  finally{calc.searchBusy=false;render();}
}
function penaltyWorkspace(){
  const r=calc.penaltyReadout,a=calc.penaltyAdvice;
  const player=id=>calc.scene.players.find(p=>p.id===id)?.name||'Player';
  const shooting=a?.shooting??!!calc.drawSnapshot?.human?.[r.kick_team];
  const selected=calc.penaltySelected??a?.recommended_cell;
  const candidate=a?.candidates.find(c=>c.cell===selected);
  const markers=(r.markers||[[],[]]).map(row=>row.map(v=>`<span class="penalty-mark mark-${v}" title="${['Kick remaining','Goal','Miss or save'][v]}">${['·','✓','×'][v]}</span>`).join(''));
  const score=r.shootout?`<div class="penalty-scoreboard"><div><strong>Home</strong><div class="penalty-marks">${markers[0]}</div></div><div class="penalty-score"><b>${r.scores?.[0]??0} <span>:</span> ${r.scores?.[1]??0}</b><small>${r.sudden_death?'Sudden death':'Round '+r.round}</small></div><div><strong>Away</strong><div class="penalty-marks">${markers[1]}</div></div></div>`:'';
  const targets=calculatorPenaltyCells.map(c=>{
    const v=a?.candidates.find(v=>v.cell===c.cell),best=v?.recommended,ai=a?.ai_cell===c.cell;
    const detail=best?'★ Recommended':ai?(shooting?'AI dive':'AI aim'):v?(shooting?'Threshold '+v.accuracy_threshold:'Alternative dive'):'';
    return `<button class="penalty-target result-${v?.outcome||'unknown'} ${best?'recommended':''} ${selected===c.cell?'selected':''}" data-penalty-target="${c.cell}" ${calc.searchBusy?'disabled':''} aria-pressed="${selected===c.cell}" aria-label="${esc(c.label)}${v?', '+v.outcome:''}"><span class="penalty-target-label">${esc(c.label)}</span><strong>${v?({goal:'GOAL',save:'SAVE',miss:'MISS',on_target:'ON TARGET'}[v.outcome]):'—'}</strong><small>${detail}</small>${ai?`<span class="penalty-ai">${shooting?'AI DIVE':'AI AIM'}</span>`:''}</button>`;
  }).join('');
  const inspect=candidate?`<div class="penalty-inspect"><strong>Selected: ${esc(candidate.label)}</strong><p>${shooting?`Draw ${a.accuracy_roll} ${candidate.on_target?'≤':'>'} threshold ${candidate.accuracy_threshold}. `:''}Expected outcome: ${esc(candidate.outcome.replace('_',' '))}.</p></div>`:'';
  const details=a?`<dl><div><dt>Accuracy draw</dt><dd>${a.accuracy_roll} / 99</dd></div><div><dt>${shooting?'AI goalkeeper':'AI shooter'}</dt><dd>${a.ai_cell==null?'Manual choice':esc(calculatorPenaltyLabel(a.ai_cell))}</dd></div><div><dt>Prediction source</dt><dd>${esc(a.ai_source)}</dd></div></dl>${inspect}`:'';
  return heading('MATCH ANALYSIS',r.shootout?'Penalty shootout':'Penalty kick',shooting?'Choose an aim that stays on target and avoids the AI goalkeeper.':'Predict the AI shooter’s target and choose your dive.','')+calculatorMatchPlanBanner()+`<section class="penalty-workspace card ${shooting?'penalty-shooting':'penalty-defending'}">
    <div class="penalty-topline"><div><span class="penalty-role">${shooting?'YOUR KICK':'YOUR GOALKEEPER'}</span><h2>${esc(player(r.taker))} <span>vs</span> ${esc(player(r.keeper))}</h2></div><div class="penalty-actions"><button class="button subtle" id="penalty-board">Match board</button><button class="button primary" id="penalty-refresh" ${calc.searchBusy?'disabled':''}>${shooting?'Recommend penalty aim':'Recommend penalty save'}</button></div></div>
    ${score}<div class="penalty-content"><div class="penalty-stadium"><div class="penalty-goalmouth"><div class="penalty-net"></div><div class="penalty-targets" role="group" aria-label="${shooting?'Aim targets':'Goalkeeper dive targets'}">${targets}</div></div><div class="penalty-grass"><span class="penalty-spot"></span></div></div>
    <aside class="penalty-guidance" aria-live="polite"><span class="penalty-status ${a?.guaranteed_success?'success':''}">${a?(a.guaranteed_success?(shooting?'Scoring aim found':'Goal prevented'):shooting?'Review the available aims':'Prediction ready'):'Waiting for selection'}</span><h3>${a?esc(calculatorPenaltyLabel(a.recommended_cell)):'Refresh at your choice'}</h3><p>${esc(a?.summary||calc.penaltyError||'Read the game again at your penalty choice.')}</p>${details}
    <p class="penalty-instruction">${shooting?'Aim':'Dive'} in the game using its goal view. Refresh after each kick or any intervening play.</p><small class="penalty-captured">Captured ${esc(calc.drawCaptured||'just now')} · Read only</small></aside></div></section>`;
}
function bindPenaltyWorkspace(){
  clearTimeout(calc.timer);calc.seq++;calc.drawSeq=(calc.drawSeq||0)+1;
  $('#penalty-refresh').onclick=refreshPenaltyWorkspace;
  $('#penalty-board').onclick=()=>{calc.penaltyView=false;render();};
  $$('[data-penalty-target]').forEach(b=>b.onclick=()=>{calc.penaltySelected=Number(b.dataset.penaltyTarget);render();});
}
