function calculatorGoalConsequences(goals,human=0){
 return [{kind:'goal-scored',text:'Goal scored',value:goals?.[human]},
  {kind:'goal-allowed',text:'Goal allowed',value:goals?.[1-human]}].filter(c=>c.value>0);
}
function calculatorLineGoalConsequences(line,human=0){
 const reply=line.opponent_reply;
 const goals=[...(reply?.native_ai?.available&&reply.native_goal_delta||line.goals||[0,0])];
 if(reply?.native_ai?.opponent_scores===true)goals[1-human]=Math.max(goals[1-human]||0,1);
 return calculatorGoalConsequences(goals,human);
}
function calculatorConsequenceBadges(items){
 return items.map(c=>`<strong class="calc-consequence-${c.kind}">${esc(c.text)}</strong>`).join('');
}
function calculatorSearchConsequences(step,human=0){
 const contacts=(step.contacts||[]).flatMap(c=>{
  const r=c.resolution||{},items=[];
  if(r.card===2)items.push({kind:'red',text:(r.second_yellow?'Second yellow / red card: ':'Red card: ')+c.offender_name});
  else if(r.card===1)items.push({kind:'yellow',text:'Yellow card: '+c.offender_name});
  if(r.injured){
   const days=r.injury_duration??r.recovery_days;
   items.push({kind:'injury',text:'Injury: '+c.victim_name+(Number.isFinite(days)?' / '+days+' days':'')});
  }
  return items;
 });
 return calculatorGoalConsequences(step.goal_delta,human).concat(contacts,(step.events||[]).filter(e=>e.startsWith('Yellow card for timewasting:')).map(text=>({kind:'yellow',text})));
}
function calculatorSearchConsequenceSummary(line,human=0){
 const steps=[...(line.steps||[]),...(line.opponent_reply?.native_ai?.available?(line.opponent_reply.example||[]):[])];
 return [...new Set(steps.flatMap(step=>calculatorSearchConsequences(step,human)).map(c=>c.text))].join(' / ');
}
// Review-only recommendations from a cloned capture. Never executes a game action.

function calculatorStepOutcome(step,human=0){
 const goals=calculatorGoalConsequences(step.goal_delta,human),outcome=step.outcome||'';
 if(!goals.length)return outcome;
 const title=goals.map(g=>g.text).join(' · ');
 if(['tackle','rollup'].includes(step.action))return title+' · Tackle wins possession on the goal square';
 return /goal/i.test(outcome)?outcome:title+' · '+outcome;
}
function calculatorStepPossession(step){
 if(!step.ball_owner_name||step.restart_choice)return '';
 if(step.goal_delta?.some(n=>n>0)){
  const at=step.predicted_ball_position;
  return at&&[5,6].includes(at[0])?'Next kickoff: '+step.ball_owner_name:'';
 }
 return 'Ball with '+step.ball_owner_name;
}

