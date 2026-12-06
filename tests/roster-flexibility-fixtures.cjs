const make=(id,code,skills=[],attributes=[40,20,20,20])=>({id,name:'Player '+id,class:FTAGRules.classCodes.indexOf(code),class2:FTAGRules.classCodes.indexOf(code),class_star:2,secondary_classes:[],attributes,
 giftedness:3,skills:[...skills,...Array.from({length:Math.max(0,2-skills.length)},()=>({id:'',level:0,progress:null}))],skill_caps:[3,3],skill_plan:[],energy:100,health:{injured:false},development:{talent_tier:0}});
const skill=(id,level)=>({id:'skill_'+id,level,progress:null});
function opponents(){return [
 {id:500,name:'Cannon counter club',scope:'league',players:[make(501,'GK',[skill('strong_gk',3)],[1,10,60,40]),make(502,'FW',[skill('cannon_kick',2)]),make(503,'CM',[skill('pass_forward',2)])]},
 {id:600,name:'Rainbow counter club',scope:'league',players:[make(601,'GK',[skill('reaction',3)],[1,10,40,40]),make(602,'FW',[skill('avoid_trick',3)]),make(603,'CM',[skill('far_pass',3)])]},
 {id:700,name:'Dual counter club',scope:'selected',players:[make(701,'GK',[skill('strong_gk',3),skill('reaction',3)],[1,10,70,50]),make(702,'CF'),make(703,'RM')]}
];}
module.exports={make,skill,opponents};
