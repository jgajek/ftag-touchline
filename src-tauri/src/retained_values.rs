//! Copy-on-write ownership for retained native field objects. Wire format is Value.
#[cfg(not(feature="runtime-values-cow"))]
pub type Retained=crate::roster::Value;
#[cfg(feature="runtime-values-cow")]
pub type Retained=crate::native_ai_map::SharedValues;
#[cfg(test)]
mod tests {
    use super::*;
    use crate::roster::Value;
    fn fixture()->Value {
        Value::Object(vec![("".into(),Value::Number(-0.)),
            ("nested".into(),Value::Table(vec![("".into(),Value::Text("keep".into())),
                ("vector".into(),Value::Vector(vec![-0.,1.125,2.]))])),
            ("duplicate".into(),Value::Null),("duplicate".into(),Value::Number(7.))])
    }
    #[test]
    fn retained_clone_detaches_nested_mutation_and_preserves_original_wire_value() {
        let original:Retained=fixture().into();let expected=serde_json::to_string(&original).unwrap();
        let mut changed=original.clone();
        #[cfg(feature="runtime-values-cow")]
        assert!(original.shares_storage_with(&changed));
        changed.member_mut("nested").unwrap().put("vector",Value::Vector(vec![9.,8.,7.])).unwrap();
        assert_eq!(serde_json::to_string(&original).unwrap(),expected);
        assert_ne!(serde_json::to_string(&changed).unwrap(),expected);
        #[cfg(feature="runtime-values-cow")]
        assert!(!original.shares_storage_with(&changed));
    }
    #[test]
    fn retained_serialization_preserves_member_order_duplicates_and_float_bits() {
        let value=fixture();let expected=serde_json::to_string(&value).unwrap();
        let retained:Retained=value.into();assert_eq!(serde_json::to_string(&retained).unwrap(),expected);
        let restored:Retained=serde_json::from_str(&expected).unwrap();
        assert_eq!(serde_json::to_string(&restored).unwrap(),expected);
    }
}
