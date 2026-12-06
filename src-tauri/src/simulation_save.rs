//! Read-only save adapter for native league fixtures and historical exhibitions.
use crate::{
    draw_forecast::Snapshot,
    editor::Session,
    format::{self, Save},
    roster::{self, Value},
    simulation::State,
};
use format::Result;
use serde::{Deserialize, Serialize};

#[derive(Clone, Serialize)]
pub struct Club {
    pub id: u32,
    pub name: String,
    pub country: String,
    pub players: usize,
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Preparation {
    Saved,
    Ordinary,
    OpponentAware,
}

/// Explicit synthetic matchup seeds, not a prediction of the next campaign
/// fixture. The campaign generator starts at kickoff; presentation/startup
/// draws are deliberately outside this seed contract.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct KickoffSeeds {
    pub action_seed: u32,
    pub campaign_seed: u32,
}
/// Explicit streams for fresh field population, without virtual-fixture labels.
/// The caller supplies the campaign stream after its remaining startup callbacks
/// and must establish that boundary and freshness. Field population cannot
/// consume campaign rolls in this supported no-talk initialization path.
/// This type does not certify a scheduled prediction or select/pay for talks.
#[derive(Clone,Serialize)]
pub struct InitializedKickoff {
    draws:Snapshot,campaign:crate::draw_forecast::Generator,
    ai:crate::native_ai::Snapshot,human_home:bool,
}
impl InitializedKickoff {
    pub fn from_action_seed(action_seed:u32,campaign:crate::draw_forecast::Generator,human_home:bool)->Result<Self> {
        use crate::draw_forecast::Generator;
        campaign.validate()?;
        let mut primary=Generator::from_native_seed(action_seed);
        let (private,_)=crate::native_ai::setup_generator(&mut primary)?;
        let human=if human_home {[true,false]}else{[false,true]};
        let draws=Snapshot{generator:primary,history:vec![-1;20],balanced:true,
            low_random:0,human,warnings:vec![]};
        let ai=crate::native_ai::Snapshot{generator:private,
            teams:human.map(|human|crate::native_ai::TeamSnapshot{automatic:!human,..Default::default()}),
            continuation_complete:true,warnings:vec![]};
        Ok(Self{draws,campaign,ai,human_home})
    }
}
/// A kickoff choice/payment resolved at its source RNG boundary, before field
/// population. Private fields prevent inventing an already-paid checkpoint.
/// This is not a certificate for intervening presentation callbacks or timers.
#[derive(Clone,Serialize)]
pub struct SelectedKickoffManager {
    manager:crate::match_motivation::Context,
    account_before_selection:crate::manager_account::Account,
    campaign_after_selection:crate::draw_forecast::Generator,
    fingerprint:Vec<u8>,teams:[u32;2],human_home:bool,context:String,
}
impl SelectedKickoffManager {
    pub fn campaign_after_selection(&self)->&crate::draw_forecast::Generator {&self.campaign_after_selection}
}
pub fn select_observed_kickoff_manager(session:&Session,teams:[u32;2],tour:u32,
    context:&crate::simulation_context::MatchContext,human_home:bool,
    human:Option<crate::manager_motivation::Kind>,campaign:&crate::draw_forecast::Generator,
)->Result<SelectedKickoffManager> {
    validate_initialized_planning(session,teams,context,true)?;
    if session.save.follow(teams[0])?!=session.save.follow(session.team)? {
        return Err("Observed manager selection requires the active campaign club".into());
    }
    let environment=context.resolve(&session.save,teams[usize::from(!human_home)])?;
    let cup=environment.cup.as_ref().map(|c|c.manager_facts_for(
        crate::cup_fixture::family(&environment.competition)?,usize::from(human_home))).transpose()?;
    let facts=if cup.is_some() {crate::preparation_context::from_save_nonleague(&session.save,teams)?}
        else{crate::preparation_context::from_save_for_fixture(&session.save,teams,false)?};
    let mut manager=crate::match_motivation::Context::from_save(session,teams,tour,
        &environment.competition,&facts.standings,cup)?;
    manager.native_field_projection=true;
    manager.preserve_captured_kickoff(session,teams[0])?;
    campaign.validate()?;let mut campaign=campaign.clone();
    let account_before_selection=manager.account.clone();
    manager.select(1,human,[0.,0.],&mut campaign)?;
    Ok(SelectedKickoffManager{manager,account_before_selection,campaign_after_selection:campaign,
        fingerprint:session.fingerprint.clone(),teams,human_home,
        context:serde_json::to_string(context).map_err(|e|e.to_string())?})
}
/// Continue the selected kickoff after source-ordered action-seed/presentation
/// callbacks, without selecting or paying again. Later halftime decisions use
/// the same native manager context. Candidate regeneration retains the fixed
/// selected AI and field-entry streams; UI callback freshness remains external.
pub fn prepare_observed_managed_initialized_match(session:&Session,teams:[u32;2],
    streams:&InitializedKickoff,context:&crate::simulation_context::MatchContext,
    selected:&SelectedKickoffManager)->Result<State> {
    validate_initialized_planning(session,teams,context,true)?;
    if selected.fingerprint!=session.fingerprint || selected.teams!=teams
        || selected.human_home!=streams.human_home
        || selected.context!=serde_json::to_string(context).map_err(|e|e.to_string())? {
        return Err("Selected kickoff manager belongs to different planning inputs".into());
    }
    let mut continuation=selected.campaign_after_selection.clone();
    let action_seed=continuation.next()>>16;
    if crate::draw_forecast::Generator::from_native_seed(action_seed).seed!=streams.draws.generator.seed {
        return Err("Initialized action seed does not follow manager selection".into());
    }
    let remaining=streams.campaign.index.wrapping_sub(continuation.index);
    if remaining>4096 {return Err("Unresolved manager-to-field campaign stream boundary".into());}
    for _ in 0..remaining {continuation.next();}
    if continuation!=streams.campaign {return Err("Field campaign stream does not continue manager selection".into());}
    let settings=campaign_settings(session)?;
    let mut state=prepare_context_oriented_inner(session,teams,&streams.draws,&streams.campaign,
        Preparation::Saved,Some(&settings),Some(context),None,Some((selected.manager.clone(),None)),streams.human_home,
        Some(selected.account_before_selection.clone()))?;
    state.native_ai_snapshot=Some(streams.ai.clone());
    state.manager_motivation.as_ref().ok_or("Missing initialized manager continuation")?.validate_checkpoint(1)?;
    Ok(state)
}
impl KickoffSeeds {
    pub fn initialize(self) -> Result<(Snapshot, crate::draw_forecast::Generator, crate::native_ai::Snapshot)> {
        use crate::draw_forecast::Generator;
        let mut primary = Generator::from_native_seed(self.action_seed);
        // Native field_action.setup_begin calls logic_state.setup_rgen once,
        // before any match action. It does not enter the balanced-roll history.
        let (private, _) = crate::native_ai::setup_generator(&mut primary)?;
        Ok((Snapshot {
            generator: primary, history: vec![-1; 20], balanced: true,
            low_random: 0, human: [true, false],
            warnings: vec!["Explicit seeded matchup; not a captured campaign fixture prediction".into()],
        }, Generator::from_native_seed(self.campaign_seed), crate::native_ai::Snapshot {
            generator: private,
            teams: [crate::native_ai::TeamSnapshot::default(), crate::native_ai::TeamSnapshot {
                automatic: true, ..Default::default()
            }],
            continuation_complete: true, warnings: vec![],
        }))
    }
}

/// Build arbitrary league opponents without borrowing a live match's AI RNG.
/// Human preparation sees the saved opponent squad; the opponent retains its
/// saved setup and uses the native AI for subsequent match decisions.
pub fn prepare_seeded_match(
    session: &Session, teams: [u32; 2], seeds: KickoffSeeds, strategy: Preparation,
    context: &crate::simulation_context::MatchContext,
) -> Result<State> {
    let (snapshot, campaign, ai) = seeds.initialize()?;
    let mut state = prepare_match(session, teams, &snapshot, &campaign, strategy, context)?;
    state.native_ai_snapshot = Some(ai);
    Ok(state)
}

