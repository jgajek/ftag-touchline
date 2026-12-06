'use strict';
const calculatorActions={precision:'Precision shot',power:'Power shot',pass:'Ground pass',lofted:'Lofted pass',cross:'Cross · header',header_clearance:'Header clearance',clearance:'Clear into space',kickaway:'Kick away · touchline',tackle:'Tackle',hard_tackle:'Aggressive Tackle',am_feint:'False kick · AM',dribble:'Run / dribble',move:'Move without ball',hold:'Hold ball',end_turn:'End turn',pressing:'Pressing',swap:'Swap positions',flankrun:'Long flank run',breakin:'Winger inside break-in',olympic:'Olympic kick',throwin:'Throw-in',rollup:'Slide Tackle',feint:'Rainbow Feint',nutmeg:'Nutmeg',cannon:'Cannon Shot',longpass:'Long Pass',layoff:'Layoff Pass'};
const calculatorSearchPriorities={
 balanced:{label:'Balanced',description:'Balances attacking territory, shots on target, set pieces, Motivation, energy and player availability. Positional XP is a modest bonus; choose Positional XP to prioritize training.'},
 player_development:{label:'Player development',description:'Favors loan-player appearances and useful positional XP for loan players, youth, underused players and class development. Compares playing opportunities while retaining goal, card, injury and fatigue costs. Development weights are preferences, not extra XP awarded by the game.'},
 positional_xp:{label:'Positional XP',description:'Favors native positional XP awards over immediate match advantage. Injury and card costs remain; energy loss still counts.'},
 energy:{label:'Conserve energy',description:'Strongly favors conserving squad energy, especially below 50. Injury and card costs remain; match advantage and positional XP still count.'},
 win:{label:'Win-focused',description:'Prioritizes goals and the position after opponent replies while avoiding injuries. Long injuries to your players cost more than one goal against. XP and saved energy have no separate reward. This is not full-match win probability.'}
};
function readCalculatorSearchPriority(){try{const value=globalThis.localStorage?.getItem('touchline.search-priority.v1');return calculatorSearchPriorities[value]?value:'balanced';}catch{return 'balanced';}}
const calc={scene:null,selected:1,mode:'play',analysis:null,seq:0,timer:null,source:'Manual scenario',notices:[],panel:'player',menu:false,dragging:false,ignoreClicksUntil:0,searchPriority:readCalculatorSearchPriority()};
function calculatorPreset(kind='shot'){resetCalculatorRestart();calc.halftimeAdvice=null;let next=1;const p=(team,x,y,cls,attrs,name)=>({id:next++,team,x,y,class:cls,attributes:attrs,giftedness:2,energy:100,max_energy:100,class_active:true,abilities:{},name});const players=[p(0,0,3,'GK',[1,10,75,55],'Home keeper'),p(0,8,3,'CF',[90,10,20,70],'Forward'),p(0,7,1,'CM',[1,75,40,55],'Midfielder'),p(1,9,3,'CD',[1,15,65,30],'Centre back'),p(1,10,2,'DF',[1,20,70,35],'Cover defender'),p(1,11,3,'GK',[1,15,85,60],'Away keeper')];let scene={players,actor:2,ball:2,target:[11,3],action:'precision',rng:'normal',weather:'normal',genius_factor:3};if(kind==='pass'){scene.actor=3;scene.ball=3;scene.action='pass';scene.target=[8,3];}if(kind==='tackle'){scene.actor=4;scene.action='tackle';scene.target=[8,3];}if(kind==='dribble'){scene.action='dribble';scene.target=[9,4];}if(kind==='air'){scene.actor=3;scene.ball=3;scene.action='lofted';scene.target=[8,3];players[2].x=5;players[2].y=3;players[3].x=7;players[3].y=3;players[1].abilities.skill_head_play=2;players[3].abilities.skill_head_play=1;}if(kind==='cross'){scene.actor=3;scene.ball=3;scene.action='cross';scene.target=[10,5];players[2].x=10;players[2].y=1;players[1].x=9;players[1].y=3;players[1].abilities.skill_head_play=1;players[3].x=10;players[3].y=4;players[4].x=8;players[4].y=1;}if(kind==='skill'){players[1].abilities.skill_cannon_kick=2;}calc.preparation=null;calc.contactContext=null;calc.executionSnapshot=null;calc.fixtureObservation=null;calc.fixtureEpoch=null;calc.liveReviewCapture=null;calc.liveReviewKey=null;calc.nativeAiSnapshot=null;calc.penaltyReadout=null;calc.penaltyAdvice=null;calc.drawSnapshot=null;calc.drawResult='';calc.drawSeq=(calc.drawSeq||0)+1;calc.scene=scene;calc.selected=scene.actor;calc.analysis=null;calc.source='Manual scenario';calc.notices=[];calc.skillPreview=null;calc.menu=false;calc.mode='play';if(kind==='skill')calc.skillPreview={player:2,skill:'skill_cannon_kick'};}
function ensureCalculator(){if(!calc.scene){try{const s=JSON.parse(localStorage.getItem('touchline.play-lab.v2'));if(s&&Array.isArray(s.players)&&s.players.length>=2&&s.players.length<=22&&s.players.every(p=>p&&Number.isInteger(p.id)&&typeof p.name==='string'&&p.name.length<=80&&typeof p.class==='string'&&[0,1].includes(p.team)&&Number.isInteger(p.x)&&p.x>=0&&p.x<12&&Number.isInteger(p.y)&&((p.y>=0&&p.y<7)||(['throwin','clearance'].includes(s.action)&&p.id===s.actor&&[-1,7].includes(p.y)))&&Array.isArray(p.attributes)&&p.attributes.length===4&&p.attributes.every(v=>Number.isFinite(v)&&v>0&&v<=1000)&&Number.isInteger(p.giftedness)&&p.giftedness>=0&&p.giftedness<=5)&&s.players.some(p=>p.id===s.actor)&&s.players.some(p=>p.id===s.ball)&&Array.isArray(s.target)&&s.target.length===2&&s.target.every(Number.isInteger)&&['normal','rain','snow','hot'].includes(s.weather)&&s.players.every(p=>Number.isFinite(p.energy)&&Number.isFinite(p.max_energy)&&p.energy>=0&&p.max_energy>=1&&p.max_energy<=1000&&p.energy<=p.max_energy)&&s.players.every(p=>!p.abilities||(typeof p.abilities==='object'&&!Array.isArray(p.abilities)&&Object.entries(p.abilities).length<=48&&Object.entries(p.abilities).every(([k,v])=>k.length<=80&&Number.isInteger(v)&&v>=0&&v<=10)))&&calculatorActions[s.action]&&['normal','reduced','reduced_plus'].includes(s.rng))calc.scene=s;}catch{}if(!calc.scene)calculatorPreset();calc.selected=calc.scene.actor;}}
function calculatorModeTabs(active){return `<div class="calc-mode-tabs" aria-label="Match Advisor workspace">${[['live','Live match','calc-return-live'],['campaign','Game squads','calc-plan-campaign'],['save','Clubs from save','calc-plan-from-save']].map(([id,label,control])=>`<button type="button" class="button ${id===active?'primary':'subtle'}" id="${control}" ${id===active||(calc.searchBusy&&id!=='live')?'disabled':''}>${label}</button>`).join('')}</div>`;}
function calculatorPlanningPanels(key,setup,result,ready){return sectionTabs(key,[{id:'setup',label:'Match setup',html:setup},{id:'result',label:'Recommended plan',html:result,disabled:!ready}],ready?'result':'setup');}
function calculator(){
 if(calc.preparationMode==='campaign')return calculatorCampaignPreparationWorkspace();
 if(calc.preparationMode==='save')return calculatorSavedPreparationWorkspace();
 if(calc.halftimeAdvice)return calculatorHalftimeWorkspace();
 if(!calc.contactContext)return heading('MATCH ADVICE','Match Advisor','Choose live move advice or prepare a squad before kickoff.')+calculatorMatchPlanBanner()+`<div class="calc-start-options"><section class="card"><h2>Live match</h2><p>Read the tactical pitch and recommend your next moves, including the AI reply.</p><button class="button primary" id="calc-evaluate" ${calc.searchBusy?'disabled':''}>${esc(calc.searchStage||'Read game & recommend')}</button><details><summary>Kickoff comparison</summary><p>Compare the current starting setup before the first action.</p><button class="button subtle" id="calc-prepare" ${calc.searchBusy?'disabled':''}>Compare live kickoff</button></details></section><section class="card"><h2>Game squads</h2><p>Open Squad → Opponent in the game to plan your XI, formation and tactics.</p><button class="button" id="calc-plan-campaign" ${calc.searchBusy?'disabled':''}>Plan squad &amp; formation</button></section><section class="card"><h2>Clubs from save</h2><p>Choose two clubs from a saved campaign and compare match plans.</p><button class="button" id="calc-plan-from-save" ${calc.searchBusy?'disabled':''}>Choose clubs from save</button></section></div><p id="calc-live-status" aria-live="polite"></p>`;
 if(penaltyWorkspaceActive())return penaltyWorkspace();
 syncCalculatorRestartSelection();calc.mode='play';
 const phase=calculatorRestartPhase(),p=calc.scene.players.find(p=>p.id===calc.selected)||calc.scene.players[0];
 return heading('LIVE MATCH','Match Advisor','Your next moves and their predicted outcomes.')+calculatorModeTabs('live')+`<div class="calculator-toolbar card calc-live-toolbar"><span class="scope-label">${esc(calc.source)}</span><span class="calc-match-weather">${esc({normal:'Normal weather',rain:'Rain',snow:'Snow',hot:'Heat'}[calc.scene.weather])}</span><label class="calc-priority-control" title="${esc(calculatorSearchPriorities[calc.searchPriority].description)}">Priority <select id="calc-search-priority">${Object.entries(calculatorSearchPriorities).map(([k,v])=>`<option value="${k}" ${calc.searchPriority===k?'selected':''}>${esc(v.label)}</option>`).join('')}</select></label><button class="button subtle" id="calc-live" title="Read the pitch without calculating new advice">Read match</button>${calc.penaltyReadout?'<button class="button subtle" id="penalty-open">Penalty view</button>':''}<button class="button primary" id="calc-evaluate" ${calc.searchBusy?'disabled':''}>${esc(calc.searchStage||calculatorRecommendLabel(phase))}</button></div>
 ${calculatorMatchPlanBanner()}
 <div class="calculator-layout calc-live-layout ${calc.panel==='preparation'?'calc-show-preparation':''}"><section class="calculator-field card" ${calc.panel==='preparation'?'hidden':''}><div class="calc-field-head"><div><strong>${calculatorRestartTitle(phase)}</strong><small id="calc-source">${esc(calc.source)}</small></div><span class="calc-board-key"><button data-plan-side="human" class="${calc.planSide!=='reply'?'active':''}"><i></i> Your sequence</button><button data-plan-side="reply" class="${calc.planSide==='reply'?'active':''}"><i class="opponent"></i> Predicted reply</button></span></div><div id="calc-pitch">${calculatorPitchContents()}</div><div id="calc-field-status" class="calc-pitch-foot">${calculatorEffectsStatus()}</div><div id="calc-summary" aria-live="polite">${calculatorSummary()}</div><div id="calc-live-status" aria-live="polite">${esc(calc.searchStage||'')}</div></section>
 <section class="calculator-preparation-workspace card" ${calc.panel!=='preparation'?'hidden':''}>${calculatorPreparationPanel()}</section>
 <aside class="calculator-player card calc-adviser-sidebar"><div class="segments calc-panel-tabs">${[['recommendations','Advice'],['draw','Forecast'],['player','Player'],['preparation','Setup']].map(([k,v])=>`<button data-calc-panel="${k}" class="${(calc.panel||'recommendations')===k?'active':''}">${v}</button>`).join('')}</div>
 <div ${calc.panel==='draw'||calc.panel==='player'||calc.panel==='preparation'?'hidden':''}>${calculatorRecommendationsPanel()}</div>
 <div class="calc-preparation-help" ${calc.panel!=='preparation'?'hidden':''}><h3>Match preparation</h3><p>Compare the starting XI, formation and match plan with the current setup against the native opponent.</p><p class="muted">Make the recommended changes in pre-match setup, then refresh live advice.</p>${calculatorPreparationPriorityControl()}</div>
 <div class="calc-draw-container" ${calc.panel!=='draw'?'hidden':''}>${calculatorRecommendedReplyPanel()}<details class="calc-play-inspector"><summary>Inspect an individual play</summary>${calculatorDrawPanel()}</details></div>
 <div ${calc.panel!=='player'?'hidden':''}><h3>${esc(p.name)} <small>${esc(p.class)}</small></h3><div id="calc-effective" class="calc-effective">${calculatorEffective()}</div><p>Energy ${Number(p.energy.toFixed(1))} / ${p.max_energy} · Giftedness ${p.giftedness}★</p><div class="calc-readonly-abilities">${Object.entries(p.abilities||{}).filter(([,v])=>v>0).map(([k,v])=>`<span>${esc(calculatorAbilities[k]?.name||k)} · ${v}</span>`).join('')}</div></div>
 <details class="calc-selected-outcomes" ${calc.panel==='preparation'?'hidden':''}><summary>Inspect selected play</summary><div id="calc-results">${calculatorResults()}</div></details><details class="calc-search-coverage"><summary>Match context</summary><div id="calc-notes">${calculatorNotes()}</div></details></aside></div>`;
}
function calculatorAmFeintPath(){const s=calc.scene;if(s.action!=='am_feint')return null;const a=s.players.find(p=>p.id===s.actor),d=s.players.find(p=>p.x===s.target[0]&&p.y===s.target[1]);if(!a||!d)return null;const to=calculatorMovementTrace([d.x,d.y],[a.x,a.y])[0];return to?[[d.x,d.y],to]:null;}
function calculatorPitch(){const s=calc.scene,a=s.players.find(p=>p.id===s.actor),goal=[a?.team===0?11:0,3],target=calculatorRestartPhase()?(calculatorRestartTakerStep(calculatorRestartPhase())?calculatorRestartPhase().ball:calc.restartTarget||[null,null]):s.target;const dest=Array.isArray(target)?target:[target?.x,target?.y];const feintPath=calculatorAmFeintPath(),path=feintPath||calc.analysis?.route||[];const xy=(x,y)=>[42+x*60,32+y*40];return `<svg id="calculator-svg" viewBox="${(s.players.some(p=>p.y<0||p.y>6)||calculatorRestartPhase()?.kind==='throw_in')?'-18 -52 780 408':'-18 -18 780 344'}" role="group" aria-label="Twelve by seven tile match pitch"><defs><pattern id="calc-grass" width="120" height="280" patternUnits="userSpaceOnUse"><rect width="60" height="280" fill="#244c48"/><rect x="60" width="60" height="280" fill="#294f48"/></pattern><marker id="calc-arrow" markerWidth="8" markerHeight="8" refX="5" refY="3" orient="auto"><path d="M0 0 6 3 0 6" fill="none" stroke="#f5d49f"/></marker></defs><rect x="12" y="12" width="720" height="280" rx="5" fill="url(#calc-grass)"/>${calculatorPitchCoordinates()}${Array.from({length:84},(_,i)=>{const x=i%12,y=Math.floor(i/12),valid=calculatorRestartPhase()?calculatorRestartTileValid(x,y):calc.mode==='arrange'||calculatorAvailablePlays([x,y]).length>0,active=path.some(p=>p[0]===x&&p[1]===y),destin=dest[0]===x&&dest[1]===y;return `<rect data-calc-tile="${x},${y}" x="${12+x*60}" y="${12+y*40}" width="60" height="40" class="calc-tile ${valid?'valid-target':'invalid-target'} ${active?'route':''} ${destin?'target':''}" tabindex="0" role="button" aria-label="Tile ${String.fromCharCode(65+x)}${y+1}"/>`;}).join('')}<g class="calc-field-lines" pointer-events="none"><path d="M12 12H732V292H12ZM372 12V292"/><rect class="calc-penalty-area" data-penalty-area="home" x="12" y="92" width="120" height="120"/><rect class="calc-penalty-area" data-penalty-area="away" x="612" y="92" width="120" height="120"/><rect class="calc-goal-area" x="12" y="132" width="60" height="40"/><rect class="calc-goal-area" x="672" y="132" width="60" height="40"/><ellipse cx="372" cy="152" rx="61" ry="41"/><circle cx="372" cy="152" r="3"/><path d="M4 133h8v38H4m728-38h8v38h-8"/></g>${calculatorRestartPhase()?calculatorRestartFieldEffects():calculatorFieldEffects()}${!calculatorRestartPhase()&&a&&dest[0]!=null&&s.action!=='lofted'&&!calc.skillPreview?`<path pointer-events="none" d="M${xy(...(feintPath?.[0]||[a.x,a.y])).join(' ')} L${xy(...(feintPath?.[1]||dest)).join(' ')}" class="calc-play-arrow" marker-end="url(#calc-arrow)"/>`:''}${s.players.filter((p,i,all)=>!p.wall||!all.slice(0,i).some(q=>q.wall&&q.team===p.team&&q.x===p.x&&q.y===p.y)).map(p=>{const [x,y]=xy(p.x,p.y),actor=p.id===s.actor&&!calculatorRestartPhase(),selected=p.id===calc.selected;return `<g class="calc-footballer team-${p.team} ${actor?'actor':''} ${p.id===(calculatorRestartPhase()?calculatorRestartBallOwner():calculatorBallPlayer()?.id)?'ball-owner':''} ${p.x===dest[0]&&p.y===dest[1]?'target-player':''} ${selected?'selected':''}" data-calc-player="${p.id}" transform="translate(${x} ${y})" role="button" tabindex="0" aria-label="${esc(p.name)}, ${esc(p.class)}, ${String.fromCharCode(65+p.x)}${p.y+1}${p.id===(calculatorRestartPhase()?calculatorRestartBallOwner():calculatorBallPlayer()?.id)?', has ball':''}"><circle r="16"/><circle class="calc-energy-ring" r="18" pathLength="100" style="--energy:${Math.max(0,Math.min(100,p.energy/p.max_energy*100))};--energy-color:${p.energy<50?'#eaa981':'#9dcec1'}"/><rect class="calc-player-hit" x="-24" y="-19" width="48" height="39"/><text class="calc-class" y="4">${p.wall?'W'+s.players.filter(q=>q.wall&&q.team===p.team&&q.x===p.x&&q.y===p.y).length:esc(p.class)}</text><text class="calc-player-name" y="24">${p.wall?'Defensive wall':esc(p.name.length>15?p.name.slice(0,14)+'…':p.name)}</text><title>${esc(p.wall?s.players.filter(q=>q.wall&&q.team===p.team&&q.x===p.x&&q.y===p.y).map(q=>q.name).join(', '):p.name)}</title>${p.id===(calculatorRestartPhase()?calculatorRestartBallOwner():calculatorBallPlayer()?.id)?'<circle class="calc-ball" cx="14" cy="12" r="6"/><path class="calc-ball-mark" d="m14 8 3 2-1 4h-4l-1-4Z"/>':''}${actor?'<path class="calc-actor-marker" d="M-4-22 0-18 4-22Z"/>':''}</g>`;}).join('')}${calculatorRestartPhase()?'':calculatorLooseBall()}${calculatorRecommendationOverlay()}</svg>`;}
function calculatorShowingAdvice(){return !!calc.recommendations&&!calc.menu&&!calc.skillPreview;}
function calculatorSummary(){if(calculatorRestartPhase())return calculatorRestartInstructions();if(calculatorShowingAdvice()){const line=calc.recommendations.result.lines[calc.recommendationIndex||0],step=calc.planSide==='reply'?line?.opponent_reply?.example?.[0]:line?.steps[calc.recommendationStep??0];return step?`<div class="calc-seeded-summary"><strong>${calc.planSide==='reply'?'Expected AI action':'Recommended move'} · ${calculatorSearchStepLabel(step,calc.recommendations.captured)}</strong><span>${esc(calculatorStepOutcome(step,calc.recommendations.result.human_team))}</span></div>`:'<p class="muted">No AI actions are required before the forecast ends.</p>';}if(calc.skillPreview){const msg=calculatorPreviewMessage();if(msg)return msg;}const r=calc.analysis;if(!r||r.error||!r.legal)return calculatorResults();if(['kickaway','header_clearance','clearance','precision','power','pass','lofted','move','dribble','flankrun','breakin','olympic','throwin','rollup','feint','nutmeg','cannon','longpass','layoff'].includes(calc.scene.action))return calculatorMovementSummary();return `<div class="calc-summary-top"><strong>${(r.success*100).toFixed(1)}% <small>${esc(r.outcomes[0].label)}</small></strong><span>${calc.scene.action==='lofted'?'Landing odds only · aerial contests excluded':calc.notices?.some(n=>n.includes('balanced RNG'))?'Balanced RNG match · independent-roll estimate':'Independent-roll model'}</span></div><div class="calc-stacked-bar" aria-label="Outcome probabilities">${r.outcomes.map((o,i)=>`<i style="width:${o.probability*100}%;background:${['#9dcec1','#d4aa8b','#b4a0c8','#8cacc9'][i%4]}" title="${esc(o.label)}: ${(o.probability*100).toFixed(2)}%"></i>`).join('')}</div>`;}
function calculatorResults(){if(calculatorRestartPhase())return '<div class="calc-empty-result">Restart setup is active. Inspect the recommended setup and make the placements in the game.</div>';if(calc.skillPreview){const msg=calculatorPreviewMessage();if(msg)return msg;}const r=calc.analysis;if(!r)return '<div class="calc-empty-result">Calculating this position…</div>';if(r.error)return `<div class="calc-invalid">${esc(r.error)}</div>`;if(!r.legal)return `<div class="calc-invalid"><strong>Play unavailable</strong><span>${esc(r.reason)}</span></div>`;if(['kickaway','precision','power','pass','lofted','move','dribble','flankrun','breakin','olympic','throwin','rollup','feint','nutmeg','cannon','longpass','layoff'].includes(calc.scene.action))return calculatorMovementSummary();if(calc.scene.action==='cross')return calculatorCrossResults(r);return `<div class="calc-outcome-head"><span>OUTCOME PROBABILITIES</span><strong>${(r.success*100).toFixed(1)}% <small>${esc(r.outcomes[0].label)}</small></strong></div><div class="calc-outcome-bars">${r.outcomes.map((o,i)=>`<div class="calc-outcome-row" ${i>0&&r.contests[i-1]?.players.length?`data-calc-contest="${i-1}" tabindex="0"`:''}><span>${esc(o.label)}</span><div class="calc-prob-track"><i style="width:${o.probability*100}%;--outcome-color:${i===0?'#9dcec1':'#d4aa8b'}"></i></div><strong>${(o.probability*100).toFixed(2)}%</strong></div>`).join('')}</div><div class="calc-roll-summary">${r.contests.map((c,i)=>`<span data-calc-contest="${i}" tabindex="0">${esc(c.label)} <b>${c.attack_min}–${c.attack}</b> vs <b>${c.defence_min}–${c.defence}</b></span>`).join('')||'<span>Uncontested route</span>'}</div>`;}
function calculatorNotes(){return [...(calc.notices||[]),...(calc.analysis?.notes||['This workspace changes only the scenario. Saved players and the running game are not modified.'])].map(n=>`<p>${esc(n)}</p>`).join('');}
function persistCalculator(){try{localStorage.setItem('touchline.play-lab.v2',JSON.stringify(calc.scene));}catch{}}
function calculateScene(){if(penaltyWorkspaceActive()){clearTimeout(calc.timer);calc.seq++;return;}if(calculatorRestartPhase()){clearTimeout(calc.timer);calc.seq++;calc.analysis=null;calc.drawResult='';calc.drawSeq=(calc.drawSeq||0)+1;$('#calc-results').innerHTML=calculatorResults();$('#calc-summary').innerHTML=calculatorRestartInstructions();$('#calc-effective').innerHTML=calculatorEffective();$('.calculator-field').classList.remove('pending');$('.calculator-field').setAttribute('aria-busy','false');$('#calc-field-status').textContent=calculatorRestartPhase().kind==='penalty'?'Penalty selection: choose a target in the goal below.':'Setup preview · choose a recommended step on the right, then make the placement in the game.';bindCalculatorRestart();updateCalculatorDraws();return;}clearTimeout(calc.timer);const seq=++calc.seq;calc.analysis=null;calc.drawResult='';calc.drawSeq=(calc.drawSeq||0)+1;if($('#calc-draw-result'))$('#calc-draw-result').textContent='Calculating duel…';$('#calc-results').innerHTML=calculatorResults();$('#calc-summary').innerHTML=calculatorSummary();$('#calc-effective').innerHTML=calculatorEffective();$('.calculator-field').classList.add('pending');$('.calculator-field').setAttribute('aria-busy','true');persistCalculator();calc.timer=setTimeout(async()=>{try{const r=await invoke('calculate_play',{scene:clone(calc.scene)});if(seq!==calc.seq||state.page!=='calculator'||penaltyWorkspaceActive())return;const passRestriction=calculatorPassRestriction()||calculatorShotRestriction()||calculatorLayoffRestriction()||calculatorKickAwayRestriction()||calculatorSlideTackleRestriction()||calculatorSpecialContextRestriction()||(calc.scene.action==='lofted'?calculatorLoftedRestriction():'');if(passRestriction){r.legal=false;r.reason=passRestriction;}calc.analysis=r;updateCalculatorDraws();$('.calculator-field').classList.remove('pending');$('.calculator-field').setAttribute('aria-busy','false');$('#calc-field-status').innerHTML=calculatorEffectsStatus();$('#calc-results').innerHTML=calculatorResults();$('#calc-summary').innerHTML=calculatorSummary();$('#calc-notes').innerHTML=calculatorNotes();$('#calc-effective').innerHTML=calculatorEffective();const focused=document.activeElement?.closest('[data-calc-player]')?.dataset.calcPlayer;if(!calc.dragging&&!calc.pointerActive){$('#calc-pitch').innerHTML=calculatorPitchContents();bindCalculatorPitch();}if(focused)$(`[data-calc-player="${focused}"]`)?.focus({preventScroll:true});}catch(e){if(seq!==calc.seq||state.page!=='calculator'||penaltyWorkspaceActive())return;calc.analysis={error:e.message||String(e)};$('.calculator-field').classList.remove('pending');$('.calculator-field').setAttribute('aria-busy','false');$('#calc-results').innerHTML=calculatorResults();$('#calc-summary').innerHTML=calculatorSummary();}},120);}
function moveCalculatorPlayer(x,y){const p=calc.scene.players.find(p=>p.id===calc.selected);if(x<0||x>11||y<0||y>6)return;if(calc.scene.players.some(q=>q.id!==p.id&&q.x===x&&q.y===y)){toast('That tile is occupied.',true);return;}const held=calculatorBallPlayer()?.id===p.id;p.x=x;p.y=y;if(held&&calc.contactContext)calc.contactContext.ball_position=[x,y];calc.source='Edited scenario';render();$(`[data-calc-player="${p.id}"]`)?.focus({preventScroll:true});}
function calculatorEffective(){
 const p=calc.scene.players.find(q=>q.id===calc.selected)||calc.scene.players[0];
 const values=calc.analysis?.effective_attributes?.[p.id]||p.attributes.map((v,i)=>v*Math.min(1,p.energy/50)*(calc.scene.weather==='rain'&&i===1?.6:1)+(p.post_condition_attributes?.[i]||0));
 return `<span title="Input attributes include other match bonuses, before energy and weather penalties">Effective attributes · ${esc({normal:'Normal',rain:'Rain · Pas −40%',snow:'Snow · skill actions affected',hot:'Heat · +3 energy/action'}[calc.scene.weather])}</span><strong>${['Acc','Pas','Def','Ctr'].map((n,i)=>`${n} ${Number(values[i].toFixed(2))}`).join(' · ')}</strong>`;
}
function setCalculatorActor(id){
 const s=calc.scene;s.actor=id;calc.selected=id;calc.menu=false;calc.skillPreview=null;
 const a=s.players.find(q=>q.id===id),o=calculatorBallPlayer();
 if(o&&a.team!==o.team){s.action='tackle';s.target=[o.x,o.y];}
 else if(!o||a.id!==o.id){s.action='move';const targets=[[a.x+1,a.y],[a.x-1,a.y],[a.x,a.y+1],[a.x,a.y-1]];s.target=targets.find(t=>t[0]>=1&&t[0]<=10&&t[1]>=0&&t[1]<=6&&calculatorRunAllowed(a,t,false))||[a.x,a.y];}
 else if(['precision','power'].includes(s.action))s.target=[a.team===0?11:0,3];
 render();
}
function calculatorTackleAllowed(a,owner){const c=calc.contactContext,r=c?.restarts?.[a.team];if(c&&(c.ball_hand||r?.free_kick||r?.corner))return false;const keeper=a.goalkeeper??['G','GK'].includes(a.class),free=keeper&&owner.x===(a.team===0?1:10)&&owner.y>=2&&owner.y<=4;return !(c&&free&&r?.capture_gk_used!==false);}
function calculatorAmFeintAllowed(a,p){const c=calc.contactContext,r=c?.restarts?.[a.team];if(a.class!=='AM'||calculatorBallPlayer()?.id!==a.id||!calculatorMovementZone(a)||r?.trick_used!==0||r.free_kick||r.corner||!p||p.team===a.team||(p.goalkeeper??['G','GK'].includes(p.class))||c.walls?.[1-a.team]?.length||c.wall_members?.[1-a.team]?.length||calc.scene.players.some(q=>q.team!==a.team&&q.wall))return false;const d=Math.max(Math.abs(a.x-p.x),Math.abs(a.y-p.y));if(d<2||d>3)return false;const to=calculatorMovementTrace([p.x,p.y],[a.x,a.y])[0];return to&&!calc.scene.players.some(q=>q.x===to[0]&&q.y===to[1]);}
function calculatorAggressiveTackleAllowed(a){const c=calc.contactContext,r=c?.restarts?.[a.team],n=c?.players?.[a.id],own=a.team===0?0:11,gk=a.goalkeeper??['G','GK'].includes(a.class),protectedKeeper=gk&&((a.x===own&&a.y===3)||(a.x===(a.team===0?1:10)&&a.y>=2&&a.y<=4));return !!n?.luck_bonus&&!protectedKeeper&&!(c?.ball_hand||r?.free_kick||r?.corner)&&!c?.restarts?.[1-a.team]?.support?.help;}
function calculatorSwapAllowed(a,b){const c=calc.contactContext,r=c?.restarts?.[a.team],owner=calculatorBallPlayer();return b&&b.id!==a.id&&b.team===a.team&&Math.max(Math.abs(a.x-b.x),Math.abs(a.y-b.y))===1&&!(a.goalkeeper??['G','GK'].includes(a.class))&&!(b.goalkeeper??['G','GK'].includes(b.class))&&!(r?.free_kick||r?.corner)&&![a,b].some(p=>c?.players?.[p.id]?.unavailable||p.id===owner?.id&&c?.players?.[p.id]?.movement_blocked);}
function calculatorGroundClearanceAllowed(a,target){
 const c=calc.contactContext,r=c?.restarts?.[a.team],s=calc.scene,[x,y]=target;
 if(!c||c.ball_head||r?.first_move||s.ball!==a.id||y<0||y>6||!(x>=1&&x<=10||[0,11].includes(x)&&y===3)||s.players.some(p=>p.team===a.team&&p.x===x&&p.y===y))return false;
 const distance=p=>Math.max(Math.abs(a.x-p.x),Math.abs(a.y-p.y)),d=Math.max(Math.abs(a.x-x),Math.abs(a.y-y));
 const keeper=p=>p.goalkeeper??['G','GK'].includes(p.class),protectedKeeper=p=>keeper(p)&&((p.x===(p.team===0?0:11)&&p.y===3)||(p.x===(p.team===0?1:10)&&p.y>=2&&p.y<=4));
 if(r?.throw_in){const range=1+(a.abilities?.skill_throw_in||0);return d===range&&!s.players.some(p=>p.team===a.team&&p.id!==a.id&&!protectedKeeper(p)&&distance(p)<=range);}
 if(d!==(r?.corner?4:3)||!r?.corner&&Math.abs(a.x-(a.team===0?0:11))>=6)return false;
 return !s.players.some(p=>{if(p.team!==a.team||p.id===a.id||keeper(p))return false;const d=distance(p),q=c.ball_reflect,reflected=q&&(a.x-q[0])*(p.x-a.x)+(a.y-q[1])*(p.y-a.y)>0;return d<=3&&!reflected||d>=2&&d<=5;});
}
function calculatorAvailablePlays(target=calc.scene.target){
 const s=calc.scene,a=s.players.find(p=>p.id===s.actor),o=calculatorBallPlayer()||{id:null,team:-1,x:-99,y:-99},[x,y]=target;
 const status=calc.contactContext?.players?.[a.id];if(status?.unavailable||status?.card===2)return [];
 const at=s.players.find(p=>!p.wall&&p.x===x&&p.y===y),d=Math.max(Math.abs(a.x-x),Math.abs(a.y-y));
 if(a.id!==o.id){
  const c=calc.contactContext,r=c?.restarts?.[a.team],n=c?.players?.[a.id],ownBall=r?.ball_slot>=0;
  const moves=!at&&!(r?.free_kick||r?.corner||(c?.ball_hand&&ownBall))&&!(n?.reject_ball&&c?.ball_position?.[0]===x&&c?.ball_position?.[1]===y)&&calculatorRunAllowed(a,target,false)?['move']:[];
  if(calculatorSwapAllowed(a,at))moves.push('swap');
  if(a.team===o.team||Math.max(Math.abs(a.x-o.x),Math.abs(a.y-o.y))!==1)return moves;
  const choices=at?.id===o.id?[...(calculatorTackleAllowed(a,o)?['tackle']:[]),...(!(r?.free_kick||r?.corner)?['pressing']:[])]:[...moves];
  if(at?.id===o.id&&calculatorAggressiveTackleAllowed(a))choices.push('hard_tackle');
  if(calculatorSlideTackleAllowed(a,o,target))choices.push('rollup');return choices;
 }

 const choices=[];if(calculatorBallPlayer()?.id===a.id&&!calculatorKickAwayReason(a,target))choices.push('kickaway');if(calculatorGroundClearanceAllowed(a,target))choices.push('clearance');if(calc.contactContext?.ball_head&&!at&&x>=1&&x<=10&&d>=1&&d<=2){const reflect=calc.contactContext.ball_reflect;if(!reflect||(a.x-reflect[0])*(x-a.x)+(a.y-reflect[1])*(y-a.y)<=0)choices.push('header_clearance');}if(calculatorSwapAllowed(a,at))choices.push('swap');if(calculatorAmFeintAllowed(a,at))choices.push('am_feint');
 if([-1,7].includes(a.y)||s.action==='throwin'&&calc.contactContext?.restarts[a.team]?.throw_in){return [...(at&&at.team===a.team&&at.id!==a.id&&!calculatorKeeperProtected(at)&&(!calc.contactContext||calc.contactContext.restarts?.[a.team]?.throw_in)&&d>=1&&d<=1+(a.abilities?.skill_throw_in||0)?['throwin']:[]),...choices.filter(k=>k==='clearance')];}
 if(x===(a.team===0?11:0)&&y===3&&d>=1&&d<=4)for(const action of ['precision','power'])if(!calculatorShotRestriction(action,a,target))choices.push(action);
 if(at&&at.team===a.team&&at.id!==a.id&&d>=1&&d<=3&&calculatorPassTargetAllowed(a,target))choices.push('pass');
 const context=calc.contactContext,restart=context?.restarts?.[a.team],native=context?.players?.[a.id],ownGoal=a.team===0?0:11,gk=a.goalkeeper??['G','GK'].includes(a.class),protectedKeeper=gk&&((a.x===ownGoal&&a.y===3)||(a.x===(a.team===0?1:10)&&a.y>=2&&a.y<=4));
 if(at?.id===a.id&&!protectedKeeper&&!(context?.ball_head||restart?.first_move||restart?.free_kick||restart?.corner)&&!native?.native_patches?.some(p=>p.id==='pressing_target'))choices.push('hold');
 const runningAllowed=!(context?.ball_head||restart?.first_move||restart?.corner||restart?.free_kick||native?.movement_blocked);
 if(runningAllowed&&((!at&&calculatorRunAllowed(a,target))||(at&&at.team!==a.team&&d===1&&(x-a.x)*(a.team===0?1:-1)>=0&&!protectedKeeper)))choices.push('dribble');
 choices.push(...calculatorBallSkills(target),...calculatorPassingSkills(target));
 if(runningAllowed&&!at&&a.y===y&&[0,1,5,6].includes(y)&&d>=3&&d<=4&&calculatorRunAllowed(a,target))choices.push('flankrun');
 if((!context||restart?.corner)&&a.abilities?.skill_corner_maple>0&&a.x===(a.team===0?11:0)&&[0,6].includes(a.y)&&x===a.x&&y===3)choices.push('olympic');
 const wing=calculatorWingerTarget(a);if(!native?.movement_blocked&&!context?.ball_head&&!context?.ball_hand&&!restart?.corner&&!restart?.free_kick&&wing&&x===wing[0]&&y===wing[1]&&at?.team!==a.team)choices.push('breakin');
 const cross=calculatorCrossPlan();if(cross&&x===cross.target[0]&&y===cross.target[1])choices.push('cross');
 if(at&&at.team===a.team&&at.id!==a.id&&d>=2&&d<=5&&!calculatorLoftedRestriction(a,target))choices.push('lofted');
 return choices;
}
function calculatorTargetMenu(){
 if(calculatorRestartPhase()||!calc.menu||calc.mode!=='play')return '';
 const choices=calculatorAvailablePlays(),previews=calculatorPreviewSkills(),[x,y]=calc.scene.target;
 return `<div class="calc-target-menu" role="group" aria-label="Plays for selected target"><div><strong>${String.fromCharCode(65+x)}${y+1} · Available plays</strong><button id="calc-close-target" aria-label="Close target menu">×</button></div>${choices.length?choices.map(k=>`<button data-calc-play="${k}" class="${calc.scene.action===k?'active':''}">${esc(calculatorActions[k])}</button>`).join(''):'<p>No supported play from the acting player to this target. Choose another tile or acting player.</p>'}${previews.length?`<small class="calc-skill-menu-title">Learned skills · range previews</small>${previews.map(([id,v])=>`<button data-preview-skill="${id}">✦ ${esc(v.name)}</button>`).join('')}`:''}</div>`;
}
function targetCalculatorTile(x,y){if(calculatorRestartPhase()){calculatorRestartClick(x,y);return;}
 calc.skillPreview=null;const s=calc.scene,p=s.players.find(q=>!q.wall&&q.x===x&&q.y===y);
 if(s.action==='layoff'&&p&&p.team===s.players.find(q=>q.id===s.actor)?.team&&p.id!==s.actor){s.receiver=p.id;calc.selected=p.id;calc.menu=false;render();return;}
 if(p)calc.selected=p.id;
 s.target=[x,y];calc.menu=true;
 const choices=calculatorAvailablePlays();
 if(!choices.includes(s.action)&&choices.length)s.action=choices[0];
 calc.panel='draw';
 render();
}
function bindCalculatorPitch(){
 const svg=$('#calculator-svg');if(!svg)return;
 svg.onclick=e=>{
  if(performance.now()<calc.ignoreClicksUntil)return;
  const player=e.target.closest('[data-calc-player]'),tile=e.target.closest('[data-calc-tile]');
  if(!player&&!tile)return;
  const p=player?calc.scene.players.find(q=>q.id===Number(player.dataset.calcPlayer)):null;
  const[x,y]=p?[p.x,p.y]:tile.dataset.calcTile.split(',').map(Number);
  if(calculatorRestartPhase()){calculatorRestartClick(x,y);return;}targetCalculatorTile(x,y);
 };
 svg.oncontextmenu=e=>{const p=e.target.closest('[data-calc-player]');if(p){e.preventDefault();calc.selected=Number(p.dataset.calcPlayer);calc.panel='player';calc.menu=false;render();}};
 svg.onkeydown=e=>{if(calculatorRestartPhase()&&['ArrowLeft','ArrowRight','ArrowUp','ArrowDown'].includes(e.key)){e.preventDefault();return;}
  const p=e.target.closest('[data-calc-player]'),tile=e.target.closest('[data-calc-tile]');
  if(p&&['ArrowLeft','ArrowRight','ArrowUp','ArrowDown'].includes(e.key)){e.preventDefault();return;}
  else if((p||tile)&&['Enter',' '].includes(e.key)){e.preventDefault();e.target.dispatchEvent(new MouseEvent('click',{bubbles:true}));}
  else if(e.key==='Escape'){calc.menu=false;render();}
 };
 $$('[data-calc-play]').forEach(b=>b.onclick=()=>{calc.scene.action=b.dataset.calcPlay;calc.menu=false;calc.skillPreview=null;render();});
 $('#calc-close-target')?.addEventListener('click',()=>{calc.menu=false;render();});
 const menu=$('.calc-target-menu');
 if(menu){const pt=svg.createSVGPoint();pt.x=42+calc.scene.target[0]*60;pt.y=32+calc.scene.target[1]*40;const q=pt.matrixTransform(svg.getScreenCTM()),box=$('#calc-pitch').getBoundingClientRect();menu.style.left=Math.max(6,Math.min(q.x-box.x+20,box.width-menu.offsetWidth-6))+'px';menu.style.top=Math.max(6,Math.min(q.y-box.y+15,box.height-menu.offsetHeight-6))+'px';}
 bindCalculatorEffects();
}
function bindCalculator(){
 if(state.page!=='calculator')return;
 bindCalculatorSavedPreparation();
 bindCalculatorCampaignPreparation();
 if(['save','campaign'].includes(calc.preparationMode))return;
 $('#calc-evaluate')?.addEventListener('click',()=>evaluateCalculatorTurn());
 bindCalculatorPreparation();
 if(!calc.contactContext)return;
 if(penaltyWorkspaceActive()){bindPenaltyWorkspace();return;}
 $('#penalty-open')?.addEventListener('click',()=>{calc.penaltyView=true;render();});
 $('#calc-live')?.addEventListener('click',()=>{calc.recommendations=null;readCalculatorLive();});
 $('#calc-halftime-priority')?.addEventListener('change',e=>{calc.searchPriority=e.target.value;calc.matchPlan=null;try{localStorage.setItem('touchline.search-priority.v1',calc.searchPriority);}catch{}readCalculatorLive();});
 if(calc.halftimeAdvice){clearTimeout(calc.timer);calc.seq++;return;}
 $('#calc-search-priority')?.addEventListener('change',e=>{calc.searchPriority=e.target.value;calc.matchPlan=null;calc.recommendations=null;calc.preparation=null;try{localStorage.setItem('touchline.search-priority.v1',calc.searchPriority);}catch{}render();});
 $$('[data-calc-panel]').forEach(b=>b.onclick=()=>{calc.panel=b.dataset.calcPanel;render();});
 if(calc.panel==='preparation'){clearTimeout(calc.timer);calc.seq++;return;}
 bindCalculatorRestart();bindCalculatorPitch();bindCalculatorDraws();bindCalculatorRecommendations();calculateScene();
}
function calculatorWingerTarget(a){
 if(!['LF','RF'].includes(a.class))return null;
 let start=a.class==='RF'?[10,6]:[10,0],end=a.class==='RF'?[10,4]:[10,2];
 if(a.team===1){start=[11-start[0],6-start[1]];end=[11-end[0],6-end[1]];}
 return a.x===start[0]&&a.y===start[1]?end:null;
}
function calculatorMovementSummary(){return `<div class="calc-seeded-summary"><strong>${esc(calculatorActions[calc.scene.action])}</strong><span>Select Prediction on the right for the seeded sequence and contact outcomes.</span></div>`;}

