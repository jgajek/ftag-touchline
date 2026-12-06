'use strict';
function calculatorRestartPhase(){return calc.contactContext?.restarts?.map(r=>r.phase).find(p=>p&&['throw_in','corner','free_kick','penalty'].includes(p.kind))||null;}
function calculatorCornerAttacking(phase=calculatorRestartPhase(),team=phase?.active_team){return phase?.kind==='corner'&&phase.kick_team===team;}
function calculatorRestartTitle(phase=calculatorRestartPhase()){
 return phase?.kind==='corner'?(calculatorCornerAttacking(phase)?'Attacking corner setup':'Corner defense'):phase?.kind==='free_kick'?'Free-kick setup':phase?.kind==='throw_in'?'Throw-in setup':'Match board';
}
function calculatorRecommendLabel(phase=calculatorRestartPhase()){
 if(calc.liveStateStale)return calc.liveStateChecking?'Checking game…':'Read game & recommend';
 const c=calc.contactContext,t=c?.turn_state;
 if(calc.halftimeAdvice||t?.terminated&&t.period===1)return 'Refresh half-time advice';
 if(t?.terminated)return 'Refresh match';
 if(!c)return 'Read game & recommend';
 const human=calc.drawSnapshot?.human?.findIndex(Boolean),side=human>=0?human:phase?.active_team;
 const setup=phase||c.restarts?.map((r,team)=>({kind:r.corner?'corner':r.free_kick?'free_kick':r.throw_in?'throw_in':r.goal_kick?'goal_kick':null,kick_team:team})).find(r=>r.kind);
 if(setup){
  const attack=setup.kick_team===(side??setup.kick_team);
  if(setup.kind==='corner')return attack?'Recommend corner attack':'Recommend corner defense';
  if(setup.kind==='free_kick')return attack?'Recommend free-kick attack':'Recommend free-kick defense';
  if(setup.kind==='penalty')return attack?'Recommend penalty aim':'Recommend penalty save';
  if(setup.kind==='throw_in')return phase?'Recommend throw-in setup':'Recommend throw-in';
  if(setup.kind==='goal_kick')return attack?'Recommend goal kick':'Recommend goal-kick defense';
 }
 if(t?.ball_age===0||c.restarts?.some(r=>r.first_move))return 'Recommend kickoff moves';
 return 'Recommend moves';
}
function calculatorRestartTakerStep(phase){return phase.move_count===(phase.kind==='free_kick'?4:0);}
function calculatorRestartBallOwner(){const side=calc.contactContext?.restarts?.findIndex(r=>r.ball_slot>=0);return side>=0?side*100+calc.contactContext.restarts[side].ball_slot+1:null;}
function resetCalculatorRestart(){calc.restartHistory=[];calc.restartPlayer=null;calc.restartTarget=null;calc.restartCover=null;calc.restartBusy=false;calc.restartRequest=(calc.restartRequest||0)+1;}
function calculatorRestartPlayers(phase){if(phase.kind==='penalty'){const p=phase.penalty,id=phase.active_team===phase.kick_team?p?.taker:p?.keeper;return calc.scene.players.filter(p=>p.id===id);}return calc.scene.players.filter(p=>{const n=calc.contactContext.players[p.id];return p.team===phase.active_team&&p.x>=0&&p.x<=11&&p.y>=0&&p.y<=6&&n&&!n.unavailable&&n.role&&n.role!=='gk';});}
function syncCalculatorRestartSelection(){const phase=calculatorRestartPhase();if(!phase)return;const players=calculatorRestartPlayers(phase),p=players.find(p=>p.id===calc.restartPlayer)||players.find(p=>p.id===calc.selected)||players[0];if(p){calc.restartPlayer=p.id;calc.selected=p.id;}}
function calculatorRestartCoverOptions(phase,at){if(!at||phase.kind!=='corner'||phase.active_team===phase.kick_team)return [];return calc.scene.players.filter(p=>p.team===phase.kick_team&&p.x===(phase.kick_team===0?10:1)&&Math.max(Math.abs(p.x-at[0]),Math.abs(p.y-at[1]))<=1);}
function calculatorRestartTileValid(x,y){const phase=calculatorRestartPhase(),players=calculatorRestartPlayers(phase),p=players.find(p=>p.id===calc.restartPlayer)||players[0];if(!p||calculatorRestartTakerStep(phase))return false;const at=calc.scene.players.find(p=>!p.wall&&p.x===x&&p.y===y),valid=y>=0&&y<=6&&(x>=1&&x<=10||[0,11].includes(x)&&y===3);if(!valid)return false;if(phase.kind==='free_kick'){const empty=!calc.scene.players.some(q=>q.x===x&&q.y===y);return phase.move_count<4?(phase.wall_position?.[0]===x&&phase.wall_position?.[1]===y||empty&&(x!==p.x||y!==p.y)&&(x!==phase.ball[0]||y!==phase.ball[1])):empty&&(x!==p.x||y!==p.y);}if(phase.kind==='throw_in')return phase.move_count===1?(!at||at.team!==phase.active_team)&&Math.max(Math.abs(x-phase.ball[0]),Math.abs(y-phase.ball[1]))<=phase.throw_range:!at;if(phase.active_team===phase.kick_team)return !at||at.team!==phase.active_team&&calc.contactContext.players[at.id]?.role!=='gk';return !at||at.id===p.id&&calculatorRestartCoverOptions(phase,[x,y]).length>0;}
function calculatorRestartFieldEffects(){const phase=calculatorRestartPhase();if(!phase)return '';const at=calculatorRestartTakerStep(phase)?phase.ball:calc.restartTarget;return `<g class="calc-restart-effects" pointer-events="none">${calculatorRestartPlayers(phase).map(p=>`<circle cx="${42+p.x*60}" cy="${32+p.y*40}" r="22"/>`).join('')}${phase.kind==='free_kick'&&phase.wall_position?`<rect x="${12+phase.wall_position[0]*60}" y="${12+phase.wall_position[1]*40}" width="60" height="40" stroke-dasharray="5 3"/>`:''}${at?`<rect x="${12+at[0]*60}" y="${12+at[1]*40}" width="60" height="40"/>`:''}</g>`;}
function calculatorRestartUndo(){if(!calc.restartHistory?.length)return '';const old=calc.restartHistory[calc.restartHistory.length-1],noun=old.kind==='substitution'?'substitution':old.context.restarts.some(r=>r.phase?.kind==='penalty')?'penalty choice':'placement';return '<button class="button subtle" id="calc-restart-undo" '+(calc.restartBusy?'disabled':'')+' title="Undo the last simulated '+noun+'">Undo '+noun+'</button>';}
function calculatorRestartPanel(){
 const phase=calculatorRestartPhase();if(!phase)return '';
 if(phase.kind==='penalty')return calculatorPenaltyPanel(phase);
 const players=calculatorRestartPlayers(phase),chosen=players.find(p=>p.id===calc.restartPlayer)||players[0];
 const first=calculatorRestartTakerStep(phase),at=first?phase.ball:calc.restartTarget,covers=calculatorRestartCoverOptions(phase,at),cover=covers.find(p=>p.id===calc.restartCover)||covers[0];
 const total=phase.kind==='throw_in'?4:phase.kind==='free_kick'?7:6,side=phase.active_team===0?'Home':'Away',points=calc.contactContext.restarts[phase.active_team].turns_remaining;
 const title=calculatorRestartTitle(phase);
 const hint=phase.kind==='free_kick'&&phase.move_count<4?'Select a defender, then the wall square or an empty square. Multiple defenders can join the wall.':first?'Choose the taker, then confirm.':phase.kind==='throw_in'&&phase.move_count===1?`Select a player, then a square within ${phase.throw_range??'?'} tiles of the thrower.`:phase.kind==='corner'&&phase.active_team!==phase.kick_team?'Select a defender and a square. Choose a nearby attacker to mark when offered.':'Select a player, then a destination square on the pitch.';
 return `<div class="calc-restart-panel" aria-label="Restart placement"><div class="calc-restart-heading"><strong>${title}</strong><span>${side} placements · ${points} left</span><div class="calc-restart-steps" aria-label="${phase.move_count} of ${total} placements completed">${Array.from({length:total},(_,i)=>`<i class="${i<phase.move_count?'done':''}"></i>`).join('')}</div></div><p>${hint}</p><div class="calc-restart-controls"><label class="field"><span>${first?'Taker':'Player'}</span><select id="calc-restart-player" ${calc.restartBusy?'disabled':''}>${players.length?players.map(p=>`<option value="${p.id}" ${p.id===chosen?.id?'selected':''}>${esc(p.name)}</option>`).join(''):'<option value="">No available outfield player</option>'}</select></label><div class="calc-restart-destination"><small>Destination</small><strong>${at?(at[1]<0||at[1]>6?`Touchline ${String.fromCharCode(65+at[0])}`:`${String.fromCharCode(65+at[0])}${at[1]+1}`):'Select a square'}</strong></div>${covers.length?`<label class="field"><span>Mark attacker</span><select id="calc-restart-cover" ${calc.restartBusy?'disabled':''}>${covers.map(p=>`<option value="${p.id}" ${p.id===cover?.id?'selected':''}>${esc(p.name)}</option>`).join('')}</select></label>`:''}<button class="button primary" id="calc-restart-place" ${!chosen||!at||!first&&!calculatorRestartTileValid(at[0],at[1])||calc.restartBusy?'disabled':''}>${first?(phase.kind==='throw_in'?'Set thrower':phase.kind==='free_kick'?'Set free-kick taker':'Set corner taker'):covers.length?'Confirm marking':'Place player'}</button><button class="button subtle" id="calc-restart-skip" ${first||calc.restartBusy?'disabled':''} title="${first?'Choose the taker first':'Leave remaining players where they are and finish setup'}">Keep positions &amp; finish</button></div><small class="calc-restart-scope">Scenario preview · Clock, energy and RNG stay unchanged</small></div>`;
}
function calculatorRestartClick(x,y){
 if(calc.restartBusy)return;
 const phase=calculatorRestartPhase();if(!phase||phase.kind==='penalty')return;
 const p=calc.scene.players.find(p=>!p.wall&&p.x===x&&p.y===y),eligible=calculatorRestartPlayers(phase);
 if(p&&eligible.some(q=>q.id===p.id)){calc.restartPlayer=p.id;calc.selected=p.id;calc.restartTarget=null;calc.restartCover=null;}
 else if(p&&phase.kind==='corner'&&phase.active_team!==phase.kick_team&&p.team===phase.kick_team){const chosen=eligible.find(q=>q.id===calc.restartPlayer)||eligible[0];calc.restartCover=p.id;if(!calc.restartTarget&&chosen)calc.restartTarget=[chosen.x,chosen.y];}
 else{calc.restartTarget=[x,y];calc.restartCover=null;}
 calc.menu=false;calc.skillPreview=null;render();
}
async function applyCalculatorRestart(choice){
 if(calc.restartBusy)return;
 const before={scene:clone(calc.scene),context:clone(calc.contactContext),executionSnapshot:calc.executionSnapshot?clone(calc.executionSnapshot):null,fixtureObservation:calc.fixtureObservation?clone(calc.fixtureObservation):null,fixtureEpoch:calc.fixtureEpoch||null,liveReviewCapture:calc.liveReviewCapture||null,liveReviewKey:calc.liveReviewKey||null,snapshot:calc.drawSnapshot?clone(calc.drawSnapshot):null,selected:calc.selected,source:calc.source};
 const stamp=JSON.stringify([calc.scene,calc.contactContext]),request=calc.restartRequest=(calc.restartRequest||0)+1;
 calc.restartBusy=true;render();
 try{
  const next=await invoke('preview_restart',{scene:before.scene,context:before.context,choice,snapshot:before.snapshot});
  if(request!==calc.restartRequest||stamp!==JSON.stringify([calc.scene,calc.contactContext]))return;
  (calc.restartHistory||=[]).push(before);calc.scene=next.scene;calc.contactContext=next.contact_context;calc.executionSnapshot=null;calc.fixtureObservation=null;calc.fixtureEpoch=null;calc.liveReviewCapture=null;calc.liveReviewKey=null;if(next.draw_snapshot)calc.drawSnapshot=next.draw_snapshot;calc.source=next.penalty_result?next.penalty_result.outcome+' · accuracy '+next.penalty_result.accuracy_roll+' / '+next.penalty_result.accuracy_threshold:'Restart preview';calc.menu=false;calc.skillPreview=null;calc.drawResult='';calc.restartTarget=null;calc.restartPlayer=null;calc.restartCover=null;
  if(next.ready_for_play){const owner=calc.scene.players.find(p=>p.id===calc.scene.ball);if(owner){calc.scene.actor=owner.id;calc.selected=owner.id;if(calc.contactContext.restarts[owner.team].throw_in){calc.scene.action='throwin';const mates=calc.scene.players.filter(p=>p.team===owner.team&&p.id!==owner.id).sort((a,b)=>Math.max(Math.abs(a.x-owner.x),Math.abs(a.y-owner.y))-Math.max(Math.abs(b.x-owner.x),Math.abs(b.y-owner.y)));if(mates[0])calc.scene.target=[mates[0].x,mates[0].y];}else if(calc.contactContext.restarts[owner.team].free_kick){calc.scene.action='precision';calc.scene.target=[owner.team===0?11:0,3];}else if(calc.contactContext.restarts[owner.team].corner){calc.scene.action='cross';calc.scene.target=[owner.team===0?10:1,owner.y<3?5:1];}else{calc.scene.action='pass';const mate=calc.scene.players.filter(p=>p.team===owner.team&&p.id!==owner.id).sort((a,b)=>Math.max(Math.abs(a.x-owner.x),Math.abs(a.y-owner.y))-Math.max(Math.abs(b.x-owner.x),Math.abs(b.y-owner.y)))[0];if(mate)calc.scene.target=[mate.x,mate.y];}}}
 }catch(e){if(request===calc.restartRequest)toast(e.message||String(e),true);}
 finally{if(request===calc.restartRequest){calc.restartBusy=false;if(state.page==='calculator')render();}}
}
function bindCalculatorRestart(){
 const on=(id,event,handler)=>{const el=$(id);if(el)el[event]=handler;};
 const phase=calculatorRestartPhase();
 document.querySelectorAll('[data-penalty-cell]').forEach(button=>button.onclick=()=>applyCalculatorRestart({kind:'penalty_cell',cell:Number(button.dataset.penaltyCell)}));
 on('#calc-restart-undo','onclick',()=>{if(calc.restartBusy)return;const old=calc.restartHistory?.pop();if(!old)return;calc.scene=old.scene;calc.contactContext=old.context;calc.executionSnapshot=old.executionSnapshot||null;calc.fixtureObservation=old.fixtureObservation||null;calc.fixtureEpoch=old.fixtureEpoch||null;calc.liveReviewCapture=old.liveReviewCapture||null;calc.liveReviewKey=old.liveReviewKey||null;calc.drawSnapshot=old.snapshot;calc.selected=old.selected;calc.source=old.source;calc.restartTarget=null;calc.restartPlayer=null;calc.restartCover=null;calc.drawResult='';calc.menu=false;calc.restartRequest=(calc.restartRequest||0)+1;render();});
 on('#calc-restart-player','onchange',e=>{calc.restartPlayer=Number(e.target.value);calc.selected=calc.restartPlayer;calc.restartTarget=null;calc.restartCover=null;render();});
 on('#calc-restart-cover','onchange',e=>{calc.restartCover=Number(e.target.value);});
 on('#calc-restart-skip','onclick',()=>applyCalculatorRestart({kind:'skip'}));
 on('#calc-restart-place','onclick',()=>{if(!phase)return;const players=calculatorRestartPlayers(phase),p=players.find(p=>p.id===calc.restartPlayer)||players[0],at=calculatorRestartTakerStep(phase)?phase.ball:calc.restartTarget;if(!p||!at)return;const targets=calculatorRestartCoverOptions(phase,at),target=targets.find(p=>p.id===calc.restartCover)||targets[0];applyCalculatorRestart(target?{kind:'cover',player:p.id,position:at,target:target.id}:{kind:'place',player:p.id,position:at});});
}