/// Virtual fixture input. Unlike KickoffSeeds, global_seed starts BEFORE NPC
/// recovery/energy/formation and continues directly into the simulated match.
/// Campaign/presentation startup is outside this experiment's seed contract.
#[derive(Clone,Copy,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OpponentPreparationSeeds {
    pub action_seed:u32,
    pub global_seed:u32,
    pub tour:u32,
}
pub fn prepare_opponent_seeded_match(
    session:&Session,teams:[u32;2],seeds:OpponentPreparationSeeds,strategy:Preparation,
    context:&crate::simulation_context::MatchContext,
)->Result<State> {
    prepare_opponent_oriented_seeded_match(session,teams,seeds,strategy,context,true)
}
/// Fresh native NPC preparation with explicit physical controller orientation.
/// Club IDs remain in logical human/opponent order for either orientation.
pub fn prepare_opponent_oriented_seeded_match(
    session:&Session,teams:[u32;2],seeds:OpponentPreparationSeeds,strategy:Preparation,
    context:&crate::simulation_context::MatchContext,human_home:bool,
)->Result<State> {
    let settings=campaign_settings(session)?;
    let prepared_context=opponent_fixture_context(session,teams,seeds,context,human_home)?;
    let (mut snapshot,global,mut ai)=KickoffSeeds{action_seed:seeds.action_seed,campaign_seed:seeds.global_seed}.initialize()?;
    if !human_home {snapshot.human.swap(0,1);ai.teams.swap(0,1);}
    snapshot.warnings.push("Virtual fixture: global RNG runs from opponent preparation directly into kickoff; campaign/presentation startup draws are outside this seed contract".into());
    if context.league.is_some() {snapshot.warnings.push("Virtual league opener: saved division membership and zero played results; no campaign league or schedule was changed".into());}
    let mut state=prepare_context_oriented(session,teams,&snapshot,&global,strategy,Some(&settings),Some(context),Some((seeds.tour,&prepared_context)),None,human_home)?;
    state.native_ai_snapshot=Some(ai);Ok(state)
}

/// Fresh virtual fixture with source manager callbacks and a paid human talk.
/// The active profile supplies the hypothetical coach's abilities/resources.
pub fn prepare_managed_opponent_seeded_match(
    session:&Session,teams:[u32;2],seeds:OpponentPreparationSeeds,strategy:Preparation,
    context:&crate::simulation_context::MatchContext,kickoff:Option<crate::manager_motivation::Kind>,
)->Result<State> {
    prepare_managed_opponent_oriented_seeded_match(session,teams,seeds,strategy,context,kickoff,true)
}
/// Fresh virtual home/away fixture, including native NPC preparation and
/// manager boundaries. The active profile remains the hypothetical human coach.
pub fn prepare_managed_opponent_oriented_seeded_match(
    session:&Session,teams:[u32;2],seeds:OpponentPreparationSeeds,strategy:Preparation,
    context:&crate::simulation_context::MatchContext,kickoff:Option<crate::manager_motivation::Kind>,human_home:bool,
)->Result<State> {
    let settings=campaign_settings(session)?;
    let prepared_context=opponent_fixture_context(session,teams,seeds,context,human_home)?;
    let environment=context.resolve(&session.save,teams[usize::from(!human_home)])?;
    let cup=environment.cup.as_ref().map(|c|c.manager_facts_for(crate::cup_fixture::family(&environment.competition)?,usize::from(human_home))).transpose()?;
    let manager=crate::match_motivation::Context::from_save(session,teams,seeds.tour,&environment.competition,&prepared_context.standings,cup)?;
    let (mut snapshot,global,mut ai)=KickoffSeeds {action_seed:seeds.action_seed,campaign_seed:seeds.global_seed}.initialize()?;
    if !human_home {snapshot.human.swap(0,1);ai.teams.swap(0,1);}
    snapshot.warnings.push("Managed virtual fixture: active profile account and native domestic manager callbacks; campaign/presentation startup remains outside the seed contract".into());
    if context.league.is_some() {snapshot.warnings.push("Virtual league opener: saved division membership and zero played results; no campaign league or schedule was changed".into());}
    let mut state=prepare_context_oriented(session,teams,&snapshot,&global,strategy,Some(&settings),Some(context),
        Some((seeds.tour,&prepared_context)),Some((manager,kickoff)),human_home)?;
    state.native_ai_snapshot=Some(ai);Ok(state)
}
fn opponent_fixture_context(session:&Session,teams:[u32;2],seeds:OpponentPreparationSeeds,
    context:&crate::simulation_context::MatchContext,human_home:bool)->Result<crate::preparation_context::SavedContext> {
    // Validate contradictory league/cup facts before deriving any match data.
    let environment=context.resolve(&session.save,teams[usize::from(!human_home)])?;
    if environment.cup.is_some() {return crate::preparation_context::from_save_nonleague(&session.save,teams);}
    let opener=context.league==Some(crate::simulation_context::LeagueFixture::SeasonStart);
    if opener && seeds.tour!=0 {return Err("A virtual league opener requires season round zero".into());}
    crate::preparation_context::from_save_for_fixture(&session.save,teams,opener)
}

/// Campaign Opponent-screen data already passed simulation.setup_opponent.
/// Preserve those squads/energy/placements: native fixture selection performed
/// recovery and formation setup before the UI displayed this capture. Only
/// match initialization and the optional manager boundaries remain here.
/// Global seed starts before kickoff talks; it does not repeat NPC preparation.
pub fn prepare_observed_seeded_match(
    session:&Session,teams:[u32;2],seeds:OpponentPreparationSeeds,
    context:&crate::simulation_context::MatchContext,manager_decisions:bool,
)->Result<State> {
    prepare_observed_oriented_seeded_match(session,teams,seeds,context,manager_decisions,true)
}
/// Teams and manager accounts use logical human/opponent order. Loading,
/// medical context, manager effects and kickoff use native home/away order.
pub fn prepare_observed_oriented_seeded_match(
    session:&Session,teams:[u32;2],seeds:OpponentPreparationSeeds,
    context:&crate::simulation_context::MatchContext,manager_decisions:bool,human_home:bool,
)->Result<State> {
    if context.league.is_some() {return Err("Captured planning already belongs to the saved season; use the save planner to create a virtual season opener".into());}
    let settings=campaign_settings(session)?;
    let manager=if manager_decisions {
        let facts=opponent_fixture_context(session,teams,seeds,context,human_home)?;
        let environment=context.resolve(&session.save,teams[usize::from(!human_home)])?;
        let cup=environment.cup.as_ref().map(|c|c.manager_facts_for(crate::cup_fixture::family(&environment.competition)?,usize::from(human_home))).transpose()?;
        let mut manager=crate::match_motivation::Context::from_save(session,teams,seeds.tour,
            &environment.competition,&facts.standings,cup)?;
        manager.preserve_captured_kickoff(session,teams[0])?;
        Some((manager,None))
    }else{None};
    let (mut snapshot,global,mut ai)=KickoffSeeds{action_seed:seeds.action_seed,campaign_seed:seeds.global_seed}.initialize()?;
    if !human_home {snapshot.human.swap(0,1);ai.teams.swap(0,1);}
    snapshot.warnings.push("Captured planning squads: opponent preparation is already complete; explicit virtual global RNG starts before kickoff manager decisions".into());
    let mut state=prepare_context_oriented(session,teams,&snapshot,&global,Preparation::Saved,
        Some(&settings),Some(context),None,manager,human_home)?;
    state.native_ai_snapshot=Some(ai);Ok(state)
}

/// Initialize already-prepared squads with explicit source-resolved streams.
/// Ordinary one-human matches only. Kickoff talks need their separately ordered
/// selection/payment/effect callbacks; they must not be silently replayed here.
/// No UI/RNG freshness or native-source certificate is implied by this API.
pub fn prepare_observed_initialized_match(session:&Session,teams:[u32;2],
    streams:&InitializedKickoff,context:&crate::simulation_context::MatchContext)->Result<State> {
    validate_initialized_planning(session,teams,context,false)?;
    let settings=campaign_settings(session)?;
    let mut state=prepare_context_oriented(session,teams,&streams.draws,&streams.campaign,
        Preparation::Saved,Some(&settings),Some(context),None,None,streams.human_home)?;
    if state.contact_context.campaign_generator!=streams.campaign {
        return Err("Initialized no-talk field population consumed unresolved campaign rolls".into());
    }
    state.native_ai_snapshot=Some(streams.ai.clone());Ok(state)
}
fn validate_initialized_planning(session:&Session,teams:[u32;2],
    context:&crate::simulation_context::MatchContext,allow_talks:bool)->Result<()> {
    if context.league.is_some() {return Err("Initialized planning squads cannot repeat season-start preparation".into());}
    let config=session_value(session,*session.save.roots.get("config").ok_or("Missing campaign config")?,0)?;
    if config.member("hotseat").is_some_and(Value::truthy) {return Err("Initialized field streams require one human controller".into());}
    for team in teams {
        if allow_talks {continue;}
        if let Ok(id)=session.save.field(team,"motivation") {
            if session_value(session,id,0)?.truthy() {return Err("Initialized kickoff talks require source-ordered manager effects".into());}
        }
    }
    Ok(())
}

