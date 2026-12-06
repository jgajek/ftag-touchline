//! Structured stopped-rollout diagnostics, separate from a completed result.
use serde::Serialize;

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    ExecutionError,
    MalformedNativeFreeKickCommand,
    NativeCaptureTraceNullTarget,
}

#[derive(Clone, Serialize)]
pub struct Failure {
    pub kind: Kind,
    pub message: String,
    /// Conditional source/runtime evidence, not an observed native crash and
    /// not permission to award a win, consume rolls or invent continuation.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub native_fault_evidence: Option<serde_json::Value>,
}

impl Failure {
    pub(crate) fn classify(message: String, native: bool, phase: Option<&str>) -> Self {
        let malformed = native && phase == Some("free_kick")
            && message == "Native AI chose a non-placement command during free_kick setup";
        let capture_null = native && phase.is_none()
            && message == "Missing native capture displacement target";
        Self {
            kind: if malformed { Kind::MalformedNativeFreeKickCommand }
                else if capture_null { Kind::NativeCaptureTraceNullTarget } else { Kind::ExecutionError },
            message,
            native_fault_evidence: if malformed {Some(serde_json::from_str(
                include_str!("../data/native-script-faults.json")).expect("Audited native fault data"))}
                else if capture_null {Some(serde_json::from_str(
                    include_str!("../data/native-capture-null-fault.json")).expect("Audited native capture fault data"))}
                else {None},
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn malformed_native_command_attaches_conditional_not_observed_fatal_evidence() {
        let f = Failure::classify("Native AI chose a non-placement command during free_kick setup".into(), true, Some("free_kick"));
        assert_eq!(f.kind, Kind::MalformedNativeFreeKickCommand);
        let evidence = f.native_fault_evidence.unwrap();
        assert_eq!(evidence["live_fault_invoked"], false);
        assert_eq!(evidence["observed_runtime"]["error_callback"], "0x1403760d0");
        assert!(evidence["inference"].as_str().unwrap().starts_with("Conditional"));
    }

    #[test]
    fn unrelated_execution_errors_are_not_labeled_native_faults() {
        let message = "Native AI chose a non-placement command during free_kick setup";
        for (native, phase, message) in [(false,Some("free_kick"),message),
            (true,Some("corner"),message), (true,None,message),
            (true,Some("free_kick"),"Missing native AI checkpoint")] {
            let f = Failure::classify(message.into(),native,phase);
            assert_eq!(f.kind, Kind::ExecutionError);
            assert!(f.native_fault_evidence.is_none());
            assert_eq!(f.message, message);
        }
    }
    #[test]
    fn native_capture_null_target_is_conditional_and_does_not_relabel_other_failures() {
        let message="Missing native capture displacement target";
        let f=Failure::classify(message.into(),true,None);
        assert_eq!(f.kind,Kind::NativeCaptureTraceNullTarget);
        assert_eq!(f.message,message);
        let evidence=f.native_fault_evidence.unwrap();
        assert_eq!(evidence["live_fault_invoked"],false);
        assert_eq!(evidence["observed_runtime"]["p_registrations"],0);
        assert!(evidence["inference"].as_str().unwrap().starts_with("Conditional"));
        for (native,phase,text) in [(false,None,message),(true,Some("free_kick"),message),
            (true,None,"Missing native capture trace actor"),(true,None,"Invalid native AI capture context")] {
            let f=Failure::classify(text.into(),native,phase);
            assert_eq!(f.kind,Kind::ExecutionError);
            assert!(f.native_fault_evidence.is_none());
        }
    }
}
