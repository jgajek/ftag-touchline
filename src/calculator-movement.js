'use strict';
function calculatorMovementTrace(from,to){
 const p=[...from],d=[Math.abs(to[0]-p[0]),Math.abs(to[1]-p[1])],sign=[Math.sign(to[0]-p[0]),Math.sign(to[1]-p[1])],major=Number(d[1]>d[0]),minor=1-major,out=[];let error=2*d[minor]-d[major];
 for(let i=0;i<d[major];i++){if(error>=0){p[minor]+=sign[minor];error-=2*d[major];}p[major]+=sign[major];error+=2*d[minor];out.push([...p]);}
 for(let i=0;i<out.length-1;i++)out[i][0]=Math.max(1,Math.min(10,out[i][0]));return out;
}
function calculatorMovementZone(a,p=[a.x,a.y]){
 const cls=a.class.toLowerCase(),group=['cd','ld','rd','sw'].includes(cls)?'df_bonus':['lm','rm','cm','dm','am'].includes(cls)?'mf_bonus':'fw_bonus';
 const [x,y]=a.team===0?[11-p[0],p[1]]:[p[0],6-p[1]];return nativeMovementRules.zones[group]?.[x]?.[cls]?.[y]==='0';
}
function calculatorRunAllowed(a,to,ball=true){
 const d=[Math.abs(a.x-to[0]),Math.abs(a.y-to[1])],distance=Math.max(...d),key={M:'mf0',MF:'mf',FW:'fw'}[a.class],base=nativeMovementRules.class_move[key]?.[ball?'mvball':'move']||1;
 if(!distance)return false;
 if(distance>base){
  const bonus=['LM','RM'].includes(a.class)?(d[1]===0?3:1):['LD','RD'].includes(a.class)?(d[1]===0?2:1):['LF','RF'].includes(a.class)||(!ball&&['DM','CM'].includes(a.class))?1:0;
  const route=calculatorMovementTrace([a.x,a.y],to);
  if(distance>4||!bonus||route.length-1>bonus||![[a.x,a.y],...route.slice(0,-1)].every(p=>calculatorMovementZone(a,p)))return false;
 }
 const s=calc.scene,occupied=p=>s.players.some(q=>!q.wall&&q.x===p[0]&&q.y===p[1]);
 if(occupied(to)||(ball&&calculatorMovementTrace([a.x,a.y],to).some(occupied)))return false;
 const own=a.team===0?0:11,gk=a.goalkeeper??['G','GK'].includes(a.class);
 if((ball&&to[0]===11-own&&to[1]===3)||(gk&&to[0]===own&&to[1]===3))return true;
 if(to[0]===0||to[0]===11)return false;
 return !(ball&&gk&&((a.x===own&&a.y===3)||(a.x===(a.team===0?1:10)&&a.y>=2&&a.y<=4)));
}

function calculatorBallPlayer(){
 if(calc.contactContext?.restarts?.every(r=>r.ball_slot===-1))return null;
 return calc.scene.players.find(p=>p.id===calc.scene.ball)||null;
}
function calculatorLooseBall(){
 const p=calc.contactContext?.ball_position;if(calculatorBallPlayer()||!p)return '';
 return `<g class="calc-loose-ball" pointer-events="none" transform="translate(${42+p[0]*60},${32+p[1]*40})"><circle class="calc-ball" r="7"/><path class="calc-ball-mark" d="m0 -4 4 3-2 5h-4l-2-5Z"/></g>`;
}

function calculatorPassRestriction(){
 const s=calc.scene;if(s.action!=='pass')return '';
 const a=s.players.find(p=>p.id===s.actor),to=s.target,c=calc.contactContext;if(!a||!c)return '';
 if(c.ball_head&&Math.max(Math.abs(a.x-to[0]),Math.abs(a.y-to[1]))>2)return 'Header passes require a teammate within two squares';
 if(c.ball_reflect){const d0=[a.x-c.ball_reflect[0],a.y-c.ball_reflect[1]],d1=[to[0]-a.x,to[1]-a.y];if(d0[0]*d1[0]+d0[1]*d1[1]>0)return 'A reflected ball cannot be passed onward in that direction';}
 return '';
}
function calculatorPassTargetAllowed(a,to){
 if(calc.contactContext?.ball_head&&Math.max(Math.abs(a.x-to[0]),Math.abs(a.y-to[1]))>2)return false;
 const r=calc.contactContext?.ball_reflect;return !r||(a.x-r[0])*(to[0]-a.x)+(a.y-r[1])*(to[1]-a.y)<=0;
}

function calculatorShotRestriction(action=calc.scene.action,a=calc.scene.players.find(p=>p.id===calc.scene.actor),to=calc.scene.target){
 if(!['precision','power'].includes(action)||!a)return '';
 const c=calc.contactContext,r=c?.restarts?.[a.team],n=c?.players?.[a.id];
 const own=a.team===0?0:11,gk=a.goalkeeper??['G','GK'].includes(a.class),protectedKeeper=gk&&((a.x===own&&a.y===3)||(a.x===(a.team===0?1:10)&&a.y>=2&&a.y<=4));
 if(r?.first_move||r?.corner||protectedKeeper)return 'This shot is unavailable on the opening move, at a corner or from the protected goalkeeper area';
 if(c?.ball_head&&Math.max(Math.abs(a.x-to[0]),Math.abs(a.y-to[1]))>2)return 'Header shots require the goal within two squares';
 if(action==='precision'&&n?.native_patches?.some(p=>p.id==='lofted_pass'))return 'Precision Shot is unavailable while the lofted-pass effect is active';
 const p=c?.ball_reflect;if(p&&(a.x-p[0])*(to[0]-a.x)+(a.y-p[1])*(to[1]-a.y)>0)return 'A reflected ball cannot be shot onward in that direction';
 return '';
}