/// Global settings copied by native setup_campaign. Competition-specific
/// weather, quotas and medical initialization are supplied by MatchContext.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CampaignSettings {
    pub action_duration: f32,
    pub giftedness: f32,
    pub low_random: u8,
    pub even_rng: bool,
    #[serde(default)]
    pub easy_start: bool,
    #[serde(default)]
    pub difficult_start: bool,
    #[serde(default)]
    pub limited_formation: bool,
}
impl CampaignSettings {
    pub(crate) fn resolve(config: &Value) -> Result<Self> {
        if !matches!(config, Value::Object(_) | Value::Table(_)) {
            return Err("Invalid campaign configuration table".into());
        }
        let defaults: serde_json::Value = serde_json::from_str(include_str!("../data/campaign-match-settings.json"))
            .map_err(|e| e.to_string())?;
        let number = |key: &str| -> Result<f32> {
            config.member(key).map(Value::number).unwrap_or_else(|| {
                defaults["defaults"][key].as_f64().map(|v| v as f32)
                    .ok_or_else(|| format!("Missing native campaign setting {key}"))
            })
        };
        let duration = number("action_duration")?;
        let giftedness = number("giftedness")?;
        let low_random = number("low_random")?;
        let even_rng = number("even_rng")?;
        let flag = |key: &str| -> Result<bool> {
            let value=number(key)?;
            if !matches!(value,0.|1.) {return Err(format!("Invalid native campaign flag {key}"));}
            Ok(value!=0.)
        };
        if !duration.is_finite() || duration <= 0.
            || !giftedness.is_finite() || !(1. ..=5.).contains(&giftedness)
            || !low_random.is_finite() || !(0. ..=3.).contains(&low_random) || low_random.fract() != 0.
            || !matches!(even_rng, 0. | 1.) {
            return Err("Invalid native campaign match settings".into());
        }
        Ok(Self { action_duration: duration / 60., giftedness,
            low_random: low_random as u8, even_rng: even_rng != 0.,
            easy_start:flag("easy_start")?, difficult_start:flag("difficult_start")?,
            limited_formation:flag("limited_formation")? })
    }
}

/// Apply the native config-default merge only to the settings used here.
/// Generator words, cursor and duel history come from the explicit checkpoint.
pub fn campaign_settings(session: &Session) -> Result<CampaignSettings> {
    let id = *session.save.roots.get("config").ok_or("Missing campaign configuration")?;
    CampaignSettings::resolve(&session_value(session, id, 0)?)
}

pub fn prepare_with_campaign_settings(
    session: &Session, teams: [u32; 2], snapshot: &Snapshot,
    campaign_generator: &crate::draw_forecast::Generator, strategy: Preparation,
) -> Result<State> {
    prepare_match(session,teams,snapshot,campaign_generator,strategy,&Default::default())
}

pub fn prepare_match(
    session: &Session, teams: [u32; 2], snapshot: &Snapshot,
    campaign_generator: &crate::draw_forecast::Generator, strategy: Preparation,
    context: &crate::simulation_context::MatchContext,
) -> Result<State> {
    let settings = campaign_settings(session)?;
    prepare_context(session, teams, snapshot, campaign_generator, strategy, Some(&settings),Some(context),None,None)
}

/// All simulated club records, including foreign leagues; profile snapshots
/// without native squad order are excluded. Record IDs are save-local identities.
pub fn clubs(session: &Session) -> Result<Vec<Club>> {
    let s = &session.save;
    let mut clubs = vec![];
    for (id, r) in s.records.iter().enumerate() {
        if let format::Value::Map(_, keys) = &r.value {
            if ["name", "list", "country", "order"]
                .iter()
                .all(|k| keys.iter().any(|x| x == k))
            {
                let id = id as u32;
                let format::Value::Map(players, _) = s.value(s.field(id, "list")?)? else {
                    continue;
                };
                if players.is_empty() {
                    continue;
                }
                clubs.push(Club {
                    id,
                    name: s.string(s.field(id, "name")?)?,
                    country: s.string(s.field(id, "country")?)?,
                    players: players.len(),
                });
            }
        }
    }
    Ok(clubs)
}

fn packed(s: &Save, schema: u32, bytes: &[u8]) -> Result<Value> {
    let layout = s
        .schemas
        .get(schema as usize)
        .ok_or("Missing packed roster schema")?;
    let mut r = format::Reader { b: bytes, p: 0 };
    let mut flags = 0u8;
    let mut fields = vec![];
    for key in &layout.keys {
        if flags & 1 != 0 {
            flags >>= 1;
            continue;
        }
        flags >>= 1;
        let tag = r.byte()?;
        let value = match tag {
            15 => {
                flags = r.byte()?;
                continue;
            }
            0 => Value::Null,
            1 => Value::Number(f32::from_bits(r.u()?) as f64),
            30 => {
                let p = r.take(2)?;
                Value::Number(i16::from_le_bytes(bytes[p].try_into().unwrap()) as f64)
            }
            31..=255 => Value::Number(tag as f64 - 143.),
            4 | 20 | 21 => {
                let n = if tag == 4 {
                    r.u()? as usize
                } else if tag == 20 {
                    0
                } else {
                    r.byte()? as usize + 1
                };
                let p = r.take(n.checked_mul(4).ok_or("Packed vector overflow")?)?;
                Value::Vector(
                    bytes[p]
                        .chunks_exact(4)
                        .map(|v| f32::from_le_bytes(v.try_into().unwrap()))
                        .collect(),
                )
            }
            22 | 23 => {
                let n = if tag == 22 {
                    r.u()? as usize
                } else {
                    r.byte()? as usize + 1
                };
                let start = r.p;
                let mut bit = 0usize;
                let mut read = |count: usize| -> Result<u32> {
                    if start * 8 + bit + count > bytes.len() * 8 {
                        return Err("Truncated packed simulation vector".into());
                    }
                    let mut value = 0;
                    for i in 0..count {
                        value |=
                            (((bytes[start + (bit + i) / 8] >> ((bit + i) % 8)) & 1) as u32) << i;
                    }
                    bit += count;
                    Ok(value)
                };
                if n > 4096 {
                    return Err("Packed simulation vector limit".into());
                }
                let mut values = vec![];
                for _ in 0..n {
                    let v = if read(1)? == 0 {
                        0.
                    } else if read(1)? == 0 {
                        read(8)? as u8 as i8 as f32
                    } else if read(1)? == 0 {
                        read(16)? as u16 as i16 as f32
                    } else {
                        f32::from_bits(read(32)?)
                    };
                    values.push(v);
                }
                r.take(bit.div_ceil(8))?;
                Value::Vector(values)
            }
            2 | 16 | 17 => {
                let n = if tag == 2 {
                    r.u()? as usize
                } else if tag == 16 {
                    0
                } else {
                    r.byte()? as usize + 1
                };
                let p = r.take(n)?;
                Value::Text(String::from_utf8(bytes[p].to_vec()).map_err(|e| e.to_string())?)
            }
            _ => {
                return Err(format!(
                    "Unsupported packed simulation field {key} token {tag}"
                ))
            }
        };
        fields.push((key.clone(), value));
    }
    if r.p != bytes.len() {
        return Err("Unconsumed packed simulation fields".into());
    }
    Ok(Value::Object(fields))
}
fn packed_array(s:&Save,schema:u32,bytes:&[u8])->Result<Value> {
    let mut r=format::Reader{b:bytes,p:0};let count=r.compact()?;
    if count>bytes.len() {return Err("Invalid packed simulation row count".into());}
    let mut rows=Vec::with_capacity(count);
    for _ in 0..count {
        let span=r.cb()?;rows.push((String::new(),packed(s,schema,&bytes[span])?));
    }
    if r.p!=bytes.len() {return Err("Unconsumed packed simulation rows".into());}
    Ok(Value::Object(rows))
}
pub(crate) fn value(s: &Save, id: u32, depth: usize) -> Result<Value> {
    if depth > 16 {
        return Err("Simulation object nesting limit".into());
    }
    let id = s.follow(id)?;
    Ok(match s.value(id)? {
        format::Value::Empty => Value::Null,
        format::Value::Number(n) => Value::Number(*n as f64),
        format::Value::Bytes(2 | 3, _) => Value::Text(s.string(id)?),
        format::Value::Bytes(4, _) | format::Value::Sparse(_, _) => Value::Vector(s.vector(id)?),
        format::Value::Map(ids, keys) => Value::Object(
            ids.iter()
                .zip(keys)
                .map(|(id, key)| Ok((key.clone(), value(s, *id, depth + 1)?)))
                .collect::<Result<_>>()?,
        ),
        format::Value::Packed(schema, span) => {
            if s.bytes[s.records[id as usize].span.start]==8 {packed_array(s,*schema,&s.bytes[span.clone()])?}
            else {packed(s, *schema, &s.bytes[span.clone()])?}
        },
        _ => return Err(format!("Unsupported simulation save record {id}")),
    })
}