function calculatorBallSkills(target){
 const s=calc.scene,a=s.players.find(p=>p.id===s.actor),[x,y]=target,dx=x-a.x,dy=y-a.y,d=Math.max(Math.abs(dx),Math.abs(dy)),dir=a.team===0?1:-1;
 const at=s.players.find(p=>p.x===x&&p.y===y),context=calc.contactContext,restart=context?.restarts[a.team],plays=[];
 const allowed=!(context?.ball_hand||context?.ball_head||restart?.first_move||restart?.corner||restart?.free_kick);
 if(allowed&&a.abilities?.skill_avoid_trick>0&&at?.team===1-a.team&&d===1&&dx*dir>=0)plays.push('feint');
 if(allowed&&a.abilities?.skill_kick_forward>0&&!at&&dy===0&&[2,3].includes(dx*dir)&&s.players.some(p=>p.x===a.x+dir&&p.y===a.y&&p.team!==a.team)&&!s.players.some(p=>p.x===a.x+2*dir&&p.y===a.y)&&(x>0&&x<11||x===(a.team===0?11:0)&&y===3))plays.push('nutmeg');
 if(a.abilities?.skill_cannon_kick>0&&!restart?.corner&&x===(a.team===0?11:0)&&y===3&&d>=1&&d<=4&&(dy===0||Math.abs(dx)===Math.abs(dy))){
  const path=Array.from({length:d-1},(_,i)=>[a.x+(i+1)*Math.sign(dx),a.y+(i+1)*Math.sign(dy)]);
  if(!path.some(t=>s.players.some(p=>p.x===t[0]&&p.y===t[1]&&p.team!==a.team&&!(p.goalkeeper??['G','GK'].includes(p.class)))||context?.walls?.[1-a.team]?.some(w=>w[0]===t[0]&&w[1]===t[1])))plays.push('cannon');
 }
 return plays;
}

