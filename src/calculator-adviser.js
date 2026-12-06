'use strict';
function calculatorOpeningForecast(f,title='Opening forecast'){
 if(!f)return `<p class="muted"><strong>${esc(title)}:</strong> Forecast unavailable. Substitution advice is still usable.</p>`;
 const yours=f.steps||[],ai=f.reply||[],sequence=f.human_starts?[...yours,...ai]:ai,first=sequence[0];
 const outcome=f.goals?.[0]>0?'Goal scored':f.goals?.[1]>0?'Goal allowed':f.complete?'No goal in this opening':f.stop||'Forecast incomplete';
 const kind=f.goals?.[0]>0?'goal-scored':f.goals?.[1]>0?'goal-allowed':'';
 const describe=step=>calculatorSearchStepLabel(step,{scene:{players:[]}});
 const list=(steps,markFirst=false)=>`<ol class="calc-opening-steps">${steps.map((step,i)=>`<li>${markFirst&&i===0?'<strong>First play:</strong> ':''}${describe(step)} <span class="muted">· ${esc(step.outcome)}</span>${calculatorStepRolls(step)}${calculatorConsequenceBadges(calculatorSearchConsequences({...step,goal_delta:null}))}</li>`).join('')}</ol>`;
 const humanConsequences=calculatorConsequenceBadges(yours.flatMap(step=>calculatorSearchConsequences({...step,goal_delta:null})));
 const scope=f.human_starts?'Your opening turn, then the AI reply.':'The opponent plays first. These are its predicted moves before your first turn.';
 const finish=f.stop==='Human turn'?'Your turn next':f.stop==='Goal scored'?'Goal · opening ends here':f.stop==='Setup decision next'?'Set-piece setup next · refresh after placements':f.stop==='Period ended'?'Period ends':f.stop||'Next decision';
 return `<div class="calc-opening-forecast"><div class="calc-opening-heading"><strong>${esc(title)}</strong><span class="${kind?'calc-consequence-'+kind:''}">${esc(outcome)}</span></div>${humanConsequences}<p class="muted">${esc(scope)}</p>${first&&f.human_starts?`<p class="calc-opening-first"><strong>First play:</strong> ${describe(first)} — ${esc(first.outcome)}</p>`:''}${f.human_starts?`<details><summary>Your recommended opening · ${yours.length} moves</summary>${list(yours)}</details>`:''}${ai.length?`<strong class="calc-opening-ai-label">${f.human_starts?'Then the AI replies':'Expected AI turn'}</strong>${list(ai,!f.human_starts)}`:f.human_starts?'':'<p>No AI moves could be forecast.</p>'}<p class="calc-opening-ending"><strong>${esc(finish)}</strong>${!f.complete?' · Forecast stops here; later outcomes are unknown.':''}</p></div>`;
}
function calculatorHalftimeWorkspace(){
 const a=calc.halftimeAdvice;
 const changes=a.substitutions.map(c=>`<li><strong>${esc(c.outgoing_name)} → ${esc(c.incoming_name)}</strong><p>${esc(c.reason)} · Energy ${Math.round(c.outgoing_energy)} → ${Math.round(c.incoming_energy)}</p></li>`).join('');
 const fatigue=(a.fatigue||[]).map(p=>`<li><strong>${esc(p.name)} · ${Math.round(p.energy)} energy</strong><p>${esc(p.reason)}</p></li>`).join('');
 const names={yell:'Yell',inspire:'Inspire',relax:'Relax',important:'Important'};
 const effects={yell:'Immediate Sporting Anger, with an energy cost across the squad.',inspire:'Adds to the motivation meter; an immediate boost is not guaranteed.',relax:'Improves energy recovery for the second half.'};
 const options=a.manager_options.filter(o=>!o.unavailable).map(o=>`<li><strong>${esc(names[o.kind])} · Level ${o.level}</strong><p>${o.cost} ${o.currency==='fame'?'fame':'national reputation'} · ${esc(effects[o.kind]||'')}</p></li>`).join('');
 const manager=`<h2>Manager talk</h2><p>${esc(a.manager_note)}</p>${options?`<ul>${options}</ul><p>Open <strong>Motivation</strong> in the game to choose a talk.</p>`:''}`;
 const outlook=a.opening?sectionTabs('halftime-outlook',[
  {id:'opening',label:'Opening forecast',html:calculatorOpeningForecast(a.opening.selected,a.substitutions.length?'After recommended substitutions':'Keep current XI')+`<p class="muted">${esc(a.opening.note)}</p><details><summary>Compare current XI · ${a.opening.compared} setups tested</summary>${calculatorOpeningForecast(a.opening.baseline,'Keep current XI')}</details>`},
  {id:'manager',label:'Manager talk',html:manager}
 ]):manager;
 return heading('LIVE MATCH','Half-time advice','Make interval decisions before starting the second half.')+calculatorModeTabs('live')+`<div class="calc-halftime-grid"><section class="card"><div class="calc-plan-heading"><h2>Substitutions</h2><button class="button subtle" id="calc-live">Refresh halftime advice</button></div><label class="calc-priority-control">Priority <select id="calc-halftime-priority">${Object.entries(calculatorSearchPriorities).map(([k,v])=>`<option value="${k}" ${calc.searchPriority===k?'selected':''}>${esc(v.label)}</option>`).join('')}</select></label><p>${a.changes_left} substitutions remaining.</p>${changes?`<ol class="calc-halftime-changes">${changes}</ol>`:fatigue?'<p><strong>No substitution selected under this priority.</strong></p>':'<p><strong>Keep the current XI.</strong> No clear improvement under this priority was found among legal bench changes.</p>'}${fatigue?`<ul class="calc-halftime-changes">${fatigue}</ul>`:''}<p>Use <strong>Substitute</strong> on the halftime screen to make these changes, then refresh this advice.</p></section><section class="card">${outlook}</section></div><p class="muted">${a.warnings.map(esc).join(' ')}</p><p>Start <strong>Second Half</strong> in the game, then refresh here for live move advice.</p><button class="button primary" id="calc-evaluate" ${calc.searchBusy?'disabled':''}>${esc(calc.searchStage||calculatorRecommendLabel())}</button>`;
}
function calculatorRestartInstructions(){
 const p=calculatorRestartPhase();if(p?.kind==='penalty')return calculatorRestartPanel();
 return `<div class="calc-seeded-summary"><strong>${calculatorRestartTitle(p)} · ${calc.contactContext.restarts[p.active_team].turns_remaining} placements remaining</strong><span>${p?.active_team===p?.kick_team?'Follow the listed setup changes. If instructed to finish, leave the other players where they are.':'Select a recommendation to inspect defender positions and marking assignments. Make those placements in the game, then recommend again.'}</span></div>`;
}
function calculatorPitchCoordinates(){
 return `<g class="calc-coordinates" pointer-events="none">${Array.from({length:12},(_,x)=>[2,307].map(y=>`<text x="${42+x*60}" y="${y}">${String.fromCharCode(65+x)}</text>`).join('')).join('')}${Array.from({length:7},(_,y)=>[0,744].map(x=>`<text x="${x}" y="${36+y*40}">${y+1}</text>`).join('')).join('')}</g>`;
}
function calculatorAdviceSteps(steps,captured,human,interactive=false,lineIndex=0){
 return `<ol class="calc-advice-steps">${steps.map((step,j)=>`<li>${interactive?`<button class="calc-step-button ${(lineIndex===(calc.recommendationIndex||0)&&j===(calc.recommendationStep??0))?'active':''}" data-advice-step="${lineIndex},${j}">`:'<div class="calc-step-button">'}<i>${j+1}</i><span>${calculatorSearchStepLabel(step,captured)}<small>${step.action==='restart_finish'?'Leave all other players in their current positions.':esc(calculatorStepOutcome(step,human))}${calculatorStepPossession(step)?' · '+esc(calculatorStepPossession(step)):''}</small></span>${interactive?'</button>':'</div>'}${calculatorStepRolls(step)}${calculatorSearchEvents(step)}${calculatorSearchAutomaticMoves(step)}${calculatorConsequenceBadges(calculatorSearchConsequences(step,human))}</li>`).join('')}</ol>`;
}
function calculatorAdviceForecastGap(line){
 const r=line.opponent_reply;
 if(line.corner_attack&&!line.corner_attack.delivery_evaluated)return null;
 if((line.goals||[]).some(n=>n>0))return null;
 if(['human_goal','half_time','full_time'].includes(r?.ending?.kind)||r?.native_ai?.available&&typeof r.native_ai.opponent_scores==='boolean')return null;
 if(!r&&line.stop==='Period ended')return {title:'Period ends · No AI reply needed',detail:'The period ends after these moves. Refresh when play resumes.'};
 if(r?.ending&&!['half_time','full_time'].includes(r.ending.kind))return {title:r.ending.title+' · Setup decision next',detail:r.ending.detail+' The rest of the reply depends on the setup. Make the placements, then refresh.'};
 if(!r&&line.complete===false)return {title:'Partial turn · AI reply not predicted',detail:line.stop==='Search replay budget reached'||line.stop==='Search decision limit reached'?'The search stopped before finishing your turn. These moves have been evaluated, but the remaining moves and AI reply have not. Play the first move, then refresh.':(line.stop||'No replayable continuation found')+'. The remaining turn and AI reply have not been evaluated. Refresh after your next move.'};
 return {title:'AI reply not predicted',detail:r?.native_ai?.reason||'No complete AI reply is available for this sequence. The goal risk is unknown; refresh the match and recommend again.'};
}
function calculatorAdviceOutcome(line,human){
 if(line.corner_attack&&!line.corner_attack.delivery_evaluated)return 'Kick outcome not evaluated';
 const goals=calculatorLineGoalConsequences(line,human);
 if(goals.length)return goals.map(g=>g.text).join(' · ');
 const r=line.opponent_reply;
 if(r?.ending?.kind==='half_time')return 'Half-time after this sequence';
 if(r?.ending?.kind==='full_time')return 'Full-time after this sequence';
 if(r?.native_ai?.available&&r.native_ai.opponent_scores===false)return r.possession_probability===1?'No goal conceded · Your team has the ball':'No goal conceded · Opponent has the ball';
 return calculatorAdviceForecastGap(line)?.title||'AI reply not predicted';
}
function calculatorCornerPreview(line,captured,human){
 const a=line.corner_attack;if(!a)return '';
 return `<details class="calc-corner-preview"><summary>Expected kick after AI setup</summary><p>Preview only. Refresh after the AI places its defenders before taking the kick.</p><h4>AI defensive placements</h4>${calculatorAdviceSteps(a.defensive_setup,captured,human)}<h4>Your kick and continuation</h4>${calculatorAdviceSteps(a.continuation,captured,human)}</details>`;
}
function calculatorRecommendationsPanel(){
 const advice=calc.recommendations;
 if(!advice)return `<div class="calc-advice-empty"><h3>${calculatorRestartPhase()?.kind==='corner'?(calculatorCornerAttacking()?'Plan an attacking corner':'Find a corner defense'):'Find your next move'}</h3><p>Press Recommend to compare moves from the current game, including the AI response.</p></div>`;
 const {result:r,captured}=advice;
 const setup=r.initial_phase==='corner',selected=r.lines[calc.recommendationIndex||0];
 const scope=selected?.corner_attack?'Make these changes in the game. After the AI sets its defense, refresh before taking the kick.':setup?'Make every listed placement in the game, then refresh. The forecast assumes this exact setup.':'Play the first move in the game, then refresh for updated advice. The remaining moves show the expected continuation.';
 return `<div class="calc-advice-guidance">${scope}</div><div class="calc-search-lines">${r.lines.map((line,i)=>{
  const attacking=setup&&calculatorCornerAttacking(captured.context?.restarts?.map(x=>x.phase).find(p=>p?.kind==='corner')||calculatorRestartPhase(),r.human_team);
  const title=i===0?(setup?(attacking?'Recommended attacking setup':'Recommended defensive setup'):'Recommended moves'):'Alternative '+i;
  const allSteps=[...line.steps,...(line.corner_attack?.continuation||[]),...(line.opponent_reply?.example||[])];
  const events=[...new Map(allSteps.flatMap(step=>calculatorSearchConsequences(step,r.human_team)).filter(c=>!c.kind.startsWith('goal-')).map(c=>[c.text,c])).values()];
  const gap=calculatorAdviceForecastGap(line);
  return `<details class="calc-advice-line" ${i===(calc.recommendationIndex||0)?'open':''}><summary data-advice-line="${i}"><b>${title}</b><span>${esc(calculatorAdviceOutcome(line,r.human_team))}</span></summary><div class="calc-search-consequences">${calculatorConsequenceBadges(calculatorLineGoalConsequences(line,r.human_team))}${calculatorConsequenceBadges(events)}</div>${gap?`<p class="calc-forecast-scope">${esc(gap.detail)}</p>`:''}${line.corner_attack?'<p class="calc-forecast-scope">Outcome includes predicted AI setup and the kick.</p>':''}${calculatorAdviceSteps(line.steps,captured,r.human_team,true,i)}${line.positional_xp_gain?`<p class="calc-xp-gain">Positional XP +${Number(line.positional_xp_gain.toFixed(1))}</p>`:''}${calculatorCornerPreview(line,captured,r.human_team)}${calculatorSearchValuation(line,r.human_team)}</details>`;
 }).join('')||'<p>No complete recommendation found. Refresh and try again; no outcome is certified.</p>'}</div><details class="calc-search-coverage"><summary>Search details &amp; limitations</summary><p>${(r.elapsed_ms/1000).toFixed(1)}s · ${r.replays} replays${r.cache_hit?' · cached':''}${r.budget_exhausted?' · search limit reached':''}</p>${r.warnings.map(w=>`<p>${esc(w)}</p>`).join('')}${(r.rejected_reasons||[]).map(w=>`<p>${esc(w)}</p>`).join('')}</details>`;
}
function calculatorRecommendedReplyPanel(){
 const advice=calc.recommendations,line=advice?.result.lines[calc.recommendationIndex||0];
 if(!line)return '<p>Request a recommendation to see its forecast.</p>';
 const {result:r,captured}=advice;
 const gap=calculatorAdviceForecastGap(line);
 return calculatorCornerPreview(line,captured,r.human_team)+(line.opponent_reply?calculatorNativeReplyDetails(line.opponent_reply,(line.steps||[]).some(s=>s.restart_choice),r.human_team):`<div class="calc-native-reply"><strong>${esc(gap?.title||'AI reply not predicted')}</strong><p>${esc(gap?.detail||'No complete AI reply is available.')}</p></div>`);
}
function calculatorRecommendationOverlay(){
 const advice=calc.recommendations;if(!advice)return '';
 const line=advice.result.lines[calc.recommendationIndex||0];if(!line)return '';
 const positions=new Map(advice.captured.scene.players.map(p=>[p.id,[p.x,p.y]]));
 const steps=[...line.steps.map((step,i)=>({step,label:String(i+1),enemy:false})),...[...(line.corner_attack?.defensive_setup||[]),...(line.corner_attack?.continuation||[])].map(step=>({step,hidden:true})),...(line.opponent_reply?.example||[]).map((step,i)=>({step,label:'R'+(i+1),enemy:true}))];
 const xy=([x,y])=>[42+x*60,32+y*40];
 return `<g class="calc-recommendation-overlay" pointer-events="none">${steps.map(({step,label,enemy,hidden},index)=>{
  if(!step.actor||['end_turn','hold','restart_finish','restart_taker'].includes(step.action)){for(const [id,at] of step.projected_positions||[])positions.set(id,at);return '';}
  const from=positions.get(step.actor);if(!from||!step.target)return '';
  const to=step.target,cl=enemy?'reply':'human',a=xy(from),b=xy(to);
  if(['move','dribble','swap','restart_place','restart_mark','restart_wall','flankrun','breakin'].includes(step.action))positions.set(step.actor,to);
  for(const move of step.automatic_moves||[])positions.set(move.player,move.to);
  for(const [id,at] of step.projected_positions||[])positions.set(id,at);
  if(hidden||enemy!==(calc.planSide==='reply'))return '';
  const focus=calc.recommendationStep==null||index===calc.recommendationStep;
  const marked=step.restart_choice?.kind==='cover'?positions.get(step.restart_choice.target):null,m=marked&&xy(marked);
  return `<g class="calc-plan-step ${cl} ${focus?'focused':'muted'}"><title>${esc(step.name+' · '+(calculatorActions[step.action]||step.action)+' · '+calculatorStepOutcome(step,advice.result.human_team))}</title><path d="M${a.join(' ')}L${b.join(' ')}"/>${m?`<path class="calc-mark-link" d="M${b.join(' ')}L${m.join(' ')}"/><circle class="calc-marked-attacker" cx="${m[0]}" cy="${m[1]}" r="20"/>`:''}<circle class="calc-plan-destination" cx="${b[0]}" cy="${b[1]}" r="22"/><g transform="translate(${b[0]+21} ${b[1]-19})"><circle r="10"/><text y="3">${label}</text></g></g>`;
 }).join('')}${(()=>{const selected=calc.recommendationStep==null?(calc.planSide==='reply'?line.opponent_reply?.example?.at(-1):line.steps.at(-1)):line.steps[calc.recommendationStep];const at=selected?.predicted_ball_position;if(!at)return '';const [x,y]=xy(at);return `<g class="calc-predicted-ball" transform="translate(${x} ${y})"><title>Predicted ball: ${esc(selected.ball_owner_name||'loose')} · ${String.fromCharCode(65+at[0])}${at[1]+1}</title><circle r="7"/><path d="m0 -4 4 3-2 5h-4l-2-5Z"/></g>`;})()}</g>`;
}
function bindCalculatorRecommendations(){
 $$('[data-plan-side]').forEach(b=>b.onclick=()=>{calc.planSide=b.dataset.planSide;calc.recommendationStep=null;calc.panel=calc.planSide==='reply'?'draw':'recommendations';render();});
 $$('[data-advice-line]').forEach(b=>b.addEventListener('click',e=>{e.preventDefault();calc.recommendationIndex=Number(b.dataset.adviceLine);calc.recommendationStep=null;render();}));
 $$('[data-advice-step]').forEach(b=>b.onclick=()=>{
  const [i,j]=b.dataset.adviceStep.split(',').map(Number),advice=calc.recommendations,step=advice.result.lines[i].steps[j];
  calc.recommendationIndex=i;calc.recommendationStep=j;calc.planSide='human';calc.menu=false;calc.skillPreview=null;
  if(step.restart_choice){const c=step.restart_choice;calc.restartPlayer=c.player??null;calc.restartTarget=c.position||null;calc.restartCover=c.target??null;if(c.player)calc.selected=c.player;}
  else if(step.actor&&j===0){calc.scene.actor=step.actor;calc.scene.action=step.action;calc.scene.target=[...step.target];calc.scene.receiver=step.receiver;calc.selected=step.actor;}
  render();
 });
}