/// Decode captured table provenance before any initialization or mutation.
/// Ordinary saves keep the existing fast path; table identity is never guessed
/// from field names, and ordinary captured objects remain ordinary objects.
pub(crate) fn session_value(session:&Session,id:u32,depth:usize)->Result<Value> {
    if depth>16 {return Err("Simulation object nesting limit".into());}
    let s=&session.save;let id=s.follow(id)?;
    if session.native_tables.is_empty() {return value(s,id,depth);}
    if let format::Value::Map(ids,keys)=s.value(id)? {
        let rows=ids.iter().zip(keys).map(|(id,key)|Ok((key.clone(),session_value(session,*id,depth+1)?)))
            .collect::<Result<Vec<_>>>()?;
        Ok(if session.native_tables.contains(&id) {Value::Table(rows)}else{Value::Object(rows)})
    }else{value(s,id,depth)}
}
fn result_stat_template()->&'static Value {
    #[derive(Deserialize)]
    struct Definition {template:Value}
    static DATA:std::sync::OnceLock<Definition>=std::sync::OnceLock::new();
    &DATA.get_or_init(||serde_json::from_str(include_str!("../data/match-result-statistics.json"))
        .expect("Audited native match-stat schema")).template
}
fn penalty_history_template()->&'static Value {
    #[derive(Deserialize)]
    struct Definition {template:Value}
    static DATA:std::sync::OnceLock<Definition>=std::sync::OnceLock::new();
    &DATA.get_or_init(||serde_json::from_str(include_str!("../data/penalty-history.json"))
        .expect("Audited native penalty-history schema")).template
}
/// Native campaign history belongs to the campaign's actual player club.
/// Callers without campaign scoring must leave this history unbound. Club
/// arguments are save record IDs, not league-local numeric club identities.
pub fn campaign_penalty_statistics(session:&Session,club:u32)->Result<Option<Value>> {
    let s=&session.save;
    if s.follow(club)?!=s.follow(session.team)? {return Ok(None);}
    let Some(&campaign)=s.roots.get("campaign") else{return Ok(None);};
    let Ok(record)=s.field(campaign,"penalti_stat") else{return Ok(None);};
    let record=s.follow(record)?;let decoded=session_value(session,record,0)?;
    if matches!(decoded,Value::Null) {return Ok(None);}
    let result=if let format::Value::Packed(schema,_)=s.value(record)? {
        let keys=&s.schemas.get(*schema as usize).ok_or("Missing penalty-history schema")?.keys;
        let Value::Table(defaults)=penalty_history_template() else{unreachable!()};
        if keys.iter().ne(defaults.iter().map(|(k,_)|k)) {return Err("Unknown saved penalty-history schema".into());}
        let Value::Object(rows)=decoded else{return Err("Invalid packed penalty history".into());};
        let mut result=penalty_history_template().clone();
        for (key,value) in rows {result.put(&key,value)?;}
        result
    }else{decoded};
    let fields=match &result {Value::Object(v)|Value::Table(v)=>v,_=>return Err("Invalid campaign penalty history".into())};
    for (key,value) in fields {
        if penalty_history_template().member(key).is_some() && !matches!(value,Value::Null)
            && !matches!(value,Value::Vector(v) if v.len()==6 && v.iter().all(|n|n.is_finite() && *n>=0.)) {
            return Err("Invalid saved penalty-history counters".into());
        }
    }
    Ok(Some(result))
}
fn roster(session: &Session, club: &Club) -> Result<roster::Capture> {
    let s = &session.save;
    let format::Value::Map(ids, _) = s.value(s.field(club.id, "list")?)? else {
        return Err("Invalid club roster".into());
    };
    let mut players = vec![];
    for id in ids {
        let id = s.follow(*id)?;
        let format::Value::Map(ids,keys)=s.value(id)? else {
            return Err("Invalid saved campaign player".into());
        };
        // Use the same campaign projection as live capture. Keep source order,
        // development defaults and nonnumeric fields instead of rebuilding a
        // partial player. Loan ownership is a cyclic club graph, not match data.
        let mut p=crate::field_player::capture_campaign_player_fields(
            keys.iter().cloned().zip(ids.iter().copied()).collect(),
            |id|session_value(session,id,0))?;
        if p.member("nation").is_none() {
            p.put("nation", Value::Text(club.country.clone()))?;
        }
        players.push(p);
    }
    let names = players
        .iter()
        .map(|p| {
            p.required("name")?
                .text()
                .map(|s| Some(s.to_string()))
                .ok_or("Missing simulation player name".into())
        })
        .collect::<Result<Vec<_>>>()?;
    let mut team_fields = vec![];
    let format::Value::Map(ids,keys)=s.value(s.follow(club.id)?)? else{return Err("Invalid saved club".into());};
    for (id,key) in ids.iter().zip(keys) {
        if [
        "name",
        "country",
        "id",
        "order",
        "ai_favorites",
        "trainers",
        "native",
        "aspiration",
        "rdays",
        "formation_backup",
        "config_difficult_start",
        "last_match",
        "number12",
        "check_squad",
        "national_power",
        "trophy",
        "trauma_age",
        "config_ironman",
        "config_instant_energy",
        "national_team",
    ].contains(&key.as_str()) {
            team_fields.push((key.clone(), session_value(session, *id, 0)?));
        }
    }
    Ok(roster::Capture {
        human: true,
        profile: false,
        local: true,
        automatic: false,
        top_club: false,
        limited_formation: Some(false),
        score: 0.,
        match_id: Some("amateur".into()),
        team_fields,
        players,
        replacement: Value::Object(vec![
            ("change_left".into(), Value::Number(3.)),
            ("link".into(), Value::Vector(vec![])),
            ("backup".into(), Value::Object(vec![])),
            ("loaded".into(), Value::Number(0.)),
            ("required".into(), Value::Number(0.)),
        ]),
        active: vec![],
        changed: vec![],
        disabled: vec![],
        statistics: Some(roster::Statistics {
            // setup_team_finish creates an empty typed array. Native indexed
            // access materializes template rows only as statistics are used.
            players: vec![],
            template: result_stat_template().clone(),
            trace: Value::Object(vec![]),
        }),
        nationality: Some(roster::NationalityRules {
            minimum_native: None,
            formation_enabled: Some(false),
        }),
        formation_context: Some(roster::FormationContext {
            global_hard: false,
            repair_hard: false,
            nation_universal: false,
            nation_intercept: false,
        }),
        reload: Some(roster::ReloadState {
            next_link_id: 0,
            ball_slot: -1,
            first_kicker_slot: 0,
            license_game: false,
            anger_rate: 50.,
            motivation: None,
            // The stock nation_skill_def import is an empty schema namespace,
            // not a freely mutable object. Live match captures retain the same
            // table identity (including any separately captured definitions).
            nation_definitions: Value::Table(vec![]),
            display_names: Some(names),
        }),
    })
}

