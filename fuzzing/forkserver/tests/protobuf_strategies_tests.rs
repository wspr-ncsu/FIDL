use differential_harness::encodings::protobuf::strategies::*;

#[test]
fn test_scalar_strategy_roundtrip() {
    for i in 0..ScalarStrategy::COUNT {
        let strategy = ScalarStrategy::from_id(i).unwrap();
        assert_eq!(strategy as usize, i);
    }
}

#[test]
fn test_repeated_strategy_roundtrip() {
    for i in 0..RepeatedStrategy::COUNT {
        let strategy = RepeatedStrategy::from_id(i).unwrap();
        assert_eq!(strategy as usize, i);
    }
}

#[test]
fn test_map_strategy_roundtrip() {
    for i in 0..MapStrategy::COUNT {
        let strategy = MapStrategy::from_id(i).unwrap();
        assert_eq!(strategy as usize, i);
    }
}

#[test]
fn test_semantic_strategy_count() {
    // Every decoded-value construct family rolls up into the semantic layer.
    assert_eq!(
        SemanticStrategy::COUNT,
        ScalarStrategy::COUNT
            + RepeatedStrategy::COUNT
            + MapStrategy::COUNT
            + FloatStrategy::COUNT
            + SchemaStrategy::COUNT
            + StringStrategy::COUNT
            + WellKnownStrategy::COUNT
    );
}

#[test]
fn test_protobuf_strategy_count() {
    assert_eq!(
        ProtobufStrategy::COUNT,
        SemanticStrategy::COUNT
            + RepresentationStrategy::COUNT
            + StructuralStrategy::COUNT
            + ProtocolStrategy::COUNT
    );
}

#[test]
fn test_float_strategy_roundtrip() {
    for i in 0..FloatStrategy::COUNT {
        assert_eq!(FloatStrategy::from_id(i).unwrap() as usize, i);
    }
    assert!(FloatStrategy::from_id(FloatStrategy::COUNT).is_none());
}

#[test]
fn test_string_strategy_roundtrip() {
    for i in 0..StringStrategy::COUNT {
        assert_eq!(StringStrategy::from_id(i).unwrap() as usize, i);
    }
    assert!(StringStrategy::from_id(StringStrategy::COUNT).is_none());
}

#[test]
fn test_well_known_strategy_roundtrip() {
    for i in 0..WellKnownStrategy::COUNT {
        assert_eq!(WellKnownStrategy::from_id(i).unwrap() as usize, i);
    }
    assert!(WellKnownStrategy::from_id(WellKnownStrategy::COUNT).is_none());
}

#[test]
fn test_map_entry_arms_live_in_the_structural_layer() {
    let map_arms: Vec<StructuralStrategy> =
        StructuralStrategy::all().filter(|s| s.is_map_entry()).collect();
    assert_eq!(map_arms.len(), 4);
    for arm in map_arms {
        assert_eq!(
            StructuralStrategy::from_id(arm as usize).unwrap(),
            arm,
            "{arm:?} is not addressable by its own id"
        );
    }
}

#[test]
fn test_semantic_strategy_roundtrip() {
    for i in 0..SemanticStrategy::COUNT {
        let strategy = SemanticStrategy::from_id(i).unwrap();
        assert_eq!(strategy.to_id(), i);
    }
    assert!(SemanticStrategy::from_id(SemanticStrategy::COUNT).is_none());
}

#[test]
fn test_schema_strategy_coverage() {
    let mut ids = Vec::new();
    for s in SchemaStrategy::all() {
        ids.push(s as usize);
    }
    assert_eq!(ids.len(), SchemaStrategy::COUNT);
}

#[test]
fn test_representation_strategy_coverage() {
    // All representation strategies must be addressable.
    let mut ids = Vec::new();
    for s in RepresentationStrategy::all() {
        ids.push(s as usize);
    }
    assert_eq!(ids.len(), RepresentationStrategy::COUNT);
}

#[test]
fn test_structural_strategy_coverage() {
    let mut ids = Vec::new();
    for s in StructuralStrategy::all() {
        ids.push(s as usize);
    }
    assert_eq!(ids.len(), StructuralStrategy::COUNT);
}

#[test]
fn test_protocol_strategy_coverage() {
    let mut ids = Vec::new();
    for s in ProtocolStrategy::all() {
        ids.push(s as usize);
    }
    assert_eq!(ids.len(), ProtocolStrategy::COUNT);
}

#[test]
fn test_protobuf_strategy_roundtrip() {
    for i in 0..ProtobufStrategy::COUNT {
        let strategy = ProtobufStrategy::from_id(i).unwrap();
        assert_eq!(strategy.to_id(), i);
    }
}

#[test]
fn test_protobuf_strategy_out_of_range() {
    assert!(ProtobufStrategy::from_id(ProtobufStrategy::COUNT).is_none());
    assert!(ProtobufStrategy::from_id(999).is_none());
}
