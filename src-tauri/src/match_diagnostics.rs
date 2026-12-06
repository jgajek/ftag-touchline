//! Local, bounded evidence for prediction mismatches. Game state is read only.
use serde::Serialize;
use std::{path::{Path,PathBuf},sync::{Mutex,OnceLock},time::{SystemTime,UNIX_EPOCH}};
const KEEP:usize=8;
const MAX_BYTES:usize=32*1024*1024;
#[derive(Clone,Copy)]
pub(crate) enum Kind {Prediction,Observation,Kickoff}
impl Kind {fn prefix(self)->&'static str {match self {Self::Prediction=>"prediction",Self::Observation=>"observation",Self::Kickoff=>"kickoff"}}}
fn write_at(dir:&Path,kind:Kind,data:&impl Serialize)->std::io::Result<PathBuf> {
    let document=serde_json::json!({"schema":1,"app_version":env!("CARGO_PKG_VERSION"),
        "captured_unix_ms":SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_millis(),
        "kind":kind.prefix(),"data":data});
    let bytes=serde_json::to_vec(&document)?;
    if bytes.len()>MAX_BYTES {return Err(std::io::Error::other("Match diagnostic exceeds the size limit"));}
    std::fs::create_dir_all(dir)?;
    // Only these fixed files are eligible for replacement; never scan/delete
    // arbitrary files or recurse through the user's diagnostic directory.
    let slots:Vec<_>=(0..KEEP).map(|i|dir.join(format!("{}-{i}.json",kind.prefix()))).collect();
    let target=slots.iter().find(|p|!p.exists()).or_else(||slots.iter().min_by_key(|p|
        std::fs::metadata(p).and_then(|m|m.modified()).unwrap_or(UNIX_EPOCH))).unwrap();
    let temp=target.with_extension("json.tmp");std::fs::write(&temp,bytes)?;
    std::fs::rename(&temp,target)?;Ok(target.clone())
}
fn directory()->Option<PathBuf> {
    // Disposable preview checks keep their evidence inside the private profile.
    if let Some(profile)=std::env::var_os("FTAG_WEBVIEW_DATA") {return Some(PathBuf::from(profile).join("match-diagnostics"));}
    dirs::data_local_dir().map(|p|p.join("Touchline").join("match-diagnostics"))
}
pub(crate) fn record(kind:Kind,data:&impl Serialize) {
    static LOCK:OnceLock<Mutex<()>>=OnceLock::new();
    let Ok(_guard)=LOCK.get_or_init(||Mutex::new(())).lock() else{return;};
    if let Some(dir)=directory() {let _=write_at(&dir,kind,data);}
    // Diagnostics must never suppress advice or prevent reading a match.
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bounded_records_preserve_input_rng_execution_packet_and_result() {
        let dir=PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../test-output/diagnostic-ring-test");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("unrelated.txt"),"preserve").unwrap();
        for i in 0..KEEP+3 {
            let path=write_at(&dir,Kind::Prediction,&serde_json::json!({"input":{"snapshot":{"generator":{"words":[i,42]}},"executionSnapshot":"exact packet"},"output":{"opponent_scores":false}})).unwrap();
            let parsed:serde_json::Value=serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
            assert_eq!(parsed["data"]["input"]["snapshot"]["generator"]["words"][0],i);
            assert_eq!(parsed["data"]["input"]["executionSnapshot"],"exact packet");
        }
        write_at(&dir,Kind::Observation,&serde_json::json!({"score":[1,0]})).unwrap();
        assert_eq!((0..KEEP).filter(|i|dir.join(format!("prediction-{i}.json")).exists()).count(),KEEP);
        assert!(!dir.join(format!("prediction-{KEEP}.json")).exists());
        assert_eq!(std::fs::read_to_string(dir.join("unrelated.txt")).unwrap(),"preserve");
        for kind in [Kind::Prediction,Kind::Observation] {for i in 0..KEEP {let p=dir.join(format!("{}-{i}.json",kind.prefix()));if p.exists(){std::fs::remove_file(p).unwrap();}}}
        std::fs::remove_file(dir.join("unrelated.txt")).unwrap();std::fs::remove_dir(dir).unwrap();
    }
    #[test]
    fn unavailable_diagnostic_storage_does_not_change_an_advice_result() {
        let file=PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../test-output/diagnostic-not-a-directory.txt");
        std::fs::write(&file,"preserve").unwrap();
        assert!(write_at(&file,Kind::Observation,&()).is_err());
        assert_eq!(std::fs::read_to_string(&file).unwrap(),"preserve");std::fs::remove_file(file).unwrap();
    }
}