/// Exhibition rules: saved player abilities/energy/availability, normal weather,
/// three substitutions, no domestic quota or campaign rewards. Side zero has
/// complete knowledge of side one's saved squad and formation before kickoff.
pub fn prepare(
    session: &Session,
    teams: [u32; 2],
    snapshot: &Snapshot,
    campaign_generator: &crate::draw_forecast::Generator,
    adapt_home: bool,
) -> Result<State> {
    prepare_with_strategy(
        session,
        teams,
        snapshot,
        campaign_generator,
        if adapt_home {
            Preparation::OpponentAware
        } else {
            Preparation::Saved
        },
    )
}
pub fn prepare_with_strategy(
    session: &Session,
    teams: [u32; 2],
    snapshot: &Snapshot,
    campaign_generator: &crate::draw_forecast::Generator,
    strategy: Preparation,
) -> Result<State> {
    prepare_context(session, teams, snapshot, campaign_generator, strategy, None,None,None,None)
}
fn prepare_context(
    session: &Session, teams: [u32; 2], snapshot: &Snapshot,
    campaign_generator: &crate::draw_forecast::Generator, strategy: Preparation,
    settings: Option<&CampaignSettings>,
    match_context: Option<&crate::simulation_context::MatchContext>,
    native_preparation:Option<(u32,&crate::preparation_context::SavedContext)>,
    manager:Option<(crate::match_motivation::Context,Option<crate::manager_motivation::Kind>)>,
) -> Result<State> {
    prepare_context_oriented(session,teams,snapshot,campaign_generator,strategy,settings,match_context,native_preparation,manager,true)
}
fn prepare_context_oriented(
    session: &Session, teams: [u32; 2], snapshot: &Snapshot,
    campaign_generator: &crate::draw_forecast::Generator, strategy: Preparation,
    settings: Option<&CampaignSettings>,
    match_context: Option<&crate::simulation_context::MatchContext>,
    native_preparation:Option<(u32,&crate::preparation_context::SavedContext)>,
    manager:Option<(crate::match_motivation::Context,Option<crate::manager_motivation::Kind>)>,
    human_home:bool,
) -> Result<State> {
    prepare_context_oriented_inner(session,teams,snapshot,campaign_generator,strategy,settings,
        match_context,native_preparation,manager,human_home,None)
}
fn prepare_context_oriented_inner(
    session:&Session,teams:[u32;2],snapshot:&Snapshot,
    campaign_generator:&crate::draw_forecast::Generator,strategy:Preparation,
    settings:Option<&CampaignSettings>,match_context:Option<&crate::simulation_context::MatchContext>,
    native_preparation:Option<(u32,&crate::preparation_context::SavedContext)>,
    manager:Option<(crate::match_motivation::Context,Option<crate::manager_motivation::Kind>)>,
    human_home:bool,unpaid_account:Option<crate::manager_account::Account>,
)->Result<State> {
    if match_context.is_some_and(|c|c.league.is_some()) && native_preparation.is_none() {
        return Err("A virtual league opener requires opponent preparation seeds".into());
    }
    if session.save.version < 15 {
        return Err(
            "Legacy base-game player rules require migration before full-match simulation".into(),
        );
    }
    if teams[0] == teams[1] {
        return Err("Choose two different clubs".into());
    }
    snapshot.validate()?;
    campaign_generator.validate()?;
    let mut campaign_generator=campaign_generator.clone();
    let (mut manager_context,kickoff)=match manager {Some((manager,kickoff))=>(Some(manager),kickoff),None=>(None,None)};
    let catalog = clubs(session)?;
    let mut rosters = teams
        .iter()
        .map(|id| {
            roster(
                session,
                catalog
                    .iter()
                    .find(|c| c.id == *id)
                    .ok_or("Club is not in the save's simulated leagues")?,
            )
        })
        .collect::<Result<Vec<_>>>()?;
    let environment=match_context.map(|context|context.resolve(&session.save,teams[usize::from(!human_home)])).transpose()?;
    if let Some(environment)=&environment {
        let home_country=rosters[usize::from(!human_home)].team_fields.iter().find(|(k,_)|k=="country")
            .and_then(|(_,v)|v.text()).ok_or("Missing home country")?.to_string();
        for roster in &mut rosters {
            roster.nationality=Some(crate::simulation_context::nationality(&session.save,roster,&home_country,&environment.competition)?);
        }
    }
    // setup_campaign caches qualification before the human edits formation.
    for (side, roster) in rosters.iter_mut().enumerate() {
        roster.human = side == 0;
        roster.automatic = side != 0;
        if let Some(environment)=&environment {
            // field_changes.initReplacement uses param.changes.num. The
            // context-free historical exhibition retains its separate quota.
            roster.replacement.put("change_left",Value::Number(environment.time.substitutions as f64))?;
            roster.profile=side==0;
            roster.match_id=Some(environment.competition.clone());
            roster.reload.as_mut().ok_or("Missing native reload context")?.anger_rate =
                crate::sporting_anger::rate(true, &environment.competition, (side == 0)==human_home)?;
            let settings=settings.ok_or("Campaign match context requires campaign settings")?;
            roster.limited_formation=Some(settings.limited_formation);
            let formation=roster.formation_context.as_mut().ok_or("Missing native formation context")?;
            formation.global_hard=settings.difficult_start;
            formation.repair_hard=settings.difficult_start;
        }
        let field = |key: &str| roster.team_fields.iter().find(|(k, _)| k == key).map(|(_, v)| v);
        let national = field("national_power").map(|v| {
            if matches!(v, Value::Null) { Ok(0.) } else { v.number() }
        }).transpose()?;
        let power = crate::formation_qualification::team_power(Some(&roster.players), national,
            native_preparation.is_some() && settings.is_some_and(|s|s.difficult_start))?;
        roster.top_club = crate::formation_qualification::is_top_club(power, field("trophy").is_some_and(Value::truthy));
    }
    if let Some((tour,context))=native_preparation {
        let (human,ai)=rosters.split_at_mut(1);
        if environment.as_ref().is_some_and(|e|e.cup.is_some()) {
            crate::opponent_preparation::prepare_cup(&mut ai[0],&human[0],tour,context,&mut campaign_generator,&mut vec![])?;
        }else{
            crate::opponent_preparation::prepare(&mut ai[0],&human[0],tour,context,&mut campaign_generator,&mut vec![])?;
        }
    }
    let mut snapshot = snapshot.clone();
    if let Some(settings) = settings {
        snapshot.low_random = settings.low_random;
        snapshot.balanced = settings.even_rng;
    }
    let giftedness = settings.map_or(3., |s| s.giftedness);
    let weather=environment.as_ref().map_or("normal",|e|e.weather);
    // Match control and RNG's native human-team flags are distinct. Keep the
    // provided flags: they affect reduced-random rolls, not planner access.
    if !matches!(strategy, Preparation::Saved) {
        let opponent = rosters[1].clone();
        let own = &mut rosters[0];
        // Include the entire available squad in pre-match selection; native
        // match repair normally restricts itself to already selected players.
        for p in &mut own.players {
            p.put("placement", Value::Vector(vec![3., 5.]))?;
        }
        // Planner trials do not consume the live match RNG. This is a lineup
        // for manual application, not execution of the game's auto-setup button.
        let mut planning_rng = snapshot.generator.clone();
        let selected = crate::formation_repair::repair(
            own,
            Some(&opponent),
            roster::FormationRepair {
                use_top: matches!(strategy, Preparation::OpponentAware),
                sticky: false,
                threshold: None,
            },
            None,
            None,
            &mut planning_rng,
            &mut vec![],
        )?;
        for (id, p) in own.players.iter_mut().enumerate() {
            if !selected.selected_campaign_ids.contains(&id) {
                p.put("placement", Value::Vector(vec![0., -1.]))?;
            }
        }
        own.update_order()?;
    }
    // Native backup_data establishes these once per new match. Retain them
    // in the pristine preparation base so candidate regeneration cannot reset
    // the baseline of an existing kickoff/checkpoint.
    for roster in &mut rosters {crate::startup_backup::install_card_backups(roster)?;}
    let sides=if human_home {[0,1]}else{[1,0]};
    if !human_home {rosters.swap(0,1);}
    let scene = crate::play_calculator::Scene {
        players: vec![],
        actor: 1,
        ball: 1,
        target: [6, 3],
        action: "pass".into(),
        rng: if settings.is_some() {
            match snapshot.low_random { 1 => "reduced", 3 => "reduced_plus", _ => "normal" }
        } else { "normal" }.into(),
        weather: weather.into(),
        genius_factor: giftedness as f64,
        receiver: None,
    };
    let game_teams=if environment.is_some() {
        [crate::simulation_context::medical_team(&rosters[0])?,crate::simulation_context::medical_team(&rosters[1])?]
    } else {Default::default()};
    let penalty_statistics=if environment.is_some() {
        [campaign_penalty_statistics(session,teams[sides[0] as usize])?,
         campaign_penalty_statistics(session,teams[sides[1] as usize])?]
    }else{[None,None]};
    let restarts: Vec<_> = rosters
        .into_iter()
        .enumerate().map(|(side,r)| {
            let kickoff = r.reload.as_ref().unwrap().first_kicker_slot as u8;
            crate::discipline::Restart {
                roster: Some(r),
                support: Some(Default::default()),
                pressing: Some(vec![]),
                corner_cover: Some(vec![]),
                // create_team initializes every counter, including zero-valued
                // ones not yet touched by setup_team_finish or a match action.
                // Use the live reader's projection order for these eight fields.
                field_counters: Some(Value::Object([
                    "kick_count","corner_count","strong_kick_count","bonus_kick",
                    "own_ball_count","capture_count","save_count","violation_count",
                ].into_iter().map(|k|(k.into(),Value::Number(0.))).collect())),
                penalty_statistics_known: true,
                penalty_statistics: penalty_statistics[side].clone(),
                setup: Some(crate::arrangements::Setup {
                    kickoff_slot: kickoff,
                    initial_team: 0,
                }),
                trick_used: Some(0),
                capture_gk_used: Some(false),
                ball_slot: -1,
                ..Default::default()
            }
        })
        .collect();
    let c = crate::discipline::Captured {
        use_wait: Some(environment.as_ref().is_some_and(|e|e.rules.use_wait)),
        penalty_manager_dispatch: {
            let policy: serde_json::Value = serde_json::from_str(include_str!("../data/manager-dispatch.json")).map_err(|e| e.to_string())?;
            Some(crate::manager_policy::for_hash(policy["archive_sha256"].as_str().ok_or("Missing audited manager archive hash")?)
                .ok_or("Unknown audited penalty manager dispatch")?)
        },
        manual_changes_allowed: Some(true),
        turn_state: Some(crate::discipline::TurnState {
            duration_base: 0.,
            max_duration: environment.as_ref().map_or(45.,|e|e.time.half_duration),
            duration_extra: 0.,
            duration_extra_locked: false,
            period: 1,
            actions_per_turn: environment.as_ref().map_or(3,|e|e.time.actions_per_turn),
            ball_age: 0,
            skip: [false; 2],
            extra_points: [0; 2],
            restart_active: false,
            terminated: false,
        }),
        campaign_generator: campaign_generator.clone(),
        game: crate::discipline::Context {
            gain_class_exp: Some(environment.as_ref().map_or(2.,|e|e.rules.gain_class_exp)),
            action_duration: settings.map_or(2., |s| s.action_duration),
            teams: game_teams,
            injuries_enabled: environment.as_ref().is_none_or(|e|e.rules.injuries_enabled),
            easy_start: environment.is_some() && settings.is_some_and(|s|s.easy_start),
            difficult_start: environment.is_some() && settings.is_some_and(|s|s.difficult_start),
            ..Default::default()
        },
        players: Default::default(),
        restarts: restarts.try_into().map_err(|_| "Invalid team count")?,
        ball_hand: false,
        ball_head: false,
        ball_reflect: None,
        ball_position: [5, 3],
        walls: Default::default(),
        wall_members: Default::default(),
    };
    let base=State {
        scene,draw_snapshot:snapshot,contact_context:c,zero_time_passes:0,
        manager_motivation:None,sides,native_ai_snapshot:None,
        cup:environment.as_ref().and_then(|e|e.cup.as_ref().map(|fixture|crate::cup_fixture::StateContext {
            competition:e.competition.clone(),fixture:fixture.clone(),setup_clubs:sides,shootout:None,
        })),
    };
    if let Some(manager)=&mut manager_context {
        let selected_ai=if manager.boundaries.is_empty() {None}else{
            if !manager.native_field_projection || manager.boundaries.len()!=1
                || !manager.boundaries[0].effects.is_empty() || unpaid_account.is_none() {
                return Err("Missing pristine account for source-selected preparation".into());
            }
            Some(manager.boundaries[0].clone())
        };
        let kickoff=if selected_ai.is_some() {manager.account.selected[0].map(|m|m.id)}
            else{manager.captured_kickoff.map(|m|m.id).or(kickoff)};
        manager.preparation=Some(std::sync::Arc::new(crate::match_motivation::Preparation {
            startup_tail:None,
            base:Box::new(base.clone()),account:unpaid_account.unwrap_or_else(||manager.account.clone()),
            ai_eligible:manager.ai_eligible,ai_team:manager.ai_team.clone(),league:manager.league.clone(),cup:manager.cup.clone(),kickoff,
            selected_ai,captured_kickoff:manager.captured_kickoff,
        }));
    }
    initialize_kickoff(base,manager_context,kickoff)
}

