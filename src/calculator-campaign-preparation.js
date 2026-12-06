'use strict';
function calculatorCampaignDateMismatch(error){return (error?.message||String(error)).startsWith('The campaign date differs from the loaded save');}
function calculatorCampaignSaveMessage(error){return 'Save the current career in FTG, then refresh from game.';}
async function openCalculatorCampaignPreparation({allowSaveRefresh=true,saveRefreshed=false,draft=null}={}){
 if(calc.searchBusy)return;
 calc.preparationMode='campaign';sectionTabState['campaign-planning']='setup';
 const previous=calc.campaignPreparation;
 clearTimeout(previous?.kickoff?.timer);
 const hasDraft=!!(draft||previous?.draft);
 const model=calc.campaignPreparation={loading:!!state.original,revision:0,error:'',capture:null,result:null,saveSyncRequired:false,syncNotice:saveRefreshed?'Updated from the latest saved campaign.':'',
  draft:draft?clone(draft):previous?.draft?clone(previous.draft):{priority:calc.searchPriority||'balanced',action_seed:11475,global_seed:771,tour:1,weather:'normal',competition:'auto',manager_decisions:true,use_observed_fixture:false,cup:calculatorSavedCupDefaults()}};
 const original=state.original;render();
 if(!original)return;
 try{
  const capture=await invoke('capture_campaign_preparation');
  if(calc.campaignPreparation!==model||state.original!==original||calc.preparationMode!=='campaign')return;
  // A successful campaign capture certifies that tactical play is over. Drop
  // its board and plan so returning to Live cannot show the previous fixture.
  resetCalculatorRestart();
  for(const key of ['contactContext','drawSnapshot','nativeAiSnapshot','executionSnapshot','fixtureObservation','fixtureEpoch','liveReviewCapture','liveReviewKey','matchPlan','recommendations','preparation','penaltyReadout','penaltyAdvice','halftimeAdvice'])calc[key]=null;
  model.capture=capture;
  const sameFixture=previous?.result&&previous.result.fingerprint===capture.fingerprint&&calculatorCampaignFixtureKey(previous.capture)===calculatorCampaignFixtureKey(capture);
  const unchanged=sameFixture&&capture.preparation_fingerprint&&previous.capture?.preparation_fingerprint===capture.preparation_fingerprint;
  if(unchanged)model.result=previous.result;
  model.draft.use_observed_fixture=!!capture.fixture?.weather;model.draft.manager_decisions=true;
  if(!capture.fixture?.weather)model.draft.use_observed_fixture=false;
  if(['amateur','third','second','first','premier'].includes(capture.competition_hint))model.draft.competition=capture.competition_hint;
  // A save fingerprint does not include unsaved changes made in FTG. Rebuild
  // existing advice when the actual squads, placements or manager inputs move.
  // Every refresh also reads a new opening, even with an unchanged formation.
  if(sameFixture&&!unchanged)await evaluateCalculatorCampaignPreparation(false,null,capture);
  else await forecastCalculatorCampaignKickoff();
 }catch(e){if(calc.campaignPreparation===model&&state.original===original){
  if(calculatorCampaignDateMismatch(e)){
   model.saveSyncRequired=true;model.error=calculatorCampaignSaveMessage(e);
   // Defaults have not been shown yet. Reinitialize them from the successful
   // fixture read rather than treating them as choices the user already made.
   if(!hasDraft)model.draft=null;
   // One refresh per user request. A still-unsaved game must not cause a
   // recursive reload loop, and editor changes must never be discarded here.
   if(allowSaveRefresh&&!state.busy&&!dirtyCount()&&state.page==='calculator'&&calc.preparationMode==='campaign'){
    await loadSave(original.path,{discard:true,preservePage:true,campaignSaveRefreshed:true});
   }
  }else model.error=e.message||String(e);
 }}
 finally{if(calc.campaignPreparation===model){model.loading=false;if(state.page==='calculator')render();}}
}
function calculatorCampaignKey(value){
 const sorted=v=>Array.isArray(v)?v.map(sorted):v&&typeof v==='object'?Object.fromEntries(Object.keys(v).sort().map(k=>[k,sorted(v[k])])):v;
 return JSON.stringify(sorted(value));
}
function calculatorCampaignFixtureKey(c){return c?calculatorCampaignKey([c.club,c.opponent,c.date,c.clubs,c.fixture]):'';}
function calculatorCampaignStatus(error){
 const text=error?.message||String(error);
 if(/belongs to a different campaign/i.test(text))return {kind:'unavailable',text:'Open the save for the career running in FTG.'};
 if(/campaign date differs/i.test(text))return {kind:'unavailable',text:calculatorCampaignSaveMessage(error)};
 if(/tactical match is active/i.test(text))return {kind:'in_match',text:'Match started. Continue in Live match.'};
 if(/expired/i.test(text))return {kind:'expired',text:'Opening expired. Refresh from game before starting.'};
 if(/music|background|random stream|RNG/i.test(text))return {kind:'changed',text:'The game’s rolls changed. Refresh from game.'};
 if(/single-player career|hotseat/i.test(text))return {kind:'unavailable',text:'Kickoff forecasting requires a single-player career.'};
 if(/save the current|save.*career|save_locked/i.test(text))return {kind:'unavailable',text:'Save your career in FTG, then refresh from game.'};
 if(/changed|no longer available/i.test(text))return {kind:'changed',text:'The game changed. Refresh from game.'};
 return {kind:'unavailable',text:'Opening unavailable. Leave Squad → Opponent open and refresh from game.'};
}
function calculatorCampaignApplied(model){
 const f=model.kickoff?.result,r=model.result?.advice;
 if(!r||!f?.lineup||Date.now()>=model.kickoff.expiresAt)return null;
 const key=list=>JSON.stringify(list.map(p=>[p.manage_id,p.placement,p.primary_class||null]).sort((a,b)=>a[0]-b[0]));
 return key(r.lineup)===key(f.lineup)&&(r.selected.manager?.kickoff?.kind||null)===(f.kickoff_talk||null);
}
function calculatorCampaignKickoffPanel(model){
 const k=model.kickoff,expired=k?.result&&Date.now()>=k.expiresAt;
 const applied=calculatorCampaignApplied(model);
 const content=k?.busy?'<p class="muted" role="status">Reading the game’s opening…</p>':k?.result&&!expired?
  calculatorOpeningForecast(k.result.opening,'Kickoff · current game lineup')+`<p class="calc-campaign-next">${applied===false?'Apply the recommended lineup and talk in FTG, then refresh from game.':applied===true?'Your game lineup matches the plan. Start the match before this forecast expires.':'Start through Back → To the Match → Play.'}</p>`:
  `<p class="calc-campaign-status" role="status">${esc(expired?'Opening expired. Refresh from game before starting.':k?.status?.text||'Refresh from game to read the opening.')}</p>`;
 return `<section class="card calc-campaign-kickoff" aria-label="Match opening">${content}</section>`;
}
function calculatorCampaignScheduleCheck(model,k,delay=5000){
 clearTimeout(k.timer);
 k.timer=setTimeout(()=>{if(calc.campaignPreparation===model&&model.kickoff===k)validateCalculatorCampaignKickoff();},delay);
}
async function validateCalculatorCampaignKickoff(){
 const model=calc.campaignPreparation,k=model?.kickoff;
 if(state.page!=='calculator'||calc.preparationMode!=='campaign'||!k?.result||k.checking)return;
 if(Date.now()>=k.expiresAt){k.status={kind:'expired',text:'Opening expired. Refresh from game before starting.'};k.result=null;render();return;}
 if(calc.searchBusy||document.hidden){calculatorCampaignScheduleCheck(model,k);return;}
 if(!k.result.capture)return;
 k.checking=true;
 try{
  const checked=await invoke('validate_campaign_kickoff',{capture:k.result.capture});
  if(calc.campaignPreparation!==model||model.kickoff!==k)return;
  if(checked.status!=='current'){
   k.status=checked.status==='in_match'?{kind:'in_match',text:'Match started. Continue in Live match.'}:{kind:'changed',text:'The game changed. Refresh from game.'};k.result=null;render();
  }else{
   k.expiresAt=Math.min(k.expiresAt,Date.now()+checked.expires_in_seconds*1000);
   calculatorCampaignScheduleCheck(model,k,Math.min(5000,Math.max(50,k.expiresAt-Date.now()+20)));
  }
 }catch(e){if(calc.campaignPreparation===model&&model.kickoff===k){k.status=calculatorCampaignStatus(e);k.result=null;render();}}
 finally{k.checking=false;}
}
async function forecastCalculatorCampaignKickoff(){
 const model=calc.campaignPreparation;if(!model?.capture)return;
 const original=state.original,priority=model.result?.advice?.selected?.strategy?.policy?.priority||model.draft.priority;
 clearTimeout(model.kickoff?.timer);const k=model.kickoff={busy:true,result:null};render();
 try{
  const result=await invoke('forecast_campaign_kickoff',{priority});
  if(calc.campaignPreparation!==model||state.original!==original||model.kickoff!==k)return;
  if(result.club&&result.club!==model.capture.club||result.opponent&&result.opponent!==model.capture.opponent
   ||result.fixture&&calculatorCampaignKey(result.fixture)!==calculatorCampaignKey(model.capture.fixture))throw Error('The game changed');
  if(result.expires_in_seconds<=0)throw Error('Kickoff forecast expired');
  Object.assign(k,{busy:false,result,expiresAt:Date.now()+result.expires_in_seconds*1000});
  const talk=model.result?.advice?.selected?.manager?.kickoff;
  if(talk?.kind&&talk.kind===result.kickoff_talk){talk.already_paid=true;talk.cost=0;}
  calculatorCampaignScheduleCheck(model,k,Math.min(5000,result.expires_in_seconds*1000+20));
 }catch(e){if(calc.campaignPreparation===model&&state.original===original&&model.kickoff===k){k.status=calculatorCampaignStatus(e);k.result=null;}}
 finally{k.busy=false;if(calc.campaignPreparation===model&&state.page==='calculator')render();}
}
function calculatorCampaignPreparationWorkspace(){
 const model=calc.campaignPreparation,c=model?.capture,d=model?.draft;
 const intro=heading('MATCH PREPARATION','Plan your next match','');
 const nav=calculatorModeTabs('campaign');
 if(!state.original)return intro+nav+`<section class="card"><h2>Open your campaign save</h2><button class="button primary" id="calc-planner-open-save">Open save</button></section>`;
 if(!c)return intro+nav+`<section class="card calc-save-planner"><p role="status">${model?.loading?'Reading game squads…':model?.saveSyncRequired?esc(calculatorCampaignSaveMessage(model.error||'')):esc(model?.error?calculatorCampaignStatus(model.error).text:'Open Squad → Opponent in FTG.')}</p><button class="button primary" id="calc-campaign-read" ${calc.searchBusy||model?.loading?'disabled':''}>${model?.loading?'Reading…':'Refresh from game'}</button>${model?.error&&calculatorCampaignStatus(model.error).kind==='in_match'?'<button class="button subtle" id="calc-campaign-live">Open live advice</button>':''}${model?.saveSyncRequired&&dirtyCount()?'<button class="button subtle" id="calc-campaign-reload">Reload save…</button>':''}</section>`;
 const f=c.fixture,fixture=f?`${f.human_home?'Home':'Away'} · ${{amateur:'Amateur league',third:'Third league',second:'Second league',first:'First league',premier:'Premier league',...calculatorSavedCups}[f.competition]||f.competition} · ${{normal:'Normal',rain:'Rain',snow:'Snow',hot:'Heat'}[f.weather]||'Weather not ready'}`:'';
 const status=model.kickoff?.status,live=status?.kind==='in_match';
 const toolbar=`<section class="card calc-campaign-toolbar"><div><strong>${esc(c.club)} vs ${esc(c.opponent)}</strong><p class="muted">${esc(fixture)}</p></div><form id="calc-campaign-plan-form"><label>Objective<select id="calc-campaign-priority" ${calc.searchBusy?'disabled':''}>${Object.entries(calculatorSearchPriorities).map(([key,value])=>`<option value="${key}" ${d.priority===key?'selected':''}>${esc(value.label)}</option>`).join('')}</select></label><button type="submit" class="button primary" ${calc.searchBusy||live?'disabled':''}>${model.busy?'Finding your best plan…':model.result?'Rebuild plan':'Find match plan'}</button></form><button class="button subtle" id="calc-campaign-read" ${calc.searchBusy||model.loading?'disabled':''}>${model.loading?'Reading…':'Refresh from game'}</button>${live?'<button class="button primary" id="calc-campaign-live">Open live advice</button>':''}</section>`;
 const result=model.result?`<section class="card calc-save-plan-result" id="calc-campaign-result">${calculatorPreparationResult({...model.result.advice,campaign_planning:true})}</section>`:!model.busy?'<p class="muted calc-campaign-guide">Get a starting XI, formation, reserves and tactics for this opponent.</p>':'';
 return intro+nav+toolbar+(model.error?`<p class="calc-invalid" role="alert">${esc(model.error)}</p>`:'')+(model.result?`<div class="calc-campaign-workspace has-plan">${result}<aside>${calculatorCampaignKickoffPanel(model)}</aside></div>`:calculatorCampaignKickoffPanel(model)+result);
}
function readCalculatorCampaignDraft(model){
 const priority=document.getElementById('calc-campaign-priority')?.value||model.draft.priority;
 if(priority!==model.draft.priority){model.draft.priority=priority;model.revision++;model.result=null;clearTimeout(model.kickoff?.timer);model.kickoff=null;model.error='';}
}
async function evaluateCalculatorCampaignPreparation(formationCandidate=false,followRefinement=null,freshCapture=null){
 if(calc.searchBusy)return;
 const model=calc.campaignPreparation;if(!model?.capture)return;
 readCalculatorCampaignDraft(model);const revision=model.revision,original=state.original;
 model.busy=true;model.error='';calc.searchBusy=true;clearTimeout(model.kickoff?.timer);model.kickoff=null;render();
 try{
  const capture=freshCapture||await invoke('capture_campaign_preparation');
  if(calc.campaignPreparation!==model||state.original!==original||model.revision!==revision)return;
  model.capture=capture;
  if(!capture.fixture?.weather)throw Error('Open match preparation → Formation in FTG, then refresh from game.');
  const request={capture:capture.capture,seeds:{action_seed:11475,global_seed:771,tour:capture.fixture.league_round||0},context:{weather:capture.fixture.weather,competition:capture.competition_hint},priority:model.draft.priority,manager_decisions:true,use_observed_fixture:true,health_candidate:true,formation_candidate:true};
  if(followRefinement)request.follow_refinement=followRefinement;
  const response=await invoke('advise_campaign_preparation',{request});
  if(calc.campaignPreparation!==model||model.revision!==revision||state.original!==original||state.page!=='calculator'||calc.preparationMode!=='campaign')return;
  if(response.capture!==capture.capture||response.fingerprint!==capture.fingerprint)throw Error('The game changed. Refresh from game.');
  model.result=response;sectionTabState['match-plan']='lineup';
  await forecastCalculatorCampaignKickoff();
 }catch(e){if(calc.campaignPreparation===model&&state.original===original){model.error=e.message||String(e);model.result=null;}}
 finally{model.busy=false;calc.searchBusy=false;if(state.page==='calculator')render();}
}
function bindCalculatorCampaignPreparation(){
 $('#calc-plan-campaign')?.addEventListener('click',()=>openCalculatorCampaignPreparation());
 $('#calc-campaign-read')?.addEventListener('click',()=>openCalculatorCampaignPreparation());
 $('#calc-campaign-reload')?.addEventListener('click',reloadSave);
 $('#calc-campaign-live')?.addEventListener('click',()=>{if(calc.campaignPreparation?.result)calculatorFollowMatchPlan();else{calc.preparationMode=null;render();}});
 if(calc.preparationMode!=='campaign')return;
 bindCalculatorMatchPlanControls();
 $('#calc-campaign-plan-form')?.addEventListener('submit',e=>{e.preventDefault();evaluateCalculatorCampaignPreparation();});
 $('#calc-campaign-priority')?.addEventListener('change',()=>{readCalculatorCampaignDraft(calc.campaignPreparation);forecastCalculatorCampaignKickoff();});
}
window.addEventListener('focus',()=>validateCalculatorCampaignKickoff());