function calculatorReceiverControl(){
 const s=calc.scene,a=s.players.find(p=>p.id===s.actor);if(s.action!=='layoff')return '';
 const receivers=s.players.filter(p=>p.team===a.team&&p.id!==a.id&&!p.wall&&Math.max(Math.abs(p.x-a.x),Math.abs(p.y-a.y))<=3);
 return `<label class="calc-actor-field">Layoff receiver<select id="calc-receiver" aria-label="Layoff receiver"><option value="">Choose teammate…</option>${receivers.map(p=>`<option value="${p.id}" ${s.receiver===p.id?'selected':''}>${esc(p.name)}</option>`).join('')}</select></label>`;
}
function calculatorPassingSkills([x,y]){
 const s=calc.scene,a=s.players.find(p=>p.id===s.actor),at=s.players.find(p=>!p.wall&&p.x===x&&p.y===y),d=Math.max(Math.abs(a.x-x),Math.abs(a.y-y)),plays=[];
 const keeperZone=p=>(p.goalkeeper??['G','GK'].includes(p.class))&&((p.x===(p.team===0?0:11)&&p.y===3)||(p.x===(p.team===0?1:10)&&p.y>=2&&p.y<=4));
 if(a.abilities?.skill_far_pass>0&&at&&at.team===a.team&&at.id!==a.id&&d>=4&&d<=5&&!keeperZone(at))plays.push('longpass');
 const receiver=s.players.find(p=>p.id===s.receiver&&p.team===a.team&&p.id!==a.id&&!p.wall),context=calc.contactContext;
 if(!calculatorLayoffRestriction([x,y])&&a.abilities?.skill_pass_forward>0&&receiver&&!context?.ball_head&&!context?.restarts?.[a.team]?.corner&&!at&&Math.max(Math.abs(receiver.x-a.x),Math.abs(receiver.y-a.y))<=3&&Math.max(Math.abs(receiver.x-x),Math.abs(receiver.y-y))===1&&(!(x===0||x===11)||(x===(a.team===0?11:0)&&y===3)))plays.push('layoff');
 return plays;
}