/// The same fresh initialization is used by save preparation and candidate
/// deployment. The base has no field records, grants, payments or arrangement.
pub(crate) fn initialize_kickoff(mut state:State,mut manager:Option<crate::match_motivation::Context>,
    kickoff:Option<crate::manager_motivation::Kind>)->Result<State> {
    if state.manager_motivation.is_some() || !state.scene.players.is_empty()
        || !state.contact_context.players.is_empty() || !matches!(state.sides,[0,1]|[1,0]) {
        return Err("Fresh kickoff requires an uninitialized preparation base".into());
    }
    let c=&mut state.contact_context;
    let mut rosters=c.restarts.iter().map(|r|r.roster.clone().ok_or("Missing fresh kickoff squad".to_string()))
        .collect::<Result<Vec<_>>>()?;
    if let Some(manager)=&mut manager {
        if manager.boundaries.is_empty() {
            manager.prepare(&mut rosters,state.sides,1,kickoff,[0.,0.],&mut c.campaign_generator)?;
        }else{
            if kickoff.is_some() {return Err("Cannot replace an already selected kickoff talk".into());}
            manager.install_prepared(&mut rosters,state.sides,1,!manager.native_field_projection)?;
        }
    }
    for side in 0..2 {
        rosters[side].save_replacement_backup(0.)?;
        let cohort=crate::field_cohort::initialize(&mut rosters[side],crate::field_cohort::Options {
            side:side as u8,time:0.,other_score:0.,weather:&state.scene.weather,
            genius_factor:state.scene.genius_factor as f32,red_cards:0,
        })?;
        state.scene.players.extend(cohort.players);
        c.players.extend(cohort.contacts.into_iter().map(|p|(p.id,p)));
        c.restarts[side].setup.as_mut().ok_or("Missing fresh kickoff setup")?.kickoff_slot=
            u8::try_from(rosters[side].reload.as_ref().ok_or("Missing fresh kickoff reload")?.first_kicker_slot)
                .map_err(|_|"Invalid fresh kickoff slot")?;
        c.restarts[side].roster=Some(rosters[side].clone());
    }
    if let Some(manager)=&mut manager {manager.apply_prepared(&mut state.scene,c,state.sides,1)?;}
    let reset=crate::arrangements::reset(&mut state.scene,c,0)?;
    c.restarts[0].first_move=true;state.scene.ball=reset.ball;state.scene.actor=reset.ball;
    state.manager_motivation=manager;
    if let Some(tail)=state.manager_motivation.as_ref().and_then(|m|m.preparation.as_ref()).and_then(|p|p.startup_tail.clone()){
        crate::scheduled_startup::replay_tail(&tail,&mut state.contact_context.campaign_generator)?;
    }
    Ok(state)
}

#[cfg(test)]
mod settings_tests {
    use super::*;

    fn source_selected_preparation(away:bool)->State {
        use crate::match_motivation::Context;
        let state=if away {managed_away()}else{
            serde_json::from_str(include_str!("../../tests/fixtures/managed-virtual-preparation-kickoff.json")).unwrap()
        };
        let mut template=(**state.manager_motivation.as_ref().unwrap().preparation.as_ref().unwrap()).clone();
        let mut bench=0;
        for p in &mut template.base.contact_context.restarts[usize::from(away)].roster.as_mut().unwrap().players {
            if p.placement().unwrap()[1]<0. {
                p.put("placement",Value::Vector(vec![(bench%7) as f32,-1.])).unwrap();bench+=1;
            }
        }
        template.account.levels=[3;4];template.account.fame=vec![100];template.kickoff=None;
        let mut selected=Context{account:template.account.clone(),ai_eligible:template.ai_eligible,
            ai_team:template.ai_team.clone(),league:template.league.clone(),cup:template.cup.clone(),
            boundaries:vec![],captured_kickoff:None,native_field_projection:true,preparation:None};
        let mut global=template.base.contact_context.campaign_generator.clone();
        selected.select(1,None,[0.,0.],&mut global).unwrap();
        let seed=global.next()>>16;
        // A synthetic explicit callback boundary, not a scheduled UI forecast.
        for _ in 0..17 {global.next();}
        let streams=InitializedKickoff::from_action_seed(seed,global,!away).unwrap();
        template.base.draw_snapshot=streams.draws;
        template.base.contact_context.campaign_generator=streams.campaign;
        template.base.native_ai_snapshot=Some(streams.ai);
        template.ai_team=selected.ai_team;
        template.selected_ai=Some(selected.boundaries.remove(0));
        let template=std::sync::Arc::new(template);
        initialize_kickoff((*template.base).clone(),Some(template.manager(None).unwrap()),None).unwrap()
    }
    fn selected_strategy(state:&State,talk:Option<crate::manager_motivation::Kind>)->crate::simulation_adversarial::Strategy {
        crate::simulation_adversarial::Strategy{label:"Source-selected candidate".into(),
            policy:Default::default(),objectives:Default::default(),management:Default::default(),
            talks:Some(crate::simulation_adversarial::Talks{kickoff:talk,halftime:None}),
            lineup:Some(crate::simulation_search::current_lineup(state).unwrap()),edits:vec![]}
    }
    #[test]
    fn selected_preparation_serialized_equivalent_lineup_keeps_opponent_and_streams() {
        for away in [false,true] {
            let original=source_selected_preparation(away);
            let packet=crate::match_execution::Snapshot::capture(&original.contact_context).unwrap();
            let (mut state,packet):(State,crate::match_execution::Snapshot)=serde_json::from_str(
                &serde_json::to_string(&(original.clone(),packet)).unwrap()).unwrap();
            state.contact_context=packet.restore(&state.contact_context).unwrap();
            crate::preparation_advice::validate(&state).unwrap();
            let before=crate::match_checkpoint::state_digest(&state).unwrap();
            assert_eq!(before,crate::match_checkpoint::state_digest(&original).unwrap());
            let out=crate::simulation_search::deploy(&state,&selected_strategy(&state,None)).unwrap();
            assert_eq!(crate::match_checkpoint::state_digest(&out).unwrap(),before);
            assert_eq!(crate::match_checkpoint::state_digest(&state).unwrap(),before);
        }
    }
    #[test]
    fn selected_preparation_talks_rebuild_from_unpaid_unboosted_inputs() {
        use crate::manager_motivation::Kind;
        for away in [false,true] {
            let state=source_selected_preparation(away);
            let before=crate::match_checkpoint::state_digest(&state).unwrap();
            let ai=state.manager_motivation.as_ref().unwrap().boundaries[0].ai_draws.clone();
            for talk in [Kind::Yell,Kind::Inspire,Kind::Relax,Kind::Important] {
                let strategy=selected_strategy(&state,Some(talk));
                let first=crate::simulation_search::deploy(&state,&strategy).unwrap();
                let twice=crate::simulation_search::deploy(&first,&strategy).unwrap();
                assert_eq!(crate::match_checkpoint::state_digest(&first).unwrap(),crate::match_checkpoint::state_digest(&twice).unwrap());
                let m=first.manager_motivation.as_ref().unwrap();
                assert_eq!(m.boundaries[0].ai_draws,ai);
                assert_eq!(m.account.processed,[true,false]);
                assert!(m.account.fame[0]<100);
                let back=crate::simulation_search::deploy(&first,&selected_strategy(&state,None)).unwrap();
                assert_eq!(crate::match_checkpoint::state_digest(&back).unwrap(),before);
            }
            assert_eq!(crate::match_checkpoint::state_digest(&state).unwrap(),before);
        }
    }
    #[test]
    fn selected_preparation_can_add_a_defensive_position_without_reselecting_ai() {
        for away in [false,true] {
            let state=source_selected_preparation(away);
            let mut strategy=selected_strategy(&state,None);
            let lineup=strategy.lineup.as_mut().unwrap();
            let before=lineup.iter().filter(|p|p.placement[1]>0. && p.placement[1]<=3.).count();
            let midfielder=lineup.iter_mut().find(|p|p.placement==[0.,5.]).unwrap();
            midfielder.placement=[0.,3.];
            let out=crate::simulation_search::deploy(&state,&strategy).unwrap();
            let after=crate::simulation_search::current_lineup(&out).unwrap();
            assert_eq!(after.iter().filter(|p|p.placement[1]>0. && p.placement[1]<=3.).count(),before+1);
            assert_eq!(out.draw_snapshot.generator,state.draw_snapshot.generator);
            assert_eq!(out.contact_context.campaign_generator,state.contact_context.campaign_generator);
            assert!(serde_json::to_value(&out.native_ai_snapshot).unwrap()==serde_json::to_value(&state.native_ai_snapshot).unwrap());
            assert!(serde_json::to_value(&out.contact_context.restarts[usize::from(!away)]).unwrap()
                ==serde_json::to_value(&state.contact_context.restarts[usize::from(!away)]).unwrap());
            let own=usize::from(away);
            for (before,after) in state.contact_context.restarts[own].roster.as_ref().unwrap().players.iter()
                .zip(&out.contact_context.restarts[own].roster.as_ref().unwrap().players) {
                if before.placement().unwrap()[1]<0. {assert_eq!(before.placement().unwrap(),after.placement().unwrap());}
            }
        }
    }

