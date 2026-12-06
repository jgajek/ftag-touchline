'use strict';
function resetCalculatorSavedPreparation(){calc.savedPreparation=null;calc.campaignPreparation=null;}
function savedPreparationVisibleClubs(model){
 return model.catalog.clubs.filter(c=>!model.draft.country||c.country===model.draft.country);
}
const calculatorSavedCups={prestige:'Prestige cup',national:'National cup',main_cup:'Main continental cup',extra_cup:'Extra continental cup',third_cup:'Third continental cup',world_club:'Club world cup'};
function calculatorSavedCupDefaults(){return {format:'single',round:'final',away_goals:false,prior_home:0,prior_away:0,teams:4,played:5,home_points:0,away_points:0};}
function calculatorSavedCupFields(d){
 if(!calculatorSavedCups[d.competition])return '';
 const c=d.cup||calculatorSavedCupDefaults(),group=c.format==='group',second=c.format==='second',legs=second||c.format==='first';
 const option=(v,label,current)=>`<option value="${esc(v)}" ${v===current?'selected':''}>${esc(label)}</option>`;
 const number=(id,label,value,max)=>`<label>${label}<input id="calc-save-cup-${id}" type="number" min="${id==='teams'?2:0}" max="${max}" step="1" value="${value}" required></label>`;
 const rounds={final:'Final',2:'Semifinal',4:'Quarterfinal',8:'Round of 16',16:'Round of 32',32:'Round of 64',qual:'Qualifier',qual2:'Qualifier 2',qual3:'Qualifier 3',qual_playoff:'Qualifying playoff'};
 return `<div class="calc-save-plan-grid" id="calc-save-cup-fields"><label>Cup format<select id="calc-save-cup-format">${Object.entries({single:'Single knockout match',first:'First leg',second:'Second leg',group:'Group match'}).map(([v,l])=>option(v,l,c.format)).join('')}</select></label>${group?'':`<label>Stage<select id="calc-save-cup-round">${Object.entries(rounds).map(([v,l])=>option(v,l,c.round)).join('')}</select></label>`}${second?number('prior-home','Your club · previous away-leg goals',c.prior_home,1000000)+number('prior-away','Opponent · previous home-leg goals',c.prior_away,1000000):''}${group?number('teams','Teams in group',c.teams,64)+number('played','Group matches already played',c.played,Math.max(0,(c.teams-1)*2))+number('home-points','Your club · group points',c.home_points,1000000)+number('away-points','Opponent · group points',c.away_points,1000000):''}</div>${legs?`<label><input type="checkbox" id="calc-save-cup-away-goals" ${c.away_goals?'checked':''}> Use away goals when aggregate scores are tied</label>`:''}<p class="muted">This is a virtual cup fixture. Its stage and prior results guide the native AI; the campaign does not advance.</p>`;
}
function calculatorSavedCupContext(d){
 const c=d.cup||calculatorSavedCupDefaults(),second=c.format==='second',group=c.format==='group';
 return {round:group?`group${c.played}`:c.round,part:second?1:0,part_count:second||c.format==='first'?2:1,
  away_goals:!group&&(second||c.format==='first')&&c.away_goals,first_leg_score:second?[c.prior_home,c.prior_away]:null,
  group:group?{kind:'matching',teams:c.teams,played:c.played,points:[c.home_points,c.away_points]}:null};
}
async function openCalculatorSavedPreparation(){
 calc.preparationMode='save';sectionTabState['save-planning']='setup';
 if(!state.original){render();return;}
 if(calc.savedPreparation?.catalog){render();return;}
 const model=calc.savedPreparation={loading:true,draft:null,result:null,error:'',revision:0};
 render();
 try{
  const catalog=await invoke('saved_preparation_catalog');
  if(calc.savedPreparation!==model||state.original?.path!==catalog.path)return;
  model.catalog=catalog;
  const home=catalog.clubs.find(c=>c.id===catalog.profile_team)||catalog.clubs[0];
  const away=catalog.clubs.find(c=>c.id!==home?.id&&c.country===home?.country)||catalog.clubs.find(c=>c.id!==home?.id);
  model.draft={home:home?.id,away:away?.id,country:home?.country||'',priority:calc.searchPriority||'balanced',
   action_seed:11475,global_seed:771,tour:1,weather:'normal',competition:'auto',league:'saved',manager_decisions:true,cup:calculatorSavedCupDefaults()};
 }catch(e){if(calc.savedPreparation===model)model.error=e.message||String(e);}
 finally{if(calc.savedPreparation===model){model.loading=false;if(state.page==='calculator')render();}}
}
function calculatorSavedPreparationWorkspace(){
 const model=calc.savedPreparation,catalog=model?.catalog,d=model?.draft;
 const nav=calculatorModeTabs('save');
 const intro=heading('MATCH PREPARATION','Plan a match from your save','Choose your club and a native AI opponent, then compare complete match plans.');
 if(!state.original)return intro+nav+`<div class="card calc-live-empty"><h2>Open a saved campaign</h2><p>Choose clubs from a loaded save to compare the starting XI, formation, tactics and manager decisions.</p><button class="button primary" id="calc-planner-open-save">Open save</button></div>`;
 if(!catalog)return intro+nav+`<section class="card calc-save-planner"><p role="status">${esc(model?.loading?'Reading saved clubs…':model?.error||'Choose clubs from the loaded campaign.')}</p>${!model?.loading?'<button class="button" id="calc-planner-retry">Read saved clubs</button>':''}</section>`;
 const clubs=savedPreparationVisibleClubs(model),countries=[...new Set(catalog.clubs.map(c=>c.country))].sort();
 const option=(value,label,current)=>`<option value="${esc(value)}" ${String(value)===String(current)?'selected':''}>${esc(label)}</option>`;
 const select=(id,label,options)=>`<label>${label}<select id="${id}">${options}</select></label>`;
 const clubOptions=current=>clubs.map(c=>option(c.id,`${c.name} · ${c.country} · ${c.players} players`,current)).join('');
 const opener=d.league==='season_start'&&!calculatorSavedCups[d.competition];
 const number=(id,label,value,max)=>`<label>${label}<input id="${id}" type="number" min="${id==='calc-save-tour'&&!opener&&!calculatorSavedCups[d.competition]?1:0}" max="${max}" step="1" value="${value}" ${id==='calc-save-tour'&&opener?'readonly':''} required></label>`;
 const setup=`<section class="card calc-save-planner"><p><strong>${esc(state.original.team)}</strong> · ${esc(state.original.file_name)}. Uses the loaded save; reload it to include later changes. Staged editor changes are excluded.</p><p>Both squads are visible before kickoff. The opponent uses the native AI. Predictions use the chosen virtual match’s roll sequences and do not forecast a scheduled match’s startup rolls.</p><form id="calc-save-plan-form"><fieldset ${calc.searchBusy?'disabled':''}><div class="calc-save-plan-grid">${select('calc-save-country','Country',option('','All countries',d.country)+countries.map(c=>option(c,c,d.country)).join(''))}${select('calc-save-home','Your club · home',clubOptions(d.home))}${select('calc-save-away','Native AI opponent · away',clubOptions(d.away))}${select('calc-save-priority','Advice priority',Object.entries(calculatorSearchPriorities).map(([k,v])=>option(k,v.label,d.priority)).join(''))}</div>${d.priority==='player_development'?'<p class="muted">Favors loan appearances for Glory recovery, youth, underused players and useful class XP. Compares starting opportunities and rotation; goals, fatigue and player safety still matter.</p>':''}<label class="calc-save-manager"><input id="calc-save-manager" type="checkbox" ${d.manager_decisions?'checked':''}> Include manager talks</label><p class="muted">Manager abilities and fame come from ${esc(catalog.manager||'the saved manager')} (${esc(catalog.profile_club)}). League talks use the pair’s domestic table facts. Cup talks use the selected stage and prior-leg or group results.</p><details class="calc-save-simulation" ${d.setup_open?'open':''}><summary>Simulation setup</summary><div class="calc-save-plan-grid">${number('calc-save-action-seed','Match roll sequence',d.action_seed,4294967295)}${number('calc-save-global-seed','Preparation roll sequence',d.global_seed,4294967295)}${number('calc-save-tour','Season league round',d.tour,1000)}${select('calc-save-weather','Weather',['normal','rain','snow','hot'].map(w=>option(w,{normal:'Normal',rain:'Rain',snow:'Snow',hot:'Heat'}[w],d.weather)).join(''))}${select('calc-save-competition','Competition',Object.entries({auto:'Home club’s saved league',amateur:'Amateur',third:'Third',second:'Second',first:'First',premier:'Premier',...calculatorSavedCups}).map(([k,v])=>option(k,v,d.competition)).join(''))}${!calculatorSavedCups[d.competition]?select('calc-save-league','League state',[option('saved','Saved season',d.league||'saved'),option('season_start','Virtual season opener',d.league)].join('')):''}</div>${opener?'<p class="muted">Use the clubs in their saved division with no played league matches and first-round energy preparation. Both clubs must share that division. The campaign stays unchanged.</p>':''}${calculatorSavedCupFields(d)}<p class="muted">The same sequences reproduce the same virtual fixture. Season round affects opponent energy preparation; competition and stage affect manager choices.</p></details><button class="button primary" type="submit">${model.busy?'Analyzing squad, formation & tactics…':'Find best match plan'}</button><p class="muted">Includes squad, reserves, formations, tactics and move-style comparisons. Full analysis can take several minutes.</p></fieldset></form><p class="calc-invalid" id="calc-save-error" role="alert" ${model.error?'':'hidden'}>${esc(model.error)}</p></section>`;
 const result=`<section class="card calc-save-plan-result" id="calc-saved-result" ${model.result?'':'hidden'}>${model.result?(model.result.warnings.length?`<details class="calc-plan-warnings"><summary>Comparison notes (${model.result.warnings.length})</summary>${model.result.warnings.map(w=>`<p class="muted">${esc(w)}</p>`).join('')}</details>`:'')+calculatorPreparationResult(model.result.advice):''}</section>`;
 return intro+nav+calculatorPlanningPanels('save-planning',setup,result,!!model.result);
}
function readCalculatorSavedDraft(model){
 const get=id=>document.getElementById(id);
 model.draft.setup_open=document.querySelector('.calc-save-simulation')?.open||false;
 Object.assign(model.draft,{home:Number(get('calc-save-home').value),away:Number(get('calc-save-away').value),country:get('calc-save-country').value,
  priority:get('calc-save-priority').value,manager_decisions:get('calc-save-manager').checked,
  action_seed:Number(get('calc-save-action-seed').value),global_seed:Number(get('calc-save-global-seed').value),tour:Number(get('calc-save-tour').value),
  weather:get('calc-save-weather').value,competition:get('calc-save-competition').value,league:get('calc-save-league')?.value||'saved'});
 const cup=model.draft.cup||(model.draft.cup=calculatorSavedCupDefaults());
 for(const [field,id] of Object.entries({format:'format',round:'round',prior_home:'prior-home',prior_away:'prior-away',teams:'teams',played:'played',home_points:'home-points',away_points:'away-points'})){
  const input=get('calc-save-cup-'+id);if(input)cup[field]=['format','round'].includes(field)?input.value:Number(input.value);
 }
 if(get('calc-save-cup-away-goals'))cup.away_goals=get('calc-save-cup-away-goals').checked;
 model.revision++;model.result=null;model.error='';sectionTabState['save-planning']='setup';const resultTab=document.getElementById('save-planning-tab-result');if(resultTab)resultTab.disabled=true;
 const result=get('calc-saved-result');if(result){result.hidden=true;result.innerHTML='';}
 const error=get('calc-save-error');if(error){error.hidden=true;error.textContent='';}
}
async function evaluateCalculatorSavedPreparation(formationCandidate=false,followRefinement=null){
 if(calc.searchBusy)return;
 const model=calc.savedPreparation;if(!model?.catalog)return;
 readCalculatorSavedDraft(model);
 const d=model.draft,revision=model.revision;
 if(d.home===d.away){model.error='Choose two different clubs.';render();return;}
 const request={fingerprint:model.catalog.fingerprint,teams:[d.home,d.away],seeds:{action_seed:d.action_seed,global_seed:d.global_seed,tour:d.tour},
  context:{weather:d.weather,competition:d.competition},priority:d.priority,manager_decisions:d.manager_decisions,health_candidate:true,formation_candidate:true};
 if(followRefinement)request.follow_refinement=followRefinement;
 if(calculatorSavedCups[d.competition])request.context.cup=calculatorSavedCupContext(d);
 else if(d.league==='season_start')request.context.league='season_start';
 model.busy=true;calc.searchBusy=true;render();
 try{
  const response=await invoke('advise_saved_preparation',{request});
  if(calc.savedPreparation!==model||revision!==model.revision||state.page!=='calculator'||calc.preparationMode!=='save')return;
  if(response.fingerprint!==model.catalog.fingerprint)throw new Error('The save changed during analysis. Reload the clubs before comparing again.');
  model.result=response;sectionTabState['save-planning']='result';sectionTabState['match-plan']='lineup';
 }catch(e){if(calc.savedPreparation===model&&revision===model.revision)model.error=e.message||String(e);}
 finally{
  model.busy=false;calc.searchBusy=false;
  if(state.page==='calculator'){
   render();
   if(calc.savedPreparation===model&&calc.preparationMode==='save'&&model.result)$('#calc-saved-result')?.closest('[data-section-group]')?.scrollIntoView({block:'nearest'});
  }
 }
}
function bindCalculatorSavedPreparation(){
 if(calc.preparationMode==='save')bindCalculatorMatchPlanControls();
 $('#calc-plan-from-save')?.addEventListener('click',()=>openCalculatorSavedPreparation());
 $('#calc-return-live')?.addEventListener('click',()=>{calc.preparationMode=null;render();});
 $('#calc-planner-open-save')?.addEventListener('click',()=>showOpen());
 $('#calc-planner-retry')?.addEventListener('click',()=>openCalculatorSavedPreparation());
 const form=$('#calc-save-plan-form');
 form?.addEventListener('submit',e=>{e.preventDefault();if(form.reportValidity())evaluateCalculatorSavedPreparation();});
 form?.addEventListener('change',e=>{
  const model=calc.savedPreparation;readCalculatorSavedDraft(model);
  if(e.target.id==='calc-save-country'){
   const clubs=savedPreparationVisibleClubs(model);
   if(!clubs.some(c=>c.id===model.draft.home))model.draft.home=clubs[0]?.id;
   if(!clubs.some(c=>c.id===model.draft.away)||model.draft.away===model.draft.home)model.draft.away=clubs.find(c=>c.id!==model.draft.home)?.id;
   render();
  }
  if(e.target.id==='calc-save-league'){
   if(model.draft.league==='season_start'){model.draft.saved_tour=model.draft.tour||1;model.draft.tour=0;}
   else model.draft.tour=model.draft.saved_tour||1;
  }
  if(e.target.id==='calc-save-competition'&&calculatorSavedCups[model.draft.competition]&&model.draft.league==='season_start'){
   model.draft.league='saved';model.draft.tour=model.draft.saved_tour||1;
  }
  if(['calc-save-competition','calc-save-league','calc-save-cup-format','calc-save-cup-teams'].includes(e.target.id))render();
 });
}