function calculatorSearchStepLabel(step,captured){

 if(step.action==='end_turn')return '<strong>End turn</strong>';
 if(step.action==='restart_finish')return '<strong>Keep remaining positions · Finish setup</strong>';

 const action=({save_substitution:'Save manager backup',substitute_now:'Substitute now',substitute:'Queue substitution',penalty_defend:'Defend penalty',penalty_aim:'Aim penalty',restart_taker:'Select taker',restart_place:'Place player',restart_mark:'Mark attacker',restart_wall:'Join wall',restart_finish:'Finish placements'})[step.action]||calculatorActions[step.action]||step.action;

 const receiver=step.receiver_name||(step.receiver!=null?captured.scene.players.find(p=>p.id===step.receiver)?.name:null);

 if(step.action==='swap'&&receiver)return `<strong>${esc(step.name)} ↔ ${esc(receiver)}</strong> · Swap positions`;

 const noTarget=['hold','restart_taker','restart_wall','restart_finish','substitute','substitute_now','save_substitution'].includes(step.action);

 const target=noTarget?'':['precision','power','cannon','olympic'].includes(step.action)?'goal':['penalty_aim','penalty_defend'].includes(step.action)?calculatorPenaltyLabel(step.restart_choice.cell):step.target[1]<0||step.target[1]>6?'Touchline '+String.fromCharCode(65+step.target[0]):String.fromCharCode(65+step.target[0])+(step.target[1]+1);

 const player=step.target_player_name||(['pass','lofted','longpass','cross','layoff','restart_mark'].includes(step.action)?receiver:null);

 if(player){

  const beyond=step.target_player_position&&step.target.some((v,i)=>v!==step.target_player_position[i]);

  const destination=step.action==='restart_mark'?' · '+esc(target):['cross','layoff'].includes(step.action)&&beyond?' · '+(step.action==='cross'?'delivery ':'receive at ')+esc(target):step.action==='rollup'&&beyond?' · follow through':'';

  return `<strong>${esc(step.name)} → ${esc(player)}</strong> · ${esc(action)}${destination}`;

 }

 return `<strong>${esc(step.name)}</strong> · ${esc(action)}${target?' → '+esc(target):''}${step.receiver!=null&&receiver?' · '+esc(receiver):''}`;

}

function calculatorSearchScoreline(line,human){
 const native=line.opponent_reply?.native_ai?.available&&line.opponent_reply.native_goal_delta;
 const goals=native||line.goals;
 return (line.opponent_reply?.ending?.kind==='human_goal'?'Human turn scores':native?'After opponent reply':line.stop)+' · '+goals[human]+' goals for, '+goals[1-human]+' against';
}
function calculatorSearchReplyRisk(line){
 const r=line.opponent_reply;
 if(!r)return Number.isFinite(line.reply_goal_risk_upper_bound)&&line.reply_goal_risk_upper_bound===0?'No reply before period ends':'Reply risk not evaluated';
 if(r.ending?.kind==='human_goal')return 'Goal · AI reply not needed';
 const native=r.native_ai;
 if(!native?.available||typeof native.opponent_scores!=='boolean')return 'Unknown · native AI not forecast';
 return native.opponent_scores?'Opponent scores':'No opponent goal in native reply';
}
function calculatorStepRolls(step){
 const pairs=(step.draws||[]).filter(p=>Array.isArray(p)&&p.length===2&&p.every(Number.isFinite));
 if(!pairs.length)return '';
 const detail=pairs.map((p,i)=>(step.draw_labels?.[i]||'Contest '+(i+1))+': '+p[0]+' vs '+p[1]).join(' · ');
 return `<small class="calc-step-rolls" title="${esc(detail)}" aria-label="Predicted RNG rolls: ${esc(detail)}">Rolls ${pairs.slice(0,3).map(p=>p[0]+' : '+p[1]).join(' · ')}${pairs.length>3?' · +'+(pairs.length-3):''}</small>`;
}
function calculatorSearchEvents(step){
 return (step.events||[]).filter(event=>!event.startsWith('Yellow card for timewasting:')).map(event=>`<div class="calc-play-event">${esc(event)}</div>`).join('');
}
function calculatorReplyEnding(reply){
 const e=reply.ending;
 return e?`<div class="calc-reply-ending" role="status" data-ending="${esc(e.kind)}"><strong>${esc(e.title)}</strong><span>${esc(e.detail)}</span></div>`:'';
}
function calculatorSearchAutomaticMoves(step){
 const moves=step.automatic_moves||[];
 const square=t=>String.fromCharCode(65+t[0])+(t[1]+1);
 return moves.length?`<details class="calc-automatic-moves"><summary>Automatic repositioning: ${moves.length} player${moves.length===1?'':'s'}</summary><ul>${moves.map(m=>`<li><strong>${esc(m.name)}</strong> ${esc(square(m.from))} &rarr; ${esc(square(m.to))}<span>${esc(m.reason)}</span></li>`).join('')}</ul></details>`:'';
}
function calculatorNativeReplyDetails(reply,setupPreview=false,human=0){
 if(reply.ending?.kind==='human_goal')return `<div class="calc-native-reply"><strong class="calc-consequence-goal-scored">Goal scored</strong><p>The forecast stops at your goal; no AI reply is needed.</p></div>`;
 const known=reply.native_ai?.available&&typeof reply.native_ai.opponent_scores==='boolean';
 const captured={scene:{players:[]}};
 return `<div class="calc-native-reply"><strong>${known?'Expected AI response':reply.ending&&!['half_time','full_time'].includes(reply.ending.kind)?'Setup decision next':'AI reply not predicted'}</strong>${reply.native_ai?.opponent_scores===true?'<strong class="calc-consequence-goal-allowed">Goal allowed</strong>':''}${setupPreview?'<p class="calc-reply-setup-scope">Applies only after the exact recommended setup and continuation. Refresh after making the setup.</p>':''}<p>${known?(reply.native_ai.opponent_scores?'Opponent scores.':'No opponent goal in this response.')+(['half_time','full_time'].includes(reply.ending?.kind)?'':reply.possession_probability===1?' Your team has the ball.':' Your team does not have the ball.'):esc(reply.native_ai?.reason||'The AI reply could not be evaluated. The goal risk is unknown.')}</p>${calculatorAdviceSteps(reply.example||[],captured,human)}${calculatorReplyEnding(reply)}<details><summary>Prediction details</summary><p>${esc(reply.native_ai?.reason||'No complete AI response available.')}</p><p>${reply.replays} AI actions replayed using the captured AI and match random generators.</p>${(reply.warnings||[]).map(w=>`<p>${esc(w)}</p>`).join('')}</details></div>`;
}
function calculatorSearchValuation(line,human=0){
 const v=line.valuation;if(!v)return '';
 const number=n=>(n>=0?'+':'')+Number(n||0).toFixed(1);
 return `<details class="calc-search-valuation"><summary>Why this recommendation</summary><div><p>Score ${number(line.score)} · Higher is better under the selected priority.</p><span>${Object.entries({Goals:v.goals,Possession:v.possession,Pressure:v.pressure||0,Motivation:v.motivation||0,Energy:v.energy,Cards:v.cards,Injuries:v.injuries,Restarts:v.restarts,'Positional XP':v.positional_xp||0}).map(([label,value])=>esc(label)+' '+number(value)).join(' · ')}</span><p>Open Forecast for the expected AI actions. Search details describe limits; this is the best explored line, not a guaranteed optimum.</p></div></details>`;
}