    #[test]
    fn scheduled_candidate_rebuild_applies_presentation_after_manager_effects() {
        use crate::manager_motivation::Kind;
        let fixture:State=serde_json::from_str(include_str!("../../tests/fixtures/managed-virtual-preparation-kickoff.json")).unwrap();
        let original=fixture.manager_motivation.as_ref().unwrap().preparation.as_ref().unwrap();
        for talk in [None,Some(Kind::Inspire),Some(Kind::Important)] {
            let mut t=(**original).clone();t.account.levels=[3;4];t.account.fame=vec![100];
            let tail=crate::scheduled_startup::Tail{asset:"s01.summer".into(),cup_final:false,weather:crate::startup_weather::Input{
                country:"poland".into(),month:8,team:Value::Object(vec![]),modification:None,finals_override:false,default_only:false}};
            let mut t=std::sync::Arc::new(t);
            let mut reference=initialize_kickoff((*t.base).clone(),Some(t.manager(talk).unwrap()),talk).unwrap();
            crate::scheduled_startup::replay_tail(&tail,&mut reference.contact_context.campaign_generator).unwrap();
            std::sync::Arc::make_mut(&mut t).startup_tail=Some(tail);
            let actual=initialize_kickoff((*t.base).clone(),Some(t.manager(talk).unwrap()),talk).unwrap();
            assert_eq!(serde_json::to_value((&actual.scene,&actual.draw_snapshot,&actual.contact_context,&actual.native_ai_snapshot)).unwrap(),
                serde_json::to_value((&reference.scene,&reference.draw_snapshot,&reference.contact_context,&reference.native_ai_snapshot)).unwrap());
            assert_eq!(serde_json::to_value(&actual.manager_motivation.as_ref().unwrap().account).unwrap(),serde_json::to_value(&reference.manager_motivation.as_ref().unwrap().account).unwrap());
        }
    }

    #[test]
    fn selected_manager_load_matches_atomic_setup_without_second_payment_or_selection() {
        use crate::{match_motivation::Context,manager_motivation::Kind};
        let fixture:State=serde_json::from_str(include_str!("../../tests/fixtures/managed-virtual-preparation-kickoff.json")).unwrap();
        let t=fixture.manager_motivation.as_ref().unwrap().preparation.as_ref().unwrap();
        for away in [false,true] {
            for talk in [None,Some(Kind::Yell),Some(Kind::Inspire),Some(Kind::Relax),Some(Kind::Important)] {
                let mut base=(*t.base).clone();
                if away {
                    base.sides.swap(0,1);base.draw_snapshot.human.swap(0,1);
                    base.contact_context.restarts.swap(0,1);base.contact_context.game.teams.swap(0,1);
                }
                let mut account=t.account.clone();account.levels=[3;4];account.fame=vec![100];
                let original=Context{account,ai_eligible:t.ai_eligible,ai_team:t.ai_team.clone(),
                    league:t.league.clone(),cup:t.cup.clone(),boundaries:vec![],captured_kickoff:None,native_field_projection:false,preparation:None};
                let mut atomic=initialize_kickoff(base.clone(),Some(original.clone()),talk).unwrap();
                let mut selected=original;
                selected.native_field_projection=true;
                selected.select(1,talk,[0.,0.],&mut base.contact_context.campaign_generator).unwrap();
                let before=serde_json::to_value((&selected,&base.contact_context.campaign_generator)).unwrap();
                assert!(selected.select(1,talk,[0.,0.],&mut base.contact_context.campaign_generator).is_err());
                assert!(serde_json::to_value((&selected,&base.contact_context.campaign_generator)).unwrap()==before,
                    "Rejected repeated manager selection changed its account or RNG");
                let split=initialize_kickoff(base,Some(selected),None).unwrap();
                // The retained virtual fixture API adds campaign-only roster
                // metadata. The native capture schema exposes neither field;
                // reload and Context still retain their exact choices/profile.
                for r in &mut atomic.contact_context.restarts {
                    r.roster.as_mut().unwrap().team_fields.retain(|(k,_)|k!="ai_motivation" && k!="motivation");
                }
                atomic.manager_motivation.as_mut().unwrap().native_field_projection=true;
                assert!(serde_json::to_value(&split).unwrap()==serde_json::to_value(&atomic).unwrap(),
                    "Split manager setup differs after the native roster projection");
                split.manager_motivation.as_ref().unwrap().validate_checkpoint(1).unwrap();
                assert!(initialize_kickoff(split,None,None).is_err());
            }
        }
    }

