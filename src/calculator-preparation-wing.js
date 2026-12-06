'use strict';
function calculatorPreparationMetricChanges(before,after){
 if(!before||!after)return '';
 const fields=[['goals_scored','goals'],['goals_conceded','goals conceded'],['assists','assists'],['saves','saves'],
  ['tackles','tackles'],['positional_xp','positional XP'],['yellow_cards','yellow cards'],['red_cards','red cards'],
  ['added_injury_days','injury days'],['energy_spent','energy used'],['shots','shots'],['opponent_shots','opponent shots'],['opponent_corners','opponent corners']];
 return fields.filter(([key])=>Number.isFinite(before[key])&&Number.isFinite(after[key])&&before[key]!==after[key])
  .map(([key,label])=>`${label} ${calculatorPreparationNumber(before[key])} → ${calculatorPreparationNumber(after[key])}`).join('; ');
}
function calculatorPreparationWingKickoffReview(r){
 const review=r.follow?.wing_kickoff;if(!review)return '';
 const prior=review.incumbent,number=calculatorPreparationNumber;
 const rows=(review.trials||[]).map(t=>{
  if(!t.complete||!Number.isFinite(t.utility))return '<li>Comparison unfinished; this alternative remains unscored.</li>';
  const selected=t.selected&&!r.follow.reused_plan;
  const positionsRetained=!selected&&!r.follow.reused_plan&&Array.isArray(t.strategy?.lineup)&&t.strategy.lineup.length>0
   &&JSON.stringify(t.strategy.lineup)===JSON.stringify(r.selected?.strategy?.lineup);
  const gain=Number.isFinite(prior?.worst_utility)?` (${t.utility>=prior.worst_utility?'+':''}${number(t.utility-prior.worst_utility)})`:'';
  const changes=selected?calculatorPreparationMetricChanges(prior?.outcomes?.[0]?.metrics,r.selected?.metrics):'';
  const status=selected?'Selected paired setup.':positionsRetained?'Paired positions retained with the selected tactics.':'Alternative not selected.';
  return `<li><p>${status} ${positionsRetained?'Placement-only combined value':'Combined value'}: ${esc(number(t.utility)+gain)}.</p>${t.reason?`<p>${esc(t.reason)}</p>`:''}${changes?`<p>${esc(changes)}.</p>`:''}</li>`;
 }).join('');
 return `<details class="calc-attack-comparisons calc-wing-kickoff-comparisons"><summary>Wing kickoff tradeoffs</summary><p>Compare giving a natural winger kickoff on an open flank while moving the central midfielder into the vacated position. The starting XI stays the same. The completed match decides whether the setup helps.</p>${rows?`<ul>${rows}</ul>`:'<p>No additional comparison finished.</p>'}<p class="muted">Compared with the best completed plan immediately before this proposal.</p></details>`;
}