function calculatorLoftedRestriction(a=calc.scene.players.find(p=>p.id===calc.scene.actor),to=calc.scene.target){
 if(calc.contactContext?.ball_head)return 'A lofted pass is unavailable during aerial possession';
 const p=calc.scene.players.find(p=>!p.wall&&p.x===to[0]&&p.y===to[1]);if(!p)return '';
 const gk=p.goalkeeper??['G','GK'].includes(p.class),own=p.team===0?0:11,inner=p.team===0?1:10;
 if(gk&&((p.x===own&&p.y===3)||(p.x===inner&&p.y>=2&&p.y<=4)))return "Choose a teammate outside the goalkeeper's protected area";
 return '';
}

function calculatorLayoffRestriction(to=calc.scene.target){const s=calc.scene;if(s.action!=='layoff'&&arguments.length===0)return '';const a=s.players.find(p=>p.id===s.actor),wall=calc.contactContext?.walls?.[1-a.team]?.[0];return wall&&wall[0]===to[0]&&wall[1]===to[1]?'Layoff Pass cannot move its receiver onto the defending wall square':'';}

function calculatorKickAwayReason(a,to){
 const c=calc.contactContext;
 if(c?.use_wait!==true)return c?.use_wait===false?'Kick away is disabled in this game mode':'Read the running game to capture the waiting rule';
 if(!(c.turn_state?.ball_age>0))return 'Kick away is unavailable immediately after possession changes';
 const r=c.restarts?.[a.team];if(r?.free_kick||r?.corner||r?.throw_in)return 'Kick away is unavailable during this restart';
 const y=a.y<=2?0:a.y>=4?6:null;
 return y==null||to[1]!==y||Math.abs(to[0]-a.x)>1||to[0]<1||to[0]>10?'Choose a nearby touchline square within two tiles of the ball carrier':'';
}
function calculatorKickAwayRestriction(){return calc.scene.action==='kickaway'?calculatorKickAwayReason(calc.scene.players.find(p=>p.id===calc.scene.actor),calc.scene.target):'';}