function calculatorSearchStage(text){

 calc.searchStage=text;

 const primary=$('#calc-evaluate');if(primary){primary.disabled=!!calc.searchBusy;primary.setAttribute('aria-busy',String(!!calc.searchBusy));primary.textContent=text||calculatorRecommendLabel();}

 const board=$('#calc-analyze');if(board)board.disabled=!!calc.searchBusy||!calc.drawSnapshot||!calc.contactContext;

 const read=$('#calc-live');if(read)read.disabled=!!calc.searchBusy;

 const status=$('#calc-live-status');if(status)status.textContent=text||'';

}

function calculatorReviewCaptureKey(){return JSON.stringify([calc.scene,calc.drawSnapshot,calc.contactContext,calc.nativeAiSnapshot||null,calc.executionSnapshot||null]);}
function calculatorSearchCapture(copy=false){
 const input={scene:calc.scene,snapshot:calc.drawSnapshot,context:calc.contactContext,nativeAiSnapshot:calc.nativeAiSnapshot||null};
 if(calc.executionSnapshot)input.executionSnapshot=calc.executionSnapshot;
 if(calc.liveReviewCapture&&calc.liveReviewKey===calculatorReviewCaptureKey())input.liveReviewCapture=calc.liveReviewCapture;
 return copy?clone(input):input;
}
function calculatorLiveKey(live){return JSON.stringify([live.scene,live.draw_snapshot,live.contact_context,live.native_ai_snapshot||null,live.penalty_readout||null,live.execution_snapshot||null,live.fixture_observation||null,live.fixture_epoch||null,live.live_review_capture||null]);}

