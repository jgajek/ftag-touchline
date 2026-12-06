/* Native-backed substitutions: choices are validated by Rust and stay pending until a stoppage. */
function calculatorSubstitutionTeam(){const phase=calculatorRestartPhase();if(phase)return phase.active_team;const c=calc.contactContext;return c?.restarts?.findIndex((r,i)=>r.turns_remaining>0&&calc.drawSnapshot?.human?.[i]!==false)??-1;}
function calculatorSubstitutionStamp(){return JSON.stringify([calc.scene,calc.contactContext]);}
function calculatorSubstitutionPanel(){
 const c=calc.contactContext;if(!c)return '';
 if(c.manual_changes_allowed==null)return '<p class="calc-attribute-note">Read the running game again to capture substitution availability.</p>';
 if(!c.manual_changes_allowed)return '<p class="calc-attribute-note">Manager changes are disabled in this match.</p>';
 const data=calc.substitutionList,stamp=calculatorSubstitutionStamp();
 if(!data||data.stamp!==stamp||data.loading)return '<p role="status">Loading legal substitutions…</p>';
 if(data.error)return '<p role="status">'+esc(data.error)+'</p>';
 if(!data.options.length)return '<p class="calc-attribute-note">No legal bench substitutions remain for the active team.</p>';
 const intent=calc.substitutionIntent;if(intent&&data.options.some(o=>o.choice.team===intent.team&&o.choice.outgoing===intent.outgoing&&o.choice.incoming===intent.incoming)){data.outgoing=intent.outgoing;data.incoming=intent.incoming;calc.substitutionIntent=null;}
 const outgoing=[...new Map(data.options.map(o=>[o.choice.outgoing,o.outgoing_name])).entries()];
 if(!outgoing.some(([id])=>id===data.outgoing))data.outgoing=outgoing[0][0];
 const incoming=data.options.filter(o=>o.choice.outgoing===data.outgoing);
 if(!incoming.some(o=>o.choice.incoming===data.incoming))data.incoming=incoming[0].choice.incoming;
 const now=data.options[0].immediate,saved=data.options[0].saved_only;
 return '<h3>Substitutions</h3><p class="calc-attribute-note">'+(saved?'This game version saves penalty substitutions to the manager backup without publishing or loading them. The current taker, goalkeeper and any injury block stay in place.':now?'Replace a player now during restart setup.':'Queue a bench player for the next substitution stoppage.')+' This uses no action point, energy or draw.</p>'+
 '<label class="field">Coming off<select id="calc-sub-out" '+(calc.restartBusy?'disabled':'')+'>'+outgoing.map(([id,n])=>'<option value="'+id+'" '+(id===data.outgoing?'selected':'')+'>'+esc(n)+'</option>').join('')+'</select></label>'+
 '<label class="field">Coming on<select id="calc-sub-in" '+(calc.restartBusy?'disabled':'')+'>'+incoming.map(o=>'<option value="'+o.choice.incoming+'" '+(o.choice.incoming===data.incoming?'selected':'')+'>'+esc(o.incoming_name)+'</option>').join('')+'</select></label>'+
 '<button class="button primary" id="calc-sub-queue" '+(calc.restartBusy?'disabled':'')+'>'+(saved?'Preview manager backup':now?'Preview substitution now':'Queue substitution')+'</button><p class="calc-attribute-note">Preview only. Follow the same choices in the game; Undo substitution restores this scenario.</p>';
}
async function loadCalculatorSubstitutions(){
 if(calc.panel!=='setup'||!calc.contactContext?.manual_changes_allowed)return;
 const stamp=calculatorSubstitutionStamp();if(calc.substitutionList?.stamp===stamp)return;
 const data=calc.substitutionList={stamp,loading:true,options:[]};
 try{data.options=await invoke('list_substitutions',{scene:clone(calc.scene),context:clone(calc.contactContext),team:calculatorSubstitutionTeam()});}
 catch(e){data.error=e.message||String(e);}
 finally{data.loading=false;if(calc.substitutionList===data&&state.page==='calculator'&&calc.panel==='setup'&&stamp===calculatorSubstitutionStamp())render();}
}
async function applyCalculatorSubstitution(choice){
 if(calc.restartBusy)return;
 const before={kind:'substitution',scene:clone(calc.scene),context:clone(calc.contactContext),executionSnapshot:calc.executionSnapshot?clone(calc.executionSnapshot):null,fixtureObservation:calc.fixtureObservation?clone(calc.fixtureObservation):null,fixtureEpoch:calc.fixtureEpoch||null,liveReviewCapture:calc.liveReviewCapture||null,liveReviewKey:calc.liveReviewKey||null,snapshot:calc.drawSnapshot?clone(calc.drawSnapshot):null,selected:calc.selected,source:calc.source};
 const stamp=calculatorSubstitutionStamp(),request=calc.restartRequest=(calc.restartRequest||0)+1;
 calc.restartBusy=true;render();
 try{
  const next=await invoke('preview_substitution',{scene:before.scene,context:before.context,choice});
  if(request!==calc.restartRequest||stamp!==calculatorSubstitutionStamp())return;
  (calc.restartHistory||=[]).push(before);calc.scene=next.scene;calc.contactContext=next.contact_context;calc.executionSnapshot=null;calc.fixtureObservation=null;calc.fixtureEpoch=null;calc.liveReviewCapture=null;calc.liveReviewKey=null;if(next.immediate){calc.selected=next.scene.actor;calc.restartPlayer=null;calc.restartTarget=null;calc.restartCover=null;}
  calc.source=next.detail;calc.drawResult='';calc.menu=false;calc.skillPreview=null;
 }catch(e){if(request===calc.restartRequest)toast(e.message||String(e),true);}
 finally{if(request===calc.restartRequest){calc.restartBusy=false;if(state.page==='calculator')render();}}
}
function bindCalculatorSubstitutions(){
 $('#calc-sub-out')?.addEventListener('change',e=>{calc.substitutionList.outgoing=Number(e.target.value);render();});
 $('#calc-sub-in')?.addEventListener('change',e=>{calc.substitutionList.incoming=Number(e.target.value);});
 $('#calc-sub-queue')?.addEventListener('click',()=>{const d=calc.substitutionList,o=d?.options.find(o=>o.choice.outgoing===d.outgoing&&o.choice.incoming===d.incoming);if(o)applyCalculatorSubstitution(o.choice);});
 if(calc.substitutionFocus&&$('#calc-sub-queue')){calc.substitutionFocus=false;$('#calc-sub-queue').classList.add('calc-choice-preview');$('#calc-sub-queue').focus({preventScroll:true});}
 loadCalculatorSubstitutions();
}