function calculatorSlideTackleAllowed(a,o,to){
 const r=calc.contactContext?.restarts?.[a.team],gk=a.goalkeeper??['G','GK'].includes(a.class),gx=a.team===0?0:11;
 if(!(a.abilities?.skill_roll_up>0)||a.team===o.team||Math.max(Math.abs(a.x-o.x),Math.abs(a.y-o.y))!==1||calc.contactContext?.ball_hand||r?.corner||r?.free_kick)return false;
 if(gk&&((a.x===gx&&a.y===3)||(a.x===(a.team===0?1:10)&&a.y>=2&&a.y<=4)))return false;
 if(to[0]===o.x&&to[1]===o.y)return true;
 const beyond=[o.x+Math.sign(o.x-a.x),o.y+Math.sign(o.y-a.y)];
 return to[0]===beyond[0]&&to[1]===beyond[1]&&to[1]>=0&&to[1]<=6&&((to[0]>=1&&to[0]<=10)||([0,11].includes(to[0])&&to[1]===3))&&!calc.scene.players.some(p=>!p.wall&&p.x===to[0]&&p.y===to[1]);
}
function calculatorSlideTackleRestriction(){const s=calc.scene;if(s.action!=='rollup')return '';const a=s.players.find(p=>p.id===s.actor),c=calc.contactContext,r=c?.restarts?.[a.team];return c?.ball_hand?'Slide Tackle is unavailable while the goalkeeper holds the ball':r?.corner||r?.free_kick?'Slide Tackle is unavailable during a corner or free kick':'';}