async function evaluateCalculatorTurn({live=true}={}){

 if(calc.searchBusy)return;

 if(!live&&(!calc.drawSnapshot||!calc.contactContext)){toast('Read the running game before analyzing the board.',true);return;}

 calc.searchBusy=true;calculatorSearchStage(live?'Reading game…':'Searching…');

 const priority=calc.searchPriority||'balanced';
 const follow=calc.matchPlan||null;

 let dialog,captured,r,key,nextLive,allowEndTurn=true;

 try{

  for(let attempt=0;attempt<2;attempt++){

   let liveKey;

   if(live){

    const current=nextLive||await invoke('read_live_match',{priority:calc.searchPriority});liveKey=calculatorLiveKey(current);

    if(state.page!=='calculator'||priority!==calc.searchPriority)return;

    await applyCalculatorLive(current);
    if(calc.halftimeAdvice){calc.searchBusy=false;render();return;}
    if(penaltyWorkspaceActive()){
     const latest=await invoke('read_live_match',{priority:calc.searchPriority});
     if(liveKey!==calculatorLiveKey(latest)){
      if(attempt===1)throw new Error('The penalty position changed during analysis. Leave it at your choice and refresh.');
      nextLive=latest;continue;
     }
     calc.searchBusy=false;render();return;
    }

   }

   if(!calc.drawSnapshot||!calc.contactContext)throw new Error('The current match has no readable planning state.');

   captured=calculatorSearchCapture(true);

   key=JSON.stringify(captured);calculatorSearchStage('Searching…');

   if(follow!==(calc.matchPlan||null))throw new Error('The match plan no longer applies here. Compare the current clubs before choosing a plan.');
   if(!captured.nativeAiSnapshot)throw new Error('AI reply prediction is unavailable. '+((calc.notices||[]).find(n=>n.startsWith('Native AI audit capture unavailable:'))||'Refresh the match to read the opponent before recommending moves.'));
   allowEndTurn=follow?calculatorMatchPlanAllowsEndTurn(follow,captured,key):true;
   r=follow?await invoke('evaluate_match_policy',{...captured,plan:follow.plan,clubs:follow.clubs,allowEndTurn,requested:follow.scoringObjectives||null})
    :await invoke('evaluate_turn',{...captured,options:{priority}});

   if(state.page!=='calculator'||priority!==calc.searchPriority||follow!==(calc.matchPlan||null)||key!==JSON.stringify(calculatorSearchCapture())){

    toast('The calculator position or priority changed. Recommend again.',true);return;

   }

   if(live){

    calculatorSearchStage('Checking current position…');

    const latest=await invoke('read_live_match',{priority:calc.searchPriority});

    if(liveKey!==calculatorLiveKey(latest)){

     if(attempt===1)throw new Error('The match kept changing during analysis. Leave it at a planning turn and recommend again.');

     nextLive=latest;calculatorSearchStage('Position changed · updating…');continue;

    }

   }

   break;

  }

  if(state.page!=='calculator'||priority!==calc.searchPriority||follow!==(calc.matchPlan||null)||key!==JSON.stringify(calculatorSearchCapture())){toast('The calculator position or priority changed. Recommend again.',true);return;}

  if(follow)follow.last={clock:calculatorMatchPlanClock(captured.context),key,action:r.lines[0]?.steps[0]?.action,allowEndTurn};
  calc.recommendations={result:r,captured};calc.recommendationIndex=0;calc.recommendationStep=null;calc.panel='recommendations';calc.searchBusy=false;render();
 }catch(e){dialog?.remove();toast(e.message||String(e),true);}

 finally{calc.searchBusy=false;calculatorSearchStage('');}

}