    fn managed_away()->State {
        let home:State=serde_json::from_str(include_str!("../../tests/fixtures/managed-virtual-preparation-kickoff.json")).unwrap();
        let original=home.manager_motivation.as_ref().unwrap().preparation.as_ref().unwrap();
        let mut template=(**original).clone();let base=&mut template.base;
        base.sides.swap(0,1);base.draw_snapshot.human.swap(0,1);
        base.contact_context.restarts.swap(0,1);base.contact_context.game.teams.swap(0,1);
        for side in 0..2 {base.contact_context.restarts[side].roster.as_mut().unwrap().reload.as_mut().unwrap().anger_rate=
            crate::sporting_anger::rate(true,"premier",side==0).unwrap();}
        let mut ai=home.native_ai_snapshot.clone().unwrap();ai.teams.swap(0,1);base.native_ai_snapshot=Some(ai);
        let template=std::sync::Arc::new(template);
        let manager=crate::match_motivation::Context{account:template.account.clone(),ai_eligible:template.ai_eligible,
            ai_team:template.ai_team.clone(),league:template.league.clone(),cup:template.cup.clone(),boundaries:vec![],captured_kickoff:None,native_field_projection:false,preparation:Some(template.clone())};
        initialize_kickoff((*template.base).clone(),Some(manager),template.kickoff).unwrap()
    }
    #[test]
    fn regenerated_kickoff_preserves_existing_card_baselines_for_both_sides() {
        let fixture:State=serde_json::from_str(include_str!("../../tests/fixtures/managed-virtual-preparation-kickoff.json")).unwrap();
        let mut base=(*fixture.manager_motivation.as_ref().unwrap().preparation.as_ref().unwrap().base).clone();
        let card=roster::Value::Object(vec![("card1".into(),roster::Value::Vector(vec![2.;4]))]);
        let mut ids=[0;2];
        for side in 0..2 {
            let r=base.contact_context.restarts[side].roster.as_mut().unwrap();
            let id=r.players.iter().position(|p|p.placement().is_ok_and(|v|v[1]>=0.)).unwrap();ids[side]=id;
            r.players[id].put("card",card.clone()).unwrap();r.players[id].delete("card_backup").unwrap();
            crate::startup_backup::install_card_backups(r).unwrap();
            r.players[id].put("card",roster::Value::Object(vec![("card1".into(),roster::Value::Vector(vec![3.;4]))])).unwrap();
            assert!(roster::card_status(&r.players[id],r.match_id.as_deref().unwrap()).unwrap().current_yellow);
        }
        let state=initialize_kickoff(base,None,None).unwrap();
        for side in 0..2 {
            let r=state.contact_context.restarts[side].roster.as_ref().unwrap();
            let id=ids[side];assert_eq!(r.players[id].member("card_backup"),Some(&card));
            assert!(roster::card_status(&r.players[id],r.match_id.as_deref().unwrap()).unwrap().current_yellow);
            // Fresh field objects start at card zero. The campaign baseline
            // remains available to advisor card accounting after regeneration.
            assert_eq!(r.active.iter().find(|p|p.manage_id==id as u32).unwrap().card,0);
        }
    }
    #[test]
    fn managed_away_equivalent_lineup_preserves_native_opponent_and_three_generators() {
        let state=managed_away();let before=crate::match_checkpoint::state_digest(&state).unwrap();
        assert_eq!(crate::simulation_search::human_side(&state).unwrap(),1);
        assert!(state.native_ai_snapshot.as_ref().unwrap().teams[0].automatic);
        assert!(state.contact_context.restarts[0].first_move);
        assert!(!state.manager_motivation.as_ref().unwrap().boundaries[0].ai_draws.is_empty());
        let strategy=crate::simulation_adversarial::Strategy{label:"Equivalent managed away XI".into(),
            policy:Default::default(),objectives:Default::default(),management:Default::default(),talks:None,edits:vec![],
            lineup:Some(crate::simulation_search::current_lineup(&state).unwrap())};
        let out=crate::simulation_search::deploy(&state,&strategy).unwrap();
        assert_eq!(out.sides,[1,0]);
        assert_eq!(serde_json::to_value(&out.draw_snapshot).unwrap(),serde_json::to_value(&state.draw_snapshot).unwrap());
        assert_eq!(serde_json::to_value(&out.native_ai_snapshot).unwrap(),serde_json::to_value(&state.native_ai_snapshot).unwrap());
        assert_eq!(out.contact_context.campaign_generator,state.contact_context.campaign_generator);
        assert_eq!(serde_json::to_value(&out.contact_context.restarts[0]).unwrap(),serde_json::to_value(&state.contact_context.restarts[0]).unwrap());
        assert_eq!(crate::match_checkpoint::state_digest(&state).unwrap(),before);
    }
    #[test]
    fn managed_away_template_cannot_be_reassigned_to_another_controller() {
        let mut state=managed_away();
        let template=state.manager_motivation.as_mut().unwrap().preparation.as_mut().unwrap();
        std::sync::Arc::make_mut(template).base.sides=[0,1];
        assert!(crate::preparation_advice::validate(&state).is_err());
    }

    #[test]
    fn packed_row_arrays_keep_row_boundaries_and_reject_truncated_frames() {
        let bytes=vec![8,2,1,151,1,152];
        let save=Save {bytes:bytes.clone(),version:15,payload:0,count_pos:0,records_start:0,
            roots:Default::default(),schemas:vec![format::Schema{keys:vec!["n".into()],children:vec![]}],
            records:vec![format::Record{span:0..bytes.len(),value:format::Value::Packed(0,1..bytes.len())}]};
        assert_eq!(value(&save,0,0).unwrap(),Value::Object(vec![
            ("".into(),Value::Object(vec![("n".into(),Value::Number(8.))])),
            ("".into(),Value::Object(vec![("n".into(),Value::Number(9.))]))]));
        assert!(packed_array(&save,0,&[2,1,151]).is_err());
        assert!(packed_array(&save,0,&[0,0]).is_err());
    }

    #[test]
    fn seeded_kickoff_matches_observed_native_action_and_private_rng_initialization() {
        let observed: State = serde_json::from_str(include_str!("../../tests/fixtures/native-continuous-kickoff-before.json")).unwrap();
        let seeds = KickoffSeeds { action_seed: 11475, campaign_seed: 522882081 };
        let (draw, campaign, ai) = seeds.initialize().unwrap();
        assert_eq!(serde_json::to_value(&draw.generator).unwrap(),
            serde_json::to_value(&observed.draw_snapshot.generator).unwrap());
        assert_eq!(draw.history, observed.draw_snapshot.history);
        assert_eq!(serde_json::to_value(&ai.generator).unwrap(),
            serde_json::to_value(&observed.native_ai_snapshot.as_ref().unwrap().generator).unwrap());
        assert!(!ai.teams[0].automatic && ai.teams[1].automatic);
        assert!(ai.teams.iter().all(|t| !t.armed && t.action.is_none()));
        assert_eq!((campaign.seed, campaign.index, campaign.cursor), (522882081, 0, 624));
        assert_eq!(observed.contact_context.campaign_generator.index, 24780,
            "Synthetic kickoff campaign seed must not masquerade as the advanced captured generator");
        assert!(!draw.warnings.is_empty());
        let repeated = seeds.initialize().unwrap();
        assert_eq!(serde_json::to_value((&draw, &campaign, &ai)).unwrap(),
            serde_json::to_value(repeated).unwrap());
    }

    #[test]
    fn seeded_kickoff_has_independent_campaign_stream_and_native_zero_seed_rule() {
        let (draw, campaign, ai) = KickoffSeeds { action_seed: 0, campaign_seed: 0 }.initialize().unwrap();
        let (other_draw, other_campaign, other_ai) = KickoffSeeds { action_seed: 1, campaign_seed: 2 }.initialize().unwrap();
        assert_eq!(serde_json::to_value(draw.generator).unwrap(), serde_json::to_value(other_draw.generator).unwrap());
        assert_eq!(serde_json::to_value(ai.generator).unwrap(), serde_json::to_value(other_ai.generator).unwrap());
        assert_eq!((campaign.seed, campaign.index), (1, 0));
        assert_eq!((other_campaign.seed, other_campaign.index), (2, 0));
        assert!(serde_json::from_value::<KickoffSeeds>(serde_json::json!({"action_seed":1})).is_err());
        assert!(serde_json::from_value::<KickoffSeeds>(serde_json::json!({"action_seed":1,"campaign_seed":2,"offset":3})).is_err());
    }

    #[test]
    fn native_defaults_fill_only_absent_campaign_options() {
        let defaults = CampaignSettings::resolve(&Value::Object(vec![])).unwrap();
        assert_eq!((defaults.action_duration, defaults.giftedness, defaults.low_random, defaults.even_rng),
            (2., 2., 0, true));
        assert!(!defaults.easy_start && !defaults.difficult_start && !defaults.limited_formation);
        let config = Value::Object(vec![
            ("action_duration".into(), Value::Number(90.)),
            ("giftedness".into(), Value::Number(4.)),
            ("low_random".into(), Value::Number(3.)),
            ("even_rng".into(), Value::Number(0.)),
            ("difficult_start".into(), Value::Number(1.)),
            ("limited_formation".into(), Value::Number(1.)),
        ]);
        let resolved = CampaignSettings::resolve(&config).unwrap();
        assert_eq!((resolved.action_duration, resolved.giftedness, resolved.low_random, resolved.even_rng),
            (1.5, 4., 3, false));
        assert!(resolved.difficult_start && resolved.limited_formation && !resolved.easy_start);
    }

    #[test]
    fn invalid_present_settings_are_not_replaced_by_defaults() {
        for (key, invalid) in [("action_duration", 0.), ("giftedness", 6.),
            ("low_random", 1.5), ("low_random", 4.), ("even_rng", 2.),("easy_start",2.),
            ("difficult_start",f64::NAN),("limited_formation",-1.)] {
            assert!(CampaignSettings::resolve(&Value::Object(vec![(key.into(), Value::Number(invalid))])).is_err());
        }
        assert!(CampaignSettings::resolve(&Value::Object(vec![("giftedness".into(), Value::Null)])).is_err());
        assert!(CampaignSettings::resolve(&Value::Null).is_err());
    }
}