function calculatorKeeperProtected(p){const gx=p.team===0?0:11;return (p.goalkeeper??['G','GK'].includes(p.class))&&((p.x===gx&&p.y===3)||(p.x===(p.team===0?1:10)&&p.y>=2&&p.y<=4));}
function calculatorSpecialContextRestriction(){
 const s=calc.scene,c=calc.contactContext;if(!c)return '';const a=s.players.find(p=>p.id===s.actor),n=c.players?.[a.id],r=c.restarts?.[a.team];
 if(s.action!=='end_turn'&&(n?.unavailable||n?.card===2))return 'This player is unavailable for another action this turn';
 if(s.action==='breakin'){
  if(n?.movement_blocked)return 'Aggressive pressing prevents this player from running with the ball';
  if(c.ball_head||c.ball_hand||r?.corner||r?.free_kick)return 'An inside break-in is unavailable during this restart or aerial possession';
 }
 if(s.action==='olympic'&&!r?.corner)return 'An Olympic kick requires an active corner kick';
 if(s.action==='throwin'&&!r?.throw_in)return 'A throw-in requires an active touchline restart';
 return '';
}

async function applyCalculatorLive(live){
 calc.liveStateStale=false;calc.liveStateKey=calculatorLiveKey(live);
 calc.halftimeAdvice=live.halftime_advice||null;
 calculatorCheckMatchPlan(live);
 resetCalculatorRestart();calc.preparation=null;calc.menu=false;calc.skillPreview=null;calc.mode='play';calc.analysis=null;
 calc.scene=live.scene;calc.selected=live.scene.actor;calc.source=live.source;calc.notices=live.notices||[];calc.recommendations=null;calc.panel='recommendations';calc.planSide='human';calc.drawCustom=false;
 calc.drawSnapshot=live.draw_snapshot||null;calc.contactContext=live.contact_context||null;calc.executionSnapshot=live.execution_snapshot||null;calc.fixtureObservation=live.fixture_observation||null;calc.fixtureEpoch=live.fixture_epoch||null;calc.liveReviewCapture=live.live_review_capture||null;calc.nativeAiSnapshot=live.native_ai_snapshot||null;
 calc.penaltyReadout=live.penalty_readout||null;calc.penaltyView=true;calc.penaltySelected=null;
 await readCalculatorPenaltyAdvice();calc.liveReviewKey=calculatorReviewCaptureKey();calc.drawCaptured=new Date().toLocaleTimeString();calc.drawResult='';calc.drawSeq=(calc.drawSeq||0)+1;render();
}
async function readCalculatorLive(){
 if(calc.searchBusy)return;
 const button=$('#calc-live');if(button)button.disabled=true;
 const status=$('#calc-live-status');if(status)status.textContent='Reading live match…';
 try{await applyCalculatorLive(await invoke('read_live_match',{priority:calc.searchPriority}));}
 catch(e){if(status?.isConnected)status.textContent=e.message||String(e);if(button?.isConnected)button.disabled=false;}
}