function calculatorPenaltyPanel(phase){
 const p=phase.penalty,attacking=phase.active_team===phase.kick_team,defending=!attacking&&phase.move_count===2&&p?.fw_select!=null,known=calc.contactContext.restarts.every(r=>r.penalty_statistics_known),ready=(attacking&&[0,1].includes(phase.move_count)||defending&&known&&calc.drawSnapshot)&&!p?.continue_mode;
 const human=calc.drawSnapshot?.human?.[phase.active_team]!==false,enabled=ready&&human&&!calc.restartBusy;
 const taker=calc.scene.players.find(a=>a.id===p?.taker),keeper=calc.scene.players.find(a=>a.id===p?.keeper);
 const hint=p?.continue_mode?'Replace the injured penalty participant in the game, then read the match again.':!human?'Opponent penalty decision · the evaluator stops here.':!attacking?(!known||!calc.drawSnapshot?'Read the running game again to capture the penalty generator and history.':'Choose where the goalkeeper dives. The captured shot and RNG determine the result.'):'Choose a target in the goal. The opponent chooses the goalkeeper cell next.';
 return '<div class="calc-restart-panel calc-penalty-panel" aria-label="Penalty selection"><div class="calc-restart-heading"><strong>Penalty · '+(attacking?'Aim':'Goalkeeper')+'</strong><span>'+esc(taker?.name||'Taker')+' · '+esc(keeper?.name||'Keeper')+'</span></div><p>'+hint+'</p><div class="calc-penalty-cells" role="group" aria-label="Penalty goal targets">'+calculatorPenaltyCells.map(c=>'<button class="button subtle" data-penalty-cell="'+c.cell+'" style="grid-column:'+(c.x/172+1)+';grid-row:'+(c.y/90+1)+'" '+(!enabled?'disabled':'')+' aria-label="'+esc(c.label)+'"><span class="calc-penalty-dot" aria-hidden="true">◉</span><small>'+esc(c.label)+'</small></button>').join('')+'</div>'+(p?.fw_select!=null&&phase.move_count>=2?'<small>Selected shooting target: '+esc(calculatorPenaltyLabel(p.fw_select))+'</small>':'')+'<small class="calc-restart-scope">'+(attacking?'Scenario preview · Aiming keeps clock, energy and RNG unchanged':'Scenario replay · Includes the kick, rewards and resulting restart')+'</small></div>';
}