// Returning from FTG must not leave the previous restart on the action button.
// Read only: do not run a move search or advance the game automatically.
function calculatorLiveStateLost(){
 if(state.page!=='calculator'||calc.preparationMode||!calc.contactContext)return;
 calc.liveStateStale=true;
 const button=$('#calc-evaluate');if(button&&!calc.searchBusy)button.textContent=calculatorRecommendLabel();
}
async function refreshCalculatorLiveState(){
 if(state.page!=='calculator'||calc.preparationMode||!calc.contactContext||calc.searchBusy||calc.liveStateChecking)return;
 const context=calc.contactContext,priority=calc.searchPriority;
 calc.liveStateStale=true;calc.liveStateChecking=true;
 const button=$('#calc-evaluate');if(button)button.textContent=calculatorRecommendLabel();
 try{
  const live=await invoke('read_live_match',{priority});
  if(state.page!=='calculator'||calc.preparationMode||calc.searchBusy||calc.contactContext!==context||calc.searchPriority!==priority)return;
  if(calculatorLiveKey(live)!==calc.liveStateKey)await applyCalculatorLive(live);
  else calc.liveStateStale=false;
 }catch{ /* Keep the neutral read-and-recommend label until a capture succeeds. */ }
 finally{
  calc.liveStateChecking=false;
  const current=$('#calc-evaluate');
  if(current&&!calc.searchBusy)current.textContent=calculatorRecommendLabel();
 }
}
window.addEventListener('blur',calculatorLiveStateLost);
window.addEventListener('focus',refreshCalculatorLiveState);
