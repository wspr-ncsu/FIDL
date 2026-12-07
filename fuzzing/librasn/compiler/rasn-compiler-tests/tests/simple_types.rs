#![allow(non_camel_case_types)]
use rasn_compiler_tests::e2e_pdu;

e2e_pdu!(
    boolean,
    "Test-Boolean ::= BOOLEAN",
    r#" #[derive(AsnType, Metadata, Debug, Clone, Decode, Encode, PartialEq, Eq, Hash, Copy)]
        #[rasn(delegate, identifier = "Test-Boolean")]
        pub struct TestBoolean(pub bool);
        fn decode_TestBoolean(bytes: &[u8], codec: rasn::Codec,) -> Result<alloc::boxed::Box<dyn core::any::Any>, rasn::error::DecodeError> {
            let value: TestBoolean = codec.decode_from_binary(bytes)?;
            Ok(alloc::boxed::Box::new(value))
        }
        fn encode_TestBoolean(any: &dyn core::any::Any, codec: rasn::Codec,) -> Result<alloc::vec::Vec<u8>, rasn::error::EncodeError> {
            let value = any.downcast_ref::<TestBoolean>().ok_or_else(|| {
                rasn::error::EncodeError::from_kind(rasn::error::EncodeErrorKind::Custom {
                    msg: alloc::format!("Type mismatch: expected {}", stringify!(TestBoolean)),
                }, codec,)
            })?;
            codec.encode_to_binary(value)
        }
        fn clone_TestBoolean(any: &dyn core::any::Any) -> alloc::boxed::Box<dyn core::any::Any> {
            let value = any.downcast_ref::<TestBoolean>().expect("Type mismatch in clone_fn");
            alloc::boxed::Box::new(value.clone())
        }
        inventory::submit!{rasn::types::TypeMetadata{name:stringify!(TestBoolean),identifier:Some("Test-Boolean"),asn_type_name:"BOOLEAN",optionality:rasn::types::FieldOptionality::Required,is_extensible:false,constraints:&[],fields:None,is_recursive:false,is_extension:false,tag:None,enumerated_identifiers:None,enumerated_discriminants:None,decode_fn:Some(decode_TestBoolean),encode_fn:Some(encode_TestBoolean),clone_fn:Some(clone_TestBoolean),get_field_fn:None,set_field_fn:None,choice_variant_index_fn:None,}}                                }
        "#
);

e2e_pdu!(
    boolean_value,
    "test-boolean BOOLEAN ::= TRUE",
    r#" pub const TEST_BOOLEAN: bool = true;}"#
);

e2e_pdu!(
    integer,
    "Test-Int ::= INTEGER",
    r#" #[derive(AsnType, Metadata, Debug, Clone, Decode, Encode, PartialEq, Eq, Hash)]
        #[rasn(delegate, identifier = "Test-Int")]
        pub struct TestInt(pub Integer);
        fn decode_TestInt(bytes: &[u8], codec: rasn::Codec,) -> Result<alloc::boxed::Box<dyn core::any::Any>, rasn::error::DecodeError> {
            let value: TestInt = codec.decode_from_binary(bytes)?;
            Ok(alloc::boxed::Box::new(value))
        }
        fn encode_TestInt(any: &dyn core::any::Any, codec: rasn::Codec,) -> Result<alloc::vec::Vec<u8>, rasn::error::EncodeError> {
            let value = any.downcast_ref::<TestInt>().ok_or_else(|| {
                rasn::error::EncodeError::from_kind(rasn::error::EncodeErrorKind::Custom {
                    msg: alloc::format!("Type mismatch: expected {}", stringify!(TestInt)),
                }, codec,)
            })?;
            codec.encode_to_binary(value)
        }
        fn clone_TestInt(any: &dyn core::any::Any) -> alloc::boxed::Box<dyn core::any::Any> {
            let value = any.downcast_ref::<TestInt>().expect("Type mismatch in clone_fn");
            alloc::boxed::Box::new(value.clone())
        }
        inventory::submit!{rasn::types::TypeMetadata{name:stringify!(TestInt),identifier:Some("Test-Int"),asn_type_name:"INTEGER",optionality:rasn::types::FieldOptionality::Required,is_extensible:false,constraints:&[],fields:None,is_recursive:false,is_extension:false,tag:None,enumerated_identifiers:None,enumerated_discriminants:None,decode_fn:Some(decode_TestInt),encode_fn:Some(encode_TestInt),clone_fn:Some(clone_TestInt),get_field_fn:None,set_field_fn:None,choice_variant_index_fn:None,}}                                }
        "#
);

e2e_pdu!(
    integer_value,
    "test-int INTEGER ::= 4",
    r#" pub static TEST_INT: LazyLock<Integer> = LazyLock::new(|| Integer::from(4i128));}
        "#
);

e2e_pdu!(
    integer_value_constrained,
    "test-int INTEGER(0..255) ::= 4",
    r#"pub const TEST_INT: u8 = 4u8;
        }"#
);

e2e_pdu!(
    integer_value_large_constrained,
    "test-int INTEGER(0..MAX) ::= 4",
    r#"pub static TEST_INT: LazyLock<Integer> = LazyLock::new(|| Integer::from(4i128));
        }"#
);

e2e_pdu!(
    integer_distinguished_values,
    "Test-Int ::= INTEGER {
        first(0),
        second(1),
        third (2)
    } (0..2)",
    r#" #[derive(AsnType, Metadata, Debug, Clone, Decode, Encode, PartialEq, Eq, Hash)]
        #[rasn(delegate, identifier = "Test-Int", value("0..=2"))]
        pub struct TestInt(pub u8);
        const TESTINT_CONSTRAINTS:&[rasn::types::Constraint]=&[rasn::types::Constraint::Value(rasn::types::constraints::Extensible::new(rasn::types::constraints::Value::new(rasn::types::constraints::Bounded::Range{start:Some(0i128),end:Some(2i128),},)).set_extensible(false),)];
        fn decode_TestInt(bytes: &[u8], codec: rasn::Codec,) -> Result<alloc::boxed::Box<dyn core::any::Any>, rasn::error::DecodeError> {
            let value: TestInt = codec.decode_from_binary(bytes)?;
            Ok(alloc::boxed::Box::new(value))
        }
        fn encode_TestInt(any: &dyn core::any::Any, codec: rasn::Codec,) -> Result<alloc::vec::Vec<u8>, rasn::error::EncodeError> {
            let value = any.downcast_ref::<TestInt>().ok_or_else(|| {
                rasn::error::EncodeError::from_kind(rasn::error::EncodeErrorKind::Custom {
                    msg: alloc::format!("Type mismatch: expected {}", stringify!(TestInt)),
                }, codec,)
            })?;
            codec.encode_to_binary(value)
        }
        fn clone_TestInt(any: &dyn core::any::Any) -> alloc::boxed::Box<dyn core::any::Any> {
            let value = any.downcast_ref::<TestInt>().expect("Type mismatch in clone_fn");
            alloc::boxed::Box::new(value.clone())
        }
        inventory::submit!{rasn::types::TypeMetadata{name:stringify!(TestInt),identifier:Some("Test-Int"),asn_type_name:"INTEGER",optionality:rasn::types::FieldOptionality::Required,is_extensible:false,constraints:TESTINT_CONSTRAINTS,fields:None,is_recursive:false,is_extension:false,tag:None,enumerated_identifiers:None,enumerated_discriminants:None,decode_fn:Some(decode_TestInt),encode_fn:Some(encode_TestInt),clone_fn:Some(clone_TestInt),get_field_fn:None,set_field_fn:None,choice_variant_index_fn:None,}}                                }
        "#
);

e2e_pdu!(
    integer_const,
    r#" Test-Int ::= INTEGER
        test-int-val Test-Int ::= 4"#,
    r#" #[derive(AsnType, Metadata, Debug, Clone, Decode, Encode, PartialEq, Eq, Hash)]
        #[rasn(delegate, identifier = "Test-Int")]
        pub struct TestInt(pub Integer);
        fn decode_TestInt(bytes: &[u8], codec: rasn::Codec,) -> Result<alloc::boxed::Box<dyn core::any::Any>, rasn::error::DecodeError> {
            let value: TestInt = codec.decode_from_binary(bytes)?;
            Ok(alloc::boxed::Box::new(value))
        }
        fn encode_TestInt(any: &dyn core::any::Any, codec: rasn::Codec,) -> Result<alloc::vec::Vec<u8>, rasn::error::EncodeError> {
            let value = any.downcast_ref::<TestInt>().ok_or_else(|| {
                rasn::error::EncodeError::from_kind(rasn::error::EncodeErrorKind::Custom {
                    msg: alloc::format!("Type mismatch: expected {}", stringify!(TestInt)),
                }, codec,)
            })?;
            codec.encode_to_binary(value)
        }
        fn clone_TestInt(any: &dyn core::any::Any) -> alloc::boxed::Box<dyn core::any::Any> {
            let value = any.downcast_ref::<TestInt>().expect("Type mismatch in clone_fn");
            alloc::boxed::Box::new(value.clone())
        }
        inventory::submit!{rasn::types::TypeMetadata{name:stringify!(TestInt),identifier:Some("Test-Int"),asn_type_name:"INTEGER",optionality:rasn::types::FieldOptionality::Required,is_extensible:false,constraints:&[],fields:None,is_recursive:false,is_extension:false,tag:None,enumerated_identifiers:None,enumerated_discriminants:None,decode_fn:Some(decode_TestInt),encode_fn:Some(encode_TestInt),clone_fn:Some(clone_TestInt),get_field_fn:None,set_field_fn:None,choice_variant_index_fn:None,}}
        pub static TEST_INT_VAL: LazyLock<TestInt> = LazyLock::new(||
            TestInt(Integer::from(4i128))
        );
        }"#
);

e2e_pdu!(
    integer_strict,
    "Test-Int ::= INTEGER (4)",
    r#" #[derive(AsnType, Metadata, Debug, Clone, Decode, Encode, PartialEq, Eq, Hash)]
        #[rasn(delegate, identifier = "Test-Int", value("4"))]
        pub struct TestInt(pub u8);
        const TESTINT_CONSTRAINTS:&[rasn::types::Constraint]=&[rasn::types::Constraint::Value(rasn::types::constraints::Extensible::new(rasn::types::constraints::Value::new(rasn::types::constraints::Bounded::Single(4i128),)).set_extensible(false),)];
        fn decode_TestInt(bytes: &[u8], codec: rasn::Codec,) -> Result<alloc::boxed::Box<dyn core::any::Any>, rasn::error::DecodeError> {
            let value: TestInt = codec.decode_from_binary(bytes)?;
            Ok(alloc::boxed::Box::new(value))
        }
        fn encode_TestInt(any: &dyn core::any::Any, codec: rasn::Codec,) -> Result<alloc::vec::Vec<u8>, rasn::error::EncodeError> {
            let value = any.downcast_ref::<TestInt>().ok_or_else(|| {
                rasn::error::EncodeError::from_kind(rasn::error::EncodeErrorKind::Custom {
                    msg: alloc::format!("Type mismatch: expected {}", stringify!(TestInt)),
                }, codec,)
            })?;
            codec.encode_to_binary(value)
        }
        fn clone_TestInt(any: &dyn core::any::Any) -> alloc::boxed::Box<dyn core::any::Any> {
            let value = any.downcast_ref::<TestInt>().expect("Type mismatch in clone_fn");
            alloc::boxed::Box::new(value.clone())
        }
        inventory::submit!{rasn::types::TypeMetadata{name:stringify!(TestInt),identifier:Some("Test-Int"),asn_type_name:"INTEGER",optionality:rasn::types::FieldOptionality::Required,is_extensible:false,constraints:TESTINT_CONSTRAINTS,fields:None,is_recursive:false,is_extension:false,tag:None,enumerated_identifiers:None,enumerated_discriminants:None,decode_fn:Some(decode_TestInt),encode_fn:Some(encode_TestInt),clone_fn:Some(clone_TestInt),get_field_fn:None,set_field_fn:None,choice_variant_index_fn:None,}}                                }
        "#
);

e2e_pdu!(
    integer_strict_ext,
    "Test-Int ::= INTEGER (4,...)",
    r#" #[derive(AsnType, Metadata, Debug, Clone, Decode, Encode, PartialEq, Eq, Hash)]
        #[rasn(delegate, identifier = "Test-Int", value("4", extensible))]
        pub struct TestInt(pub Integer);
        const TESTINT_CONSTRAINTS:&[rasn::types::Constraint]=&[rasn::types::Constraint::Value(rasn::types::constraints::Extensible::new(rasn::types::constraints::Value::new(rasn::types::constraints::Bounded::Single(4i128),)).set_extensible(true),)];
        fn decode_TestInt(bytes: &[u8], codec: rasn::Codec,) -> Result<alloc::boxed::Box<dyn core::any::Any>, rasn::error::DecodeError> {
            let value: TestInt = codec.decode_from_binary(bytes)?;
            Ok(alloc::boxed::Box::new(value))
        }
        fn encode_TestInt(any: &dyn core::any::Any, codec: rasn::Codec,) -> Result<alloc::vec::Vec<u8>, rasn::error::EncodeError> {
            let value = any.downcast_ref::<TestInt>().ok_or_else(|| {
                rasn::error::EncodeError::from_kind(rasn::error::EncodeErrorKind::Custom {
                    msg: alloc::format!("Type mismatch: expected {}", stringify!(TestInt)),
                }, codec,)
            })?;
            codec.encode_to_binary(value)
        }
        fn clone_TestInt(any: &dyn core::any::Any) -> alloc::boxed::Box<dyn core::any::Any> {
            let value = any.downcast_ref::<TestInt>().expect("Type mismatch in clone_fn");
            alloc::boxed::Box::new(value.clone())
        }
        inventory::submit!{rasn::types::TypeMetadata{name:stringify!(TestInt),identifier:Some("Test-Int"),asn_type_name:"INTEGER",optionality:rasn::types::FieldOptionality::Required,is_extensible:false,constraints:TESTINT_CONSTRAINTS,fields:None,is_recursive:false,is_extension:false,tag:None,enumerated_identifiers:None,enumerated_discriminants:None,decode_fn:Some(decode_TestInt),encode_fn:Some(encode_TestInt),clone_fn:Some(clone_TestInt),get_field_fn:None,set_field_fn:None,choice_variant_index_fn:None,}}                                }
        "#
);

e2e_pdu!(
    integer_strict_ext_const,
    r#" Test-Int ::= INTEGER (4,...)
        test-int-val Test-Int ::= 4"#,
    r#" #[derive(AsnType, Metadata, Debug, Clone, Decode, Encode, PartialEq, Eq, Hash)]
        #[rasn(delegate, identifier = "Test-Int", value("4", extensible))]
        pub struct TestInt(pub Integer);
        const TESTINT_CONSTRAINTS:&[rasn::types::Constraint]=&[rasn::types::Constraint::Value(rasn::types::constraints::Extensible::new(rasn::types::constraints::Value::new(rasn::types::constraints::Bounded::Single(4i128),)).set_extensible(true),)];
        fn decode_TestInt(bytes: &[u8], codec: rasn::Codec,) -> Result<alloc::boxed::Box<dyn core::any::Any>, rasn::error::DecodeError> {
            let value: TestInt = codec.decode_from_binary(bytes)?;
            Ok(alloc::boxed::Box::new(value))
        }
        fn encode_TestInt(any: &dyn core::any::Any, codec: rasn::Codec,) -> Result<alloc::vec::Vec<u8>, rasn::error::EncodeError> {
            let value = any.downcast_ref::<TestInt>().ok_or_else(|| {
                rasn::error::EncodeError::from_kind(rasn::error::EncodeErrorKind::Custom {
                    msg: alloc::format!("Type mismatch: expected {}", stringify!(TestInt)),
                }, codec,)
            })?;
            codec.encode_to_binary(value)
        }
        fn clone_TestInt(any: &dyn core::any::Any) -> alloc::boxed::Box<dyn core::any::Any> {
            let value = any.downcast_ref::<TestInt>().expect("Type mismatch in clone_fn");
            alloc::boxed::Box::new(value.clone())
        }
        inventory::submit!{rasn::types::TypeMetadata{name:stringify!(TestInt),identifier:Some("Test-Int"),asn_type_name:"INTEGER",optionality:rasn::types::FieldOptionality::Required,is_extensible:false,constraints:TESTINT_CONSTRAINTS,fields:None,is_recursive:false,is_extension:false,tag:None,enumerated_identifiers:None,enumerated_discriminants:None,decode_fn:Some(decode_TestInt),encode_fn:Some(encode_TestInt),clone_fn:Some(clone_TestInt),get_field_fn:None,set_field_fn:None,choice_variant_index_fn:None,}}
        pub static TEST_INT_VAL: LazyLock<TestInt> = LazyLock::new(||
            TestInt(Integer::from(4i128))
        );
        }"#
);

e2e_pdu!(
    integer_range,
    r#" Test-Int ::= INTEGER (4..6)
        test-int-val Test-Int ::= 5"#,
    r#" #[derive(AsnType, Metadata, Debug, Clone, Decode, Encode, PartialEq, Eq, Hash)]
        #[rasn(delegate, identifier = "Test-Int", value("4..=6"))]
        pub struct TestInt(pub u8);
        const TESTINT_CONSTRAINTS:&[rasn::types::Constraint]=&[rasn::types::Constraint::Value(rasn::types::constraints::Extensible::new(rasn::types::constraints::Value::new(rasn::types::constraints::Bounded::Range{start:Some(4i128),end:Some(6i128),},)).set_extensible(false),)];
        fn decode_TestInt(bytes: &[u8], codec: rasn::Codec,) -> Result<alloc::boxed::Box<dyn core::any::Any>, rasn::error::DecodeError> {
            let value: TestInt = codec.decode_from_binary(bytes)?;
            Ok(alloc::boxed::Box::new(value))
        }
        fn encode_TestInt(any: &dyn core::any::Any, codec: rasn::Codec,) -> Result<alloc::vec::Vec<u8>, rasn::error::EncodeError> {
            let value = any.downcast_ref::<TestInt>().ok_or_else(|| {
                rasn::error::EncodeError::from_kind(rasn::error::EncodeErrorKind::Custom {
                    msg: alloc::format!("Type mismatch: expected {}", stringify!(TestInt)),
                }, codec,)
            })?;
            codec.encode_to_binary(value)
        }
        fn clone_TestInt(any: &dyn core::any::Any) -> alloc::boxed::Box<dyn core::any::Any> {
            let value = any.downcast_ref::<TestInt>().expect("Type mismatch in clone_fn");
            alloc::boxed::Box::new(value.clone())
        }
        inventory::submit!{rasn::types::TypeMetadata{name:stringify!(TestInt),identifier:Some("Test-Int"),asn_type_name:"INTEGER",optionality:rasn::types::FieldOptionality::Required,is_extensible:false,constraints:TESTINT_CONSTRAINTS,fields:None,is_recursive:false,is_extension:false,tag:None,enumerated_identifiers:None,enumerated_discriminants:None,decode_fn:Some(decode_TestInt),encode_fn:Some(encode_TestInt),clone_fn:Some(clone_TestInt),get_field_fn:None,set_field_fn:None,choice_variant_index_fn:None,}}
        pub const TEST_INT_VAL: TestInt = TestInt(5u8);
        }"#
);

e2e_pdu!(
    integer_range_ext_const,
    r#" Test-Int ::= INTEGER (4..6,...)
        test-int-val Test-Int ::= 5"#,
    r#" #[derive(AsnType, Metadata, Debug, Clone, Decode, Encode, PartialEq, Eq, Hash)]
        #[rasn(delegate, identifier = "Test-Int", value("4..=6", extensible))]
        pub struct TestInt(pub Integer);
        const TESTINT_CONSTRAINTS:&[rasn::types::Constraint]=&[rasn::types::Constraint::Value(rasn::types::constraints::Extensible::new(rasn::types::constraints::Value::new(rasn::types::constraints::Bounded::Range{start:Some(4i128),end:Some(6i128),},)).set_extensible(true),)];
        fn decode_TestInt(bytes: &[u8], codec: rasn::Codec,) -> Result<alloc::boxed::Box<dyn core::any::Any>, rasn::error::DecodeError> {
            let value: TestInt = codec.decode_from_binary(bytes)?;
            Ok(alloc::boxed::Box::new(value))
        }
        fn encode_TestInt(any: &dyn core::any::Any, codec: rasn::Codec,) -> Result<alloc::vec::Vec<u8>, rasn::error::EncodeError> {
            let value = any.downcast_ref::<TestInt>().ok_or_else(|| {
                rasn::error::EncodeError::from_kind(rasn::error::EncodeErrorKind::Custom {
                    msg: alloc::format!("Type mismatch: expected {}", stringify!(TestInt)),
                }, codec,)
            })?;
            codec.encode_to_binary(value)
        }
        fn clone_TestInt(any: &dyn core::any::Any) -> alloc::boxed::Box<dyn core::any::Any> {
            let value = any.downcast_ref::<TestInt>().expect("Type mismatch in clone_fn");
            alloc::boxed::Box::new(value.clone())
        }
        inventory::submit!{rasn::types::TypeMetadata{name:stringify!(TestInt),identifier:Some("Test-Int"),asn_type_name:"INTEGER",optionality:rasn::types::FieldOptionality::Required,is_extensible:false,constraints:TESTINT_CONSTRAINTS,fields:None,is_recursive:false,is_extension:false,tag:None,enumerated_identifiers:None,enumerated_discriminants:None,decode_fn:Some(decode_TestInt),encode_fn:Some(encode_TestInt),clone_fn:Some(clone_TestInt),get_field_fn:None,set_field_fn:None,choice_variant_index_fn:None,}}
        pub static TEST_INT_VAL: LazyLock<TestInt> = LazyLock::new(||
            TestInt(Integer::from(5i128))
        );
        }"#
);

e2e_pdu!(
    null,
    "Test-Int ::= NULL",
    r#" #[derive(AsnType, Metadata, Debug, Clone, Decode, Encode, PartialEq, Eq, Hash, Copy)]
        #[rasn(delegate, identifier = "Test-Int")]
        pub struct TestInt(pub ());
        fn decode_TestInt(bytes: &[u8], codec: rasn::Codec,) -> Result<alloc::boxed::Box<dyn core::any::Any>, rasn::error::DecodeError> {
            let value: TestInt = codec.decode_from_binary(bytes)?;
            Ok(alloc::boxed::Box::new(value))
        }
        fn encode_TestInt(any: &dyn core::any::Any, codec: rasn::Codec,) -> Result<alloc::vec::Vec<u8>, rasn::error::EncodeError> {
            let value = any.downcast_ref::<TestInt>().ok_or_else(|| {
                rasn::error::EncodeError::from_kind(rasn::error::EncodeErrorKind::Custom {
                    msg: alloc::format!("Type mismatch: expected {}", stringify!(TestInt)),
                }, codec,)
            })?;
            codec.encode_to_binary(value)
        }
        fn clone_TestInt(any: &dyn core::any::Any) -> alloc::boxed::Box<dyn core::any::Any> {
            let value = any.downcast_ref::<TestInt>().expect("Type mismatch in clone_fn");
            alloc::boxed::Box::new(value.clone())
        }
        inventory::submit!{rasn::types::TypeMetadata{name:stringify!(TestInt),identifier:Some("Test-Int"),asn_type_name:"NULL",optionality:rasn::types::FieldOptionality::Required,is_extensible:false,constraints:&[],fields:None,is_recursive:false,is_extension:false,tag:None,enumerated_identifiers:None,enumerated_discriminants:None,decode_fn:Some(decode_TestInt),encode_fn:Some(encode_TestInt),clone_fn:Some(clone_TestInt),get_field_fn:None,set_field_fn:None,choice_variant_index_fn:None,}}                                }
        "#
);

e2e_pdu!(
    null_value,
    "test-null NULL ::= NULL",
    r#" pub const TEST_NULL: () = ();
        }"#
);

e2e_pdu!(
    bit_string,
    r#" Test-Bits ::= BIT STRING
        test-bits-val Test-Bits ::= '10101010'B"#,
    r#" #[derive(AsnType, Metadata, Debug, Clone, Decode, Encode, PartialEq, Eq, Hash)]
        #[rasn(delegate, identifier = "Test-Bits")]
        pub struct TestBits(pub BitString);
        fn decode_TestBits(bytes: &[u8], codec: rasn::Codec,) -> Result<alloc::boxed::Box<dyn core::any::Any>, rasn::error::DecodeError> {
            let value: TestBits = codec.decode_from_binary(bytes)?;
            Ok(alloc::boxed::Box::new(value))
        }
        fn encode_TestBits(any: &dyn core::any::Any, codec: rasn::Codec,) -> Result<alloc::vec::Vec<u8>, rasn::error::EncodeError> {
            let value = any.downcast_ref::<TestBits>().ok_or_else(|| {
                rasn::error::EncodeError::from_kind(rasn::error::EncodeErrorKind::Custom {
                    msg: alloc::format!("Type mismatch: expected {}", stringify!(TestBits)),
                }, codec,)
            })?;
            codec.encode_to_binary(value)
        }
        fn clone_TestBits(any: &dyn core::any::Any) -> alloc::boxed::Box<dyn core::any::Any> {
            let value = any.downcast_ref::<TestBits>().expect("Type mismatch in clone_fn");
            alloc::boxed::Box::new(value.clone())
        }
        inventory::submit!{rasn::types::TypeMetadata{name:stringify!(TestBits),identifier:Some("Test-Bits"),asn_type_name:"BIT STRING",optionality:rasn::types::FieldOptionality::Required,is_extensible:false,constraints:&[],fields:None,is_recursive:false,is_extension:false,tag:None,enumerated_identifiers:None,enumerated_discriminants:None,decode_fn:Some(decode_TestBits),encode_fn:Some(encode_TestBits),clone_fn:Some(clone_TestBits),get_field_fn:None,set_field_fn:None,choice_variant_index_fn:None,}}
        pub static TEST_BITS_VAL: LazyLock<TestBits> = LazyLock::new(|| {
            TestBits(
                [true,false,true,false,true,false,true,false].into_iter().collect(),
            )
        });
        }"#
);

e2e_pdu!(
    bit_string_value,
    "test-bits BIT STRING ::= '1010'B",
    r#" pub static TEST_BITS: LazyLock<BitString> = LazyLock::new(|| [true,false,true,false].into_iter().collect());}
        "#
);

e2e_pdu!(
    bit_string_value_hex,
    "test-bits BIT STRING ::= 'FF'H",
    r#" pub static TEST_BITS: LazyLock<BitString> = LazyLock::new(|| { [true,true,true,true,true,true,true,true].into_iter().collect() });
        }"#
);

e2e_pdu!(
    bit_string_named_bits,
    r#" Test-Bits ::= BIT STRING {
            first(0) -- first bit --,
            last(1),
        } SIZE(2)                                           "#,
    r#" #[derive(AsnType, Metadata, Debug, Clone, Decode, Encode, PartialEq, Eq, Hash)]
        #[rasn(delegate, identifier = "Test-Bits")]
        pub struct TestBits(pub FixedBitString<2usize>);
        const TESTBITS_CONSTRAINTS:&[rasn::types::Constraint]=&[rasn::types::Constraint::Size(rasn::types::constraints::Extensible::new(rasn::types::constraints::Size::new(rasn::types::constraints::Bounded::Single(2usize),)).set_extensible(false),)];
        fn decode_TestBits(bytes: &[u8], codec: rasn::Codec,) -> Result<alloc::boxed::Box<dyn core::any::Any>, rasn::error::DecodeError> {
            let value: TestBits = codec.decode_from_binary(bytes)?;
            Ok(alloc::boxed::Box::new(value))
        }
        fn encode_TestBits(any: &dyn core::any::Any, codec: rasn::Codec,) -> Result<alloc::vec::Vec<u8>, rasn::error::EncodeError> {
            let value = any.downcast_ref::<TestBits>().ok_or_else(|| {
                rasn::error::EncodeError::from_kind(rasn::error::EncodeErrorKind::Custom {
                    msg: alloc::format!("Type mismatch: expected {}", stringify!(TestBits)),
                }, codec,)
            })?;
            codec.encode_to_binary(value)
        }
        fn clone_TestBits(any: &dyn core::any::Any) -> alloc::boxed::Box<dyn core::any::Any> {
            let value = any.downcast_ref::<TestBits>().expect("Type mismatch in clone_fn");
            alloc::boxed::Box::new(value.clone())
        }
        inventory::submit!{rasn::types::TypeMetadata{name:stringify!(TestBits),identifier:Some("Test-Bits"),asn_type_name:"BIT STRING",optionality:rasn::types::FieldOptionality::Required,is_extensible:false,constraints:TESTBITS_CONSTRAINTS,fields:None,is_recursive:false,is_extension:false,tag:None,enumerated_identifiers:None,enumerated_discriminants:None,decode_fn:Some(decode_TestBits),encode_fn:Some(encode_TestBits),clone_fn:Some(clone_TestBits),get_field_fn:None,set_field_fn:None,choice_variant_index_fn:None,}}                    }
        "#
);

e2e_pdu!(
    bit_string_strict,
    "Test-Bits ::= BIT STRING SIZE(4)",
    r#" #[derive(AsnType, Metadata, Debug, Clone, Decode, Encode, PartialEq, Eq, Hash)]
        #[rasn(delegate, identifier = "Test-Bits")]
        pub struct TestBits(pub FixedBitString<4usize>);
        const TESTBITS_CONSTRAINTS:&[rasn::types::Constraint]=&[rasn::types::Constraint::Size(rasn::types::constraints::Extensible::new(rasn::types::constraints::Size::new(rasn::types::constraints::Bounded::Single(4usize),)).set_extensible(false),)];
        fn decode_TestBits(bytes: &[u8], codec: rasn::Codec,) -> Result<alloc::boxed::Box<dyn core::any::Any>, rasn::error::DecodeError> {
            let value: TestBits = codec.decode_from_binary(bytes)?;
            Ok(alloc::boxed::Box::new(value))
        }
        fn encode_TestBits(any: &dyn core::any::Any, codec: rasn::Codec,) -> Result<alloc::vec::Vec<u8>, rasn::error::EncodeError> {
            let value = any.downcast_ref::<TestBits>().ok_or_else(|| {
                rasn::error::EncodeError::from_kind(rasn::error::EncodeErrorKind::Custom {
                    msg: alloc::format!("Type mismatch: expected {}", stringify!(TestBits)),
                }, codec,)
            })?;
            codec.encode_to_binary(value)
        }
        fn clone_TestBits(any: &dyn core::any::Any) -> alloc::boxed::Box<dyn core::any::Any> {
            let value = any.downcast_ref::<TestBits>().expect("Type mismatch in clone_fn");
            alloc::boxed::Box::new(value.clone())
        }
        inventory::submit!{rasn::types::TypeMetadata{name:stringify!(TestBits),identifier:Some("Test-Bits"),asn_type_name:"BIT STRING",optionality:rasn::types::FieldOptionality::Required,is_extensible:false,constraints:TESTBITS_CONSTRAINTS,fields:None,is_recursive:false,is_extension:false,tag:None,enumerated_identifiers:None,enumerated_discriminants:None,decode_fn:Some(decode_TestBits),encode_fn:Some(encode_TestBits),clone_fn:Some(clone_TestBits),get_field_fn:None,set_field_fn:None,choice_variant_index_fn:None,}}                                }
        "#
);

e2e_pdu!(
    bit_string_strict_ext,
    "Test-Bits ::= BIT STRING (SIZE(4,...))",
    r#" #[derive(AsnType, Metadata, Debug, Clone, Decode, Encode, PartialEq, Eq, Hash)]
        #[rasn(delegate, identifier = "Test-Bits", size("4", extensible))]
        pub struct TestBits(pub BitString);
        const TESTBITS_CONSTRAINTS:&[rasn::types::Constraint]=&[rasn::types::Constraint::Size(rasn::types::constraints::Extensible::new(rasn::types::constraints::Size::new(rasn::types::constraints::Bounded::Single(4usize),)).set_extensible(true),)];
        fn decode_TestBits(bytes: &[u8], codec: rasn::Codec,) -> Result<alloc::boxed::Box<dyn core::any::Any>, rasn::error::DecodeError> {
            let value: TestBits = codec.decode_from_binary(bytes)?;
            Ok(alloc::boxed::Box::new(value))
        }
        fn encode_TestBits(any: &dyn core::any::Any, codec: rasn::Codec,) -> Result<alloc::vec::Vec<u8>, rasn::error::EncodeError> {
            let value = any.downcast_ref::<TestBits>().ok_or_else(|| {
                rasn::error::EncodeError::from_kind(rasn::error::EncodeErrorKind::Custom {
                    msg: alloc::format!("Type mismatch: expected {}", stringify!(TestBits)),
                }, codec,)
            })?;
            codec.encode_to_binary(value)
        }
        fn clone_TestBits(any: &dyn core::any::Any) -> alloc::boxed::Box<dyn core::any::Any> {
            let value = any.downcast_ref::<TestBits>().expect("Type mismatch in clone_fn");
            alloc::boxed::Box::new(value.clone())
        }
        inventory::submit!{rasn::types::TypeMetadata{name:stringify!(TestBits),identifier:Some("Test-Bits"),asn_type_name:"BIT STRING",optionality:rasn::types::FieldOptionality::Required,is_extensible:false,constraints:TESTBITS_CONSTRAINTS,fields:None,is_recursive:false,is_extension:false,tag:None,enumerated_identifiers:None,enumerated_discriminants:None,decode_fn:Some(decode_TestBits),encode_fn:Some(encode_TestBits),clone_fn:Some(clone_TestBits),get_field_fn:None,set_field_fn:None,choice_variant_index_fn:None,}}                                }
        "#
);

e2e_pdu!(
    bit_string_range,
    r#" Test-Bits ::= BIT STRING (SIZE(4..6))
        test-bits-val Test-Bits ::= '10101'B"#,
    r#" #[derive(AsnType, Metadata, Debug, Clone, Decode, Encode, PartialEq, Eq, Hash)]
        #[rasn(delegate, identifier = "Test-Bits", size("4..=6"))]
        pub struct TestBits(pub BitString);
        const TESTBITS_CONSTRAINTS:&[rasn::types::Constraint]=&[rasn::types::Constraint::Size(rasn::types::constraints::Extensible::new(rasn::types::constraints::Size::new(rasn::types::constraints::Bounded::Range{start:Some(4usize),end:Some(6usize),},)).set_extensible(false),)];
        fn decode_TestBits(bytes: &[u8], codec: rasn::Codec,) -> Result<alloc::boxed::Box<dyn core::any::Any>, rasn::error::DecodeError> {
            let value: TestBits = codec.decode_from_binary(bytes)?;
            Ok(alloc::boxed::Box::new(value))
        }
        fn encode_TestBits(any: &dyn core::any::Any, codec: rasn::Codec,) -> Result<alloc::vec::Vec<u8>, rasn::error::EncodeError> {
            let value = any.downcast_ref::<TestBits>().ok_or_else(|| {
                rasn::error::EncodeError::from_kind(rasn::error::EncodeErrorKind::Custom {
                    msg: alloc::format!("Type mismatch: expected {}", stringify!(TestBits)),
                }, codec,)
            })?;
            codec.encode_to_binary(value)
        }
        fn clone_TestBits(any: &dyn core::any::Any) -> alloc::boxed::Box<dyn core::any::Any> {
            let value = any.downcast_ref::<TestBits>().expect("Type mismatch in clone_fn");
            alloc::boxed::Box::new(value.clone())
        }
        inventory::submit!{rasn::types::TypeMetadata{name:stringify!(TestBits),identifier:Some("Test-Bits"),asn_type_name:"BIT STRING",optionality:rasn::types::FieldOptionality::Required,is_extensible:false,constraints:TESTBITS_CONSTRAINTS,fields:None,is_recursive:false,is_extension:false,tag:None,enumerated_identifiers:None,enumerated_discriminants:None,decode_fn:Some(decode_TestBits),encode_fn:Some(encode_TestBits),clone_fn:Some(clone_TestBits),get_field_fn:None,set_field_fn:None,choice_variant_index_fn:None,}}
        pub static TEST_BITS_VAL: LazyLock<TestBits> = LazyLock::new(||
            TestBits(
                [true,false,true,false,true].into_iter().collect()
            )
        );
        }"#
);

e2e_pdu!(
    bit_string_range_ext,
    r#" Test-Bits ::= BIT STRING (SIZE(4..6,...))
        test-bits-val Test-Bits ::= 'D5'H"#,
    r#" #[derive(AsnType, Metadata, Debug, Clone, Decode, Encode, PartialEq, Eq, Hash)]
        #[rasn(delegate, identifier = "Test-Bits", size("4..=6", extensible))]
        pub struct TestBits(pub BitString);
        const TESTBITS_CONSTRAINTS:&[rasn::types::Constraint]=&[rasn::types::Constraint::Size(rasn::types::constraints::Extensible::new(rasn::types::constraints::Size::new(rasn::types::constraints::Bounded::Range{start:Some(4usize),end:Some(6usize),},)).set_extensible(true),)];
        fn decode_TestBits(bytes: &[u8], codec: rasn::Codec,) -> Result<alloc::boxed::Box<dyn core::any::Any>, rasn::error::DecodeError> {
            let value: TestBits = codec.decode_from_binary(bytes)?;
            Ok(alloc::boxed::Box::new(value))
        }
        fn encode_TestBits(any: &dyn core::any::Any, codec: rasn::Codec,) -> Result<alloc::vec::Vec<u8>, rasn::error::EncodeError> {
            let value = any.downcast_ref::<TestBits>().ok_or_else(|| {
                rasn::error::EncodeError::from_kind(rasn::error::EncodeErrorKind::Custom {
                    msg: alloc::format!("Type mismatch: expected {}", stringify!(TestBits)),
                }, codec,)
            })?;
            codec.encode_to_binary(value)
        }
        fn clone_TestBits(any: &dyn core::any::Any) -> alloc::boxed::Box<dyn core::any::Any> {
            let value = any.downcast_ref::<TestBits>().expect("Type mismatch in clone_fn");
            alloc::boxed::Box::new(value.clone())
        }
        inventory::submit!{rasn::types::TypeMetadata{name:stringify!(TestBits),identifier:Some("Test-Bits"),asn_type_name:"BIT STRING",optionality:rasn::types::FieldOptionality::Required,is_extensible:false,constraints:TESTBITS_CONSTRAINTS,fields:None,is_recursive:false,is_extension:false,tag:None,enumerated_identifiers:None,enumerated_discriminants:None,decode_fn:Some(decode_TestBits),encode_fn:Some(encode_TestBits),clone_fn:Some(clone_TestBits),get_field_fn:None,set_field_fn:None,choice_variant_index_fn:None,}}
        pub static TEST_BITS_VAL: LazyLock<TestBits> = LazyLock::new(|| {
            TestBits(
                [true,true,false,true,false,true,false,true].into_iter().collect(),
            )
        });
        }"#
);

e2e_pdu!(
    octet_string,
    r#" Test-Octets ::= OCTET STRING
        test-octets-val Test-Octets ::= '10101010'B"#,
    r#" #[derive(AsnType, Metadata, Debug, Clone, Decode, Encode, PartialEq, Eq, Hash)]
        #[rasn(delegate, identifier = "Test-Octets")]
        pub struct TestOctets(pub OctetString);
        fn decode_TestOctets(bytes: &[u8], codec: rasn::Codec,) -> Result<alloc::boxed::Box<dyn core::any::Any>, rasn::error::DecodeError> {
            let value: TestOctets = codec.decode_from_binary(bytes)?;
            Ok(alloc::boxed::Box::new(value))
        }
        fn encode_TestOctets(any: &dyn core::any::Any, codec: rasn::Codec,) -> Result<alloc::vec::Vec<u8>, rasn::error::EncodeError> {
            let value = any.downcast_ref::<TestOctets>().ok_or_else(|| {
                rasn::error::EncodeError::from_kind(rasn::error::EncodeErrorKind::Custom {
                    msg: alloc::format!("Type mismatch: expected {}", stringify!(TestOctets)),
                }, codec,)
            })?;
            codec.encode_to_binary(value)
        }
        fn clone_TestOctets(any: &dyn core::any::Any) -> alloc::boxed::Box<dyn core::any::Any> {
            let value = any.downcast_ref::<TestOctets>().expect("Type mismatch in clone_fn");
            alloc::boxed::Box::new(value.clone())
        }
        inventory::submit!{rasn::types::TypeMetadata{name:stringify!(TestOctets),identifier:Some("Test-Octets"),asn_type_name:"OCTET STRING",optionality:rasn::types::FieldOptionality::Required,is_extensible:false,constraints:&[],fields:None,is_recursive:false,is_extension:false,tag:None,enumerated_identifiers:None,enumerated_discriminants:None,decode_fn:Some(decode_TestOctets),encode_fn:Some(encode_TestOctets),clone_fn:Some(clone_TestOctets),get_field_fn:None,set_field_fn:None,choice_variant_index_fn:None,}}
        pub static TEST_OCTETS_VAL: LazyLock<TestOctets> = LazyLock::new(||
            TestOctets(
                <OctetStringasFrom<&'static[u8]>>::from(&[170])
            )
        );
        }"#
);

e2e_pdu!(
    octet_string_value,
    "test-bytes OCTET STRING ::= 'FF'H",
    r#" pub static TEST_BYTES: LazyLock<OctetString> = LazyLock::new(|| <OctetString as From<&'static[u8]>>::from(&[255]));}
        "#
);

e2e_pdu!(
    octet_string_value_binary,
    "test-bytes OCTET STRING ::= '11111111'B",
    r#"pub static TEST_BYTES: LazyLock<OctetString> = LazyLock::new(|| <OctetString as From<&'static[u8]>>::from(&[255]));}
        "#
);

e2e_pdu!(
    octet_string_strict,
    "Test-Octets ::= OCTET STRING SIZE(4)",
    r#" #[derive(AsnType, Metadata, Debug, Clone, Decode, Encode, PartialEq, Eq, Hash)]
        #[rasn(delegate, identifier = "Test-Octets")]
        pub struct TestOctets(pub FixedOctetString<4usize>);
        const TESTOCTETS_CONSTRAINTS:&[rasn::types::Constraint]=&[rasn::types::Constraint::Size(rasn::types::constraints::Extensible::new(rasn::types::constraints::Size::new(rasn::types::constraints::Bounded::Single(4usize),)).set_extensible(false),)];
        fn decode_TestOctets(bytes: &[u8], codec: rasn::Codec,) -> Result<alloc::boxed::Box<dyn core::any::Any>, rasn::error::DecodeError> {
            let value: TestOctets = codec.decode_from_binary(bytes)?;
            Ok(alloc::boxed::Box::new(value))
        }
        fn encode_TestOctets(any: &dyn core::any::Any, codec: rasn::Codec,) -> Result<alloc::vec::Vec<u8>, rasn::error::EncodeError> {
            let value = any.downcast_ref::<TestOctets>().ok_or_else(|| {
                rasn::error::EncodeError::from_kind(rasn::error::EncodeErrorKind::Custom {
                    msg: alloc::format!("Type mismatch: expected {}", stringify!(TestOctets)),
                }, codec,)
            })?;
            codec.encode_to_binary(value)
        }
        fn clone_TestOctets(any: &dyn core::any::Any) -> alloc::boxed::Box<dyn core::any::Any> {
            let value = any.downcast_ref::<TestOctets>().expect("Type mismatch in clone_fn");
            alloc::boxed::Box::new(value.clone())
        }
        inventory::submit!{rasn::types::TypeMetadata{name:stringify!(TestOctets),identifier:Some("Test-Octets"),asn_type_name:"OCTETSTRING",optionality:rasn::types::FieldOptionality::Required,is_extensible:false,constraints:TESTOCTETS_CONSTRAINTS,fields:None,is_recursive:false,is_extension:false,tag:None,enumerated_identifiers:None,enumerated_discriminants:None,decode_fn:Some(decode_TestOctets),encode_fn:Some(encode_TestOctets),clone_fn:Some(clone_TestOctets),get_field_fn:None,set_field_fn:None,choice_variant_index_fn:None,}}                                }
        "#
);

e2e_pdu!(
    octet_string_strict_ext,
    "Test-Octets ::= OCTET STRING (SIZE(4,...))",
    r#" #[derive(AsnType, Metadata, Debug, Clone, Decode, Encode, PartialEq, Eq, Hash)]
        #[rasn(delegate, identifier = "Test-Octets", size("4", extensible))]
        pub struct TestOctets(pub OctetString);
        const TESTOCTETS_CONSTRAINTS:&[rasn::types::Constraint]=&[rasn::types::Constraint::Size(rasn::types::constraints::Extensible::new(rasn::types::constraints::Size::new(rasn::types::constraints::Bounded::Single(4usize),)).set_extensible(true),)];
        fn decode_TestOctets(bytes: &[u8], codec: rasn::Codec,) -> Result<alloc::boxed::Box<dyn core::any::Any>, rasn::error::DecodeError> {
            let value: TestOctets = codec.decode_from_binary(bytes)?;
            Ok(alloc::boxed::Box::new(value))
        }
        fn encode_TestOctets(any: &dyn core::any::Any, codec: rasn::Codec,) -> Result<alloc::vec::Vec<u8>, rasn::error::EncodeError> {
            let value = any.downcast_ref::<TestOctets>().ok_or_else(|| {
                rasn::error::EncodeError::from_kind(rasn::error::EncodeErrorKind::Custom {
                    msg: alloc::format!("Type mismatch: expected {}", stringify!(TestOctets)),
                }, codec,)
            })?;
            codec.encode_to_binary(value)
        }
        fn clone_TestOctets(any: &dyn core::any::Any) -> alloc::boxed::Box<dyn core::any::Any> {
            let value = any.downcast_ref::<TestOctets>().expect("Type mismatch in clone_fn");
            alloc::boxed::Box::new(value.clone())
        }
        inventory::submit!{rasn::types::TypeMetadata{name:stringify!(TestOctets),identifier:Some("Test-Octets"),asn_type_name:"OCTETSTRING",optionality:rasn::types::FieldOptionality::Required,is_extensible:false,constraints:TESTOCTETS_CONSTRAINTS,fields:None,is_recursive:false,is_extension:false,tag:None,enumerated_identifiers:None,enumerated_discriminants:None,decode_fn:Some(decode_TestOctets),encode_fn:Some(encode_TestOctets),clone_fn:Some(clone_TestOctets),get_field_fn:None,set_field_fn:None,choice_variant_index_fn:None,}}                                }
        "#
);

e2e_pdu!(
    octet_string_range,
    r#" Test-Octets ::= OCTET STRING (SIZE(4..6))
        test-octets-val Test-Octets ::= 'FF010201FF'H"#,
    r#" #[derive(AsnType, Metadata, Debug, Clone, Decode, Encode, PartialEq, Eq, Hash)]
        #[rasn(delegate, identifier = "Test-Octets", size("4..=6"))]
        pub struct TestOctets(pub OctetString);
        const TESTOCTETS_CONSTRAINTS:&[rasn::types::Constraint]=&[rasn::types::Constraint::Size(rasn::types::constraints::Extensible::new(rasn::types::constraints::Size::new(rasn::types::constraints::Bounded::Range{start:Some(4usize),end:Some(6usize),},)).set_extensible(false),)];
        fn decode_TestOctets(bytes: &[u8], codec: rasn::Codec,) -> Result<alloc::boxed::Box<dyn core::any::Any>, rasn::error::DecodeError> {
            let value: TestOctets = codec.decode_from_binary(bytes)?;
            Ok(alloc::boxed::Box::new(value))
        }
        fn encode_TestOctets(any: &dyn core::any::Any, codec: rasn::Codec,) -> Result<alloc::vec::Vec<u8>, rasn::error::EncodeError> {
            let value = any.downcast_ref::<TestOctets>().ok_or_else(|| {
                rasn::error::EncodeError::from_kind(rasn::error::EncodeErrorKind::Custom {
                    msg: alloc::format!("Type mismatch: expected {}", stringify!(TestOctets)),
                }, codec,)
            })?;
            codec.encode_to_binary(value)
        }
        fn clone_TestOctets(any: &dyn core::any::Any) -> alloc::boxed::Box<dyn core::any::Any> {
            let value = any.downcast_ref::<TestOctets>().expect("Type mismatch in clone_fn");
            alloc::boxed::Box::new(value.clone())
        }
        inventory::submit!{rasn::types::TypeMetadata{name:stringify!(TestOctets),identifier:Some("Test-Octets"),asn_type_name:"OCTETSTRING",optionality:rasn::types::FieldOptionality::Required,is_extensible:false,constraints:TESTOCTETS_CONSTRAINTS,fields:None,is_recursive:false,is_extension:false,tag:None,enumerated_identifiers:None,enumerated_discriminants:None,decode_fn:Some(decode_TestOctets),encode_fn:Some(encode_TestOctets),clone_fn:Some(clone_TestOctets),get_field_fn:None,set_field_fn:None,choice_variant_index_fn:None,}}
        pub static TEST_OCTETS_VAL: LazyLock<TestOctets> = LazyLock::new(|| {
            TestOctets(
                <OctetString as From<&'static[u8]>>::from(&[255, 1, 2, 1, 255,])
            )
        });
        }"#
);

e2e_pdu!(
    octet_string_range_ext,
    r#" Test-Octets ::= OCTET STRING SIZE(4..6,...)
        test-octets-val Test-Octets ::= 'FF010201FF2EDD60'H"#,
    r#" #[derive(AsnType, Metadata, Debug, Clone, Decode, Encode, PartialEq, Eq, Hash)]
        #[rasn(delegate, identifier = "Test-Octets", size("4..=6", extensible))]
        pub struct TestOctets(pub OctetString);
        const TESTOCTETS_CONSTRAINTS:&[rasn::types::Constraint]=&[rasn::types::Constraint::Size(rasn::types::constraints::Extensible::new(rasn::types::constraints::Size::new(rasn::types::constraints::Bounded::Range{start:Some(4usize),end:Some(6usize),},)).set_extensible(true),)];
        fn decode_TestOctets(bytes: &[u8], codec: rasn::Codec,) -> Result<alloc::boxed::Box<dyn core::any::Any>, rasn::error::DecodeError> {
            let value: TestOctets = codec.decode_from_binary(bytes)?;
            Ok(alloc::boxed::Box::new(value))
        }
        fn encode_TestOctets(any: &dyn core::any::Any, codec: rasn::Codec,) -> Result<alloc::vec::Vec<u8>, rasn::error::EncodeError> {
            let value = any.downcast_ref::<TestOctets>().ok_or_else(|| {
                rasn::error::EncodeError::from_kind(rasn::error::EncodeErrorKind::Custom {
                    msg: alloc::format!("Type mismatch: expected {}", stringify!(TestOctets)),
                }, codec,)
            })?;
            codec.encode_to_binary(value)
        }
        fn clone_TestOctets(any: &dyn core::any::Any) -> alloc::boxed::Box<dyn core::any::Any> {
            let value = any.downcast_ref::<TestOctets>().expect("Type mismatch in clone_fn");
            alloc::boxed::Box::new(value.clone())
        }
        inventory::submit!{rasn::types::TypeMetadata{name:stringify!(TestOctets),identifier:Some("Test-Octets"),asn_type_name:"OCTETSTRING",optionality:rasn::types::FieldOptionality::Required,is_extensible:false,constraints:TESTOCTETS_CONSTRAINTS,fields:None,is_recursive:false,is_extension:false,tag:None,enumerated_identifiers:None,enumerated_discriminants:None,decode_fn:Some(decode_TestOctets),encode_fn:Some(encode_TestOctets),clone_fn:Some(clone_TestOctets),get_field_fn:None,set_field_fn:None,choice_variant_index_fn:None,}}
        pub static TEST_OCTETS_VAL: LazyLock<TestOctets> = LazyLock::new(|| {
            TestOctets(
                <OctetString as From<&'static[u8]>>::from(&[255, 1, 2, 1, 255, 46, 221, 96,])
            )
        });
        }"#
);

e2e_pdu!(
    enumerated,
    r#" Test-Enum ::= ENUMERATED {
            test-1,
            test-2(7)
        }
        test-enum-val Test-Enum ::= test-2          "#,
    r#" #[derive(AsnType, Metadata, Debug, Clone, Decode, Encode, PartialEq, Eq, Hash, Copy)]
        #[rasn(enumerated, identifier = "Test-Enum")]
        pub enum TestEnum {
            #[rasn(identifier = "test-1")]
            test_1 = 0,
            #[rasn(identifier = "test-2")]
            test_2 = 7,
        }
        const TESTENUM_ENUM_DISCRIMINANTS: &[isize] = &[0isize, 7isize];
        fn decode_TestEnum(bytes: &[u8], codec: rasn::Codec,) -> Result<alloc::boxed::Box<dyn core::any::Any>, rasn::error::DecodeError> {
            let value: TestEnum = codec.decode_from_binary(bytes)?;
            Ok(alloc::boxed::Box::new(value))
        }
        fn encode_TestEnum(any: &dyn core::any::Any, codec: rasn::Codec,) -> Result<alloc::vec::Vec<u8>, rasn::error::EncodeError> {
            let value = any.downcast_ref::<TestEnum>().ok_or_else(|| {
                rasn::error::EncodeError::from_kind(rasn::error::EncodeErrorKind::Custom {
                    msg: alloc::format!("Type mismatch: expected {}", stringify!(TestEnum)),
                }, codec,)
            })?;
            codec.encode_to_binary(value)
        }
        fn clone_TestEnum(any: &dyn core::any::Any) -> alloc::boxed::Box<dyn core::any::Any> {
            let value = any.downcast_ref::<TestEnum>().expect("Type mismatch in clone_fn");
            alloc::boxed::Box::new(value.clone())
        }
        inventory::submit!{rasn::types::TypeMetadata{name:stringify!(TestEnum),identifier:Some("Test-Enum"),asn_type_name:"ENUMERATED",optionality:rasn::types::FieldOptionality::Required,is_extensible:false,constraints:&[],fields:None,is_recursive:false,is_extension:false,tag:None,enumerated_identifiers:Some(<TestEnumasrasn::types::Enumerated>::IDENTIFIERS),enumerated_discriminants:Some(TESTENUM_ENUM_DISCRIMINANTS),decode_fn:Some(decode_TestEnum),encode_fn:Some(encode_TestEnum),clone_fn:Some(clone_TestEnum),get_field_fn:None,set_field_fn:None,choice_variant_index_fn:None,}}
        pub const TEST_ENUM_VAL: TestEnum = TestEnum::test_2;
        }"#
);

e2e_pdu!(
    enumerated_negative,
    r#" Test-Enum ::= ENUMERATED {
            test-1(3),
            test-2(-7)
        }
        test-enum-val Test-Enum ::= test-2          "#,
    r#" #[derive(AsnType, Metadata, Debug, Clone, Decode, Encode, PartialEq, Eq, Hash, Copy)]
        #[rasn(enumerated, identifier = "Test-Enum")]
        pub enum TestEnum {
            #[rasn(identifier = "test-1")]
            test_1 = 3,
            #[rasn(identifier = "test-2")]
            test_2 = -7,
        }
        const TESTENUM_ENUM_DISCRIMINANTS: &[isize] = &[3isize, -7isize];
        fn decode_TestEnum(bytes: &[u8], codec: rasn::Codec,) -> Result<alloc::boxed::Box<dyn core::any::Any>, rasn::error::DecodeError> {
            let value: TestEnum = codec.decode_from_binary(bytes)?;
            Ok(alloc::boxed::Box::new(value))
        }
        fn encode_TestEnum(any: &dyn core::any::Any, codec: rasn::Codec,) -> Result<alloc::vec::Vec<u8>, rasn::error::EncodeError> {
            let value = any.downcast_ref::<TestEnum>().ok_or_else(|| {
                rasn::error::EncodeError::from_kind(rasn::error::EncodeErrorKind::Custom {
                    msg: alloc::format!("Type mismatch: expected {}", stringify!(TestEnum)),
                }, codec,)
            })?;
            codec.encode_to_binary(value)
        }
        fn clone_TestEnum(any: &dyn core::any::Any) -> alloc::boxed::Box<dyn core::any::Any> {
            let value = any.downcast_ref::<TestEnum>().expect("Type mismatch in clone_fn");
            alloc::boxed::Box::new(value.clone())
        }
        inventory::submit!{rasn::types::TypeMetadata{name:stringify!(TestEnum),identifier:Some("Test-Enum"),asn_type_name:"ENUMERATED",optionality:rasn::types::FieldOptionality::Required,is_extensible:false,constraints:&[],fields:None,is_recursive:false,is_extension:false,tag:None,enumerated_identifiers:Some(<TestEnumasrasn::types::Enumerated>::IDENTIFIERS),enumerated_discriminants:Some(TESTENUM_ENUM_DISCRIMINANTS),decode_fn:Some(decode_TestEnum),encode_fn:Some(encode_TestEnum),clone_fn:Some(clone_TestEnum),get_field_fn:None,set_field_fn:None,choice_variant_index_fn:None,}}
        pub const TEST_ENUM_VAL: TestEnum = TestEnum::test_2;
        }"#
);

e2e_pdu!(
    empty_enumerated,
    r#" Test-Enum ::= ENUMERATED {
        }                           "#,
    r#" #[derive(AsnType, Metadata, Debug, Clone, Decode, Encode, PartialEq, Eq, Hash, Copy)]
        #[rasn(enumerated, identifier = "Test-Enum")]
        pub enum TestEnum {
        }
        const TESTENUM_ENUM_DISCRIMINANTS: &[isize] = &[];
        fn decode_TestEnum(bytes: &[u8], codec: rasn::Codec,) -> Result<alloc::boxed::Box<dyn core::any::Any>, rasn::error::DecodeError> {
            let value: TestEnum = codec.decode_from_binary(bytes)?;
            Ok(alloc::boxed::Box::new(value))
        }
        fn encode_TestEnum(any: &dyn core::any::Any, codec: rasn::Codec,) -> Result<alloc::vec::Vec<u8>, rasn::error::EncodeError> {
            let value = any.downcast_ref::<TestEnum>().ok_or_else(|| {
                rasn::error::EncodeError::from_kind(rasn::error::EncodeErrorKind::Custom {
                    msg: alloc::format!("Type mismatch: expected {}", stringify!(TestEnum)),
                }, codec,)
            })?;
            codec.encode_to_binary(value)
        }
        fn clone_TestEnum(any: &dyn core::any::Any) -> alloc::boxed::Box<dyn core::any::Any> {
            let value = any.downcast_ref::<TestEnum>().expect("Type mismatch in clone_fn");
            alloc::boxed::Box::new(value.clone())
        }
        inventory::submit!{rasn::types::TypeMetadata{name:stringify!(TestEnum),identifier:Some("Test-Enum"),asn_type_name:"ENUMERATED",optionality:rasn::types::FieldOptionality::Required,is_extensible:false,constraints:&[],fields:None,is_recursive:false,is_extension:false,tag:None,enumerated_identifiers:Some(<TestEnumasrasn::types::Enumerated>::IDENTIFIERS),enumerated_discriminants:Some(TESTENUM_ENUM_DISCRIMINANTS),decode_fn:Some(decode_TestEnum),encode_fn:Some(encode_TestEnum),clone_fn:Some(clone_TestEnum),get_field_fn:None,set_field_fn:None,choice_variant_index_fn:None,}}                                              }
        "#
);

e2e_pdu!(
    extended_enumerated,
    r#" Test-Enum ::= ENUMERATED {
            test-1,
            ...,
            test-2(7),
        }
        test-enum-val Test-Enum ::= test-2          "#,
    r#" #[derive(AsnType, Metadata, Debug, Clone, Decode, Encode, PartialEq, Eq, Hash, Copy)]
        #[rasn(enumerated, identifier = "Test-Enum")]
        #[non_exhaustive]
        pub enum TestEnum {
            #[rasn(identifier = "test-1")]
            test_1 = 0,
            #[rasn(extension_addition, identifier = "test-2")]
            test_2 = 7,
        }
        const TESTENUM_ENUM_DISCRIMINANTS: &[isize] = &[0isize, 7isize];
        fn decode_TestEnum(bytes: &[u8], codec: rasn::Codec,) -> Result<alloc::boxed::Box<dyn core::any::Any>, rasn::error::DecodeError> {
            let value: TestEnum = codec.decode_from_binary(bytes)?;
            Ok(alloc::boxed::Box::new(value))
        }
        fn encode_TestEnum(any: &dyn core::any::Any, codec: rasn::Codec,) -> Result<alloc::vec::Vec<u8>, rasn::error::EncodeError> {
            let value = any.downcast_ref::<TestEnum>().ok_or_else(|| {
                rasn::error::EncodeError::from_kind(rasn::error::EncodeErrorKind::Custom {
                    msg: alloc::format!("Type mismatch: expected {}", stringify!(TestEnum)),
                }, codec,)
            })?;
            codec.encode_to_binary(value)
        }
        fn clone_TestEnum(any: &dyn core::any::Any) -> alloc::boxed::Box<dyn core::any::Any> {
            let value = any.downcast_ref::<TestEnum>().expect("Type mismatch in clone_fn");
            alloc::boxed::Box::new(value.clone())
        }
        inventory::submit!{rasn::types::TypeMetadata{name:stringify!(TestEnum),identifier:Some("Test-Enum"),asn_type_name:"ENUMERATED",optionality:rasn::types::FieldOptionality::Required,is_extensible:true,constraints:&[],fields:None,is_recursive:false,is_extension:false,tag:None,enumerated_identifiers:Some(<TestEnumasrasn::types::Enumerated>::IDENTIFIERS),enumerated_discriminants:Some(TESTENUM_ENUM_DISCRIMINANTS),decode_fn:Some(decode_TestEnum),encode_fn:Some(encode_TestEnum),clone_fn:Some(clone_TestEnum),get_field_fn:None,set_field_fn:None,choice_variant_index_fn:None,}}
        pub const TEST_ENUM_VAL: TestEnum = TestEnum::test_2;
        }"#
);

// REAL Types are currently not supported by rasn

e2e_pdu!(
    bmp,
    r#" Test-String ::= BMPString
        test-string-val Test-String ::= "012345""#,
    r#" #[derive(AsnType, Metadata, Debug, Clone, Decode, Encode, PartialEq, Eq, Hash)]
        #[rasn(delegate, identifier = "Test-String")]
        pub struct TestString(pub BmpString);
        fn decode_TestString(bytes: &[u8], codec: rasn::Codec,) -> Result<alloc::boxed::Box<dyn core::any::Any>, rasn::error::DecodeError> {
            let value: TestString = codec.decode_from_binary(bytes)?;
            Ok(alloc::boxed::Box::new(value))
        }
        fn encode_TestString(any: &dyn core::any::Any, codec: rasn::Codec,) -> Result<alloc::vec::Vec<u8>, rasn::error::EncodeError> {
            let value = any.downcast_ref::<TestString>().ok_or_else(|| {
                rasn::error::EncodeError::from_kind(rasn::error::EncodeErrorKind::Custom {
                    msg: alloc::format!("Type mismatch: expected {}", stringify!(TestString)),
                }, codec,)
            })?;
            codec.encode_to_binary(value)
        }
        fn clone_TestString(any: &dyn core::any::Any) -> alloc::boxed::Box<dyn core::any::Any> {
            let value = any.downcast_ref::<TestString>().expect("Type mismatch in clone_fn");
            alloc::boxed::Box::new(value.clone())
        }
        inventory::submit!{rasn::types::TypeMetadata{name:stringify!(TestString),identifier:Some("Test-String"),asn_type_name:"BMPString",optionality:rasn::types::FieldOptionality::Required,is_extensible:false,constraints:&[],fields:None,is_recursive:false,is_extension:false,tag:None,enumerated_identifiers:None,enumerated_discriminants:None,decode_fn:Some(decode_TestString),encode_fn:Some(encode_TestString),clone_fn:Some(clone_TestString),get_field_fn:None,set_field_fn:None,choice_variant_index_fn:None,}}
        pub static TEST_STRING_VAL: LazyLock<TestString> = LazyLock::new(||
            TestString(BmpString::try_from("012345").unwrap())
        );
        }"#
);
e2e_pdu!(
    bmp_strict,
    r#" Test-String ::= BMPString SIZE (4)
        test-string-val Test-String ::= "012345""#,
    r#" #[derive(AsnType, Metadata, Debug, Clone, Decode, Encode, PartialEq, Eq, Hash)]
        #[rasn(delegate, identifier = "Test-String", size("4"))]
        pub struct TestString(pub BmpString);
        const TESTSTRING_CONSTRAINTS:&[rasn::types::Constraint]=&[rasn::types::Constraint::Size(rasn::types::constraints::Extensible::new(rasn::types::constraints::Size::new(rasn::types::constraints::Bounded::Single(4usize),)).set_extensible(false),)];
        fn decode_TestString(bytes: &[u8], codec: rasn::Codec,) -> Result<alloc::boxed::Box<dyn core::any::Any>, rasn::error::DecodeError> {
            let value: TestString = codec.decode_from_binary(bytes)?;
            Ok(alloc::boxed::Box::new(value))
        }
        fn encode_TestString(any: &dyn core::any::Any, codec: rasn::Codec,) -> Result<alloc::vec::Vec<u8>, rasn::error::EncodeError> {
            let value = any.downcast_ref::<TestString>().ok_or_else(|| {
                rasn::error::EncodeError::from_kind(rasn::error::EncodeErrorKind::Custom {
                    msg: alloc::format!("Type mismatch: expected {}", stringify!(TestString)),
                }, codec,)
            })?;
            codec.encode_to_binary(value)
        }
        fn clone_TestString(any: &dyn core::any::Any) -> alloc::boxed::Box<dyn core::any::Any> {
            let value = any.downcast_ref::<TestString>().expect("Type mismatch in clone_fn");
            alloc::boxed::Box::new(value.clone())
        }
        inventory::submit!{rasn::types::TypeMetadata{name:stringify!(TestString),identifier:Some("Test-String"),asn_type_name:"BMPString",optionality:rasn::types::FieldOptionality::Required,is_extensible:false,constraints:TESTSTRING_CONSTRAINTS,fields:None,is_recursive:false,is_extension:false,tag:None,enumerated_identifiers:None,enumerated_discriminants:None,decode_fn:Some(decode_TestString),encode_fn:Some(encode_TestString),clone_fn:Some(clone_TestString),get_field_fn:None,set_field_fn:None,choice_variant_index_fn:None,}}
        pub static TEST_STRING_VAL: LazyLock<TestString> = LazyLock::new(||
            TestString(
                BmpString::try_from("012345").unwrap()
            )
        );
        }"#
);

e2e_pdu!(
    bmp_strict_ext,
    r#" Test-String ::= BMPString SIZE (4,...)
        test-string-val Test-String ::= "012345""#,
    r#" #[derive(AsnType, Metadata, Debug, Clone, Decode, Encode, PartialEq, Eq, Hash)]
        #[rasn(delegate, identifier = "Test-String", size("4", extensible))]
        pub struct TestString(pub BmpString);
        const TESTSTRING_CONSTRAINTS:&[rasn::types::Constraint]=&[rasn::types::Constraint::Size(rasn::types::constraints::Extensible::new(rasn::types::constraints::Size::new(rasn::types::constraints::Bounded::Single(4usize),)).set_extensible(true),)];
        fn decode_TestString(bytes: &[u8], codec: rasn::Codec,) -> Result<alloc::boxed::Box<dyn core::any::Any>, rasn::error::DecodeError> {
            let value: TestString = codec.decode_from_binary(bytes)?;
            Ok(alloc::boxed::Box::new(value))
        }
        fn encode_TestString(any: &dyn core::any::Any, codec: rasn::Codec,) -> Result<alloc::vec::Vec<u8>, rasn::error::EncodeError> {
            let value = any.downcast_ref::<TestString>().ok_or_else(|| {
                rasn::error::EncodeError::from_kind(rasn::error::EncodeErrorKind::Custom {
                    msg: alloc::format!("Type mismatch: expected {}", stringify!(TestString)),
                }, codec,)
            })?;
            codec.encode_to_binary(value)
        }
        fn clone_TestString(any: &dyn core::any::Any) -> alloc::boxed::Box<dyn core::any::Any> {
            let value = any.downcast_ref::<TestString>().expect("Type mismatch in clone_fn");
            alloc::boxed::Box::new(value.clone())
        }
        inventory::submit!{rasn::types::TypeMetadata{name:stringify!(TestString),identifier:Some("Test-String"),asn_type_name:"BMPString",optionality:rasn::types::FieldOptionality::Required,is_extensible:false,constraints:TESTSTRING_CONSTRAINTS,fields:None,is_recursive:false,is_extension:false,tag:None,enumerated_identifiers:None,enumerated_discriminants:None,decode_fn:Some(decode_TestString),encode_fn:Some(encode_TestString),clone_fn:Some(clone_TestString),get_field_fn:None,set_field_fn:None,choice_variant_index_fn:None,}}
        pub static TEST_STRING_VAL: LazyLock<TestString> = LazyLock::new(||
            TestString(
                BmpString::try_from("012345").unwrap()
            )
        );
        }"#
);

e2e_pdu!(
    bmp_range,
    r#" Test-String ::= BMPString SIZE (4..6)
        test-string-val Test-String ::= "012345""#,
    r#" #[derive(AsnType, Metadata, Debug, Clone, Decode, Encode, PartialEq, Eq, Hash)]
        #[rasn(delegate, identifier = "Test-String", size("4..=6"))]
        pub struct TestString(pub BmpString);
        const TESTSTRING_CONSTRAINTS:&[rasn::types::Constraint]=&[rasn::types::Constraint::Size(rasn::types::constraints::Extensible::new(rasn::types::constraints::Size::new(rasn::types::constraints::Bounded::Range{start:Some(4usize),end:Some(6usize),},)).set_extensible(false),)];
        fn decode_TestString(bytes: &[u8], codec: rasn::Codec,) -> Result<alloc::boxed::Box<dyn core::any::Any>, rasn::error::DecodeError> {
            let value: TestString = codec.decode_from_binary(bytes)?;
            Ok(alloc::boxed::Box::new(value))
        }
        fn encode_TestString(any: &dyn core::any::Any, codec: rasn::Codec,) -> Result<alloc::vec::Vec<u8>, rasn::error::EncodeError> {
            let value = any.downcast_ref::<TestString>().ok_or_else(|| {
                rasn::error::EncodeError::from_kind(rasn::error::EncodeErrorKind::Custom {
                    msg: alloc::format!("Type mismatch: expected {}", stringify!(TestString)),
                }, codec,)
            })?;
            codec.encode_to_binary(value)
        }
        fn clone_TestString(any: &dyn core::any::Any) -> alloc::boxed::Box<dyn core::any::Any> {
            let value = any.downcast_ref::<TestString>().expect("Type mismatch in clone_fn");
            alloc::boxed::Box::new(value.clone())
        }
        inventory::submit!{rasn::types::TypeMetadata{name:stringify!(TestString),identifier:Some("Test-String"),asn_type_name:"BMPString",optionality:rasn::types::FieldOptionality::Required,is_extensible:false,constraints:TESTSTRING_CONSTRAINTS,fields:None,is_recursive:false,is_extension:false,tag:None,enumerated_identifiers:None,enumerated_discriminants:None,decode_fn:Some(decode_TestString),encode_fn:Some(encode_TestString),clone_fn:Some(clone_TestString),get_field_fn:None,set_field_fn:None,choice_variant_index_fn:None,}}
        pub static TEST_STRING_VAL: LazyLock<TestString> = LazyLock::new(||
            TestString(
                BmpString::try_from("012345").unwrap()
            )
        );
        }"#
);

e2e_pdu!(
    bmp_range_ext,
    r#" Test-String ::= BMPString SIZE (4..6,...)
        test-string-val Test-String ::= "012345""#,
    r#" #[derive(AsnType, Metadata, Debug, Clone, Decode, Encode, PartialEq, Eq, Hash)]
        #[rasn(delegate, identifier = "Test-String", size("4..=6", extensible))]
        pub struct TestString(pub BmpString);
        const TESTSTRING_CONSTRAINTS:&[rasn::types::Constraint]=&[rasn::types::Constraint::Size(rasn::types::constraints::Extensible::new(rasn::types::constraints::Size::new(rasn::types::constraints::Bounded::Range{start:Some(4usize),end:Some(6usize),},)).set_extensible(true),)];
        fn decode_TestString(bytes: &[u8], codec: rasn::Codec,) -> Result<alloc::boxed::Box<dyn core::any::Any>, rasn::error::DecodeError> {
            let value: TestString = codec.decode_from_binary(bytes)?;
            Ok(alloc::boxed::Box::new(value))
        }
        fn encode_TestString(any: &dyn core::any::Any, codec: rasn::Codec,) -> Result<alloc::vec::Vec<u8>, rasn::error::EncodeError> {
            let value = any.downcast_ref::<TestString>().ok_or_else(|| {
                rasn::error::EncodeError::from_kind(rasn::error::EncodeErrorKind::Custom {
                    msg: alloc::format!("Type mismatch: expected {}", stringify!(TestString)),
                }, codec,)
            })?;
            codec.encode_to_binary(value)
        }
        fn clone_TestString(any: &dyn core::any::Any) -> alloc::boxed::Box<dyn core::any::Any> {
            let value = any.downcast_ref::<TestString>().expect("Type mismatch in clone_fn");
            alloc::boxed::Box::new(value.clone())
        }
        inventory::submit!{rasn::types::TypeMetadata{name:stringify!(TestString),identifier:Some("Test-String"),asn_type_name:"BMPString",optionality:rasn::types::FieldOptionality::Required,is_extensible:false,constraints:TESTSTRING_CONSTRAINTS,fields:None,is_recursive:false,is_extension:false,tag:None,enumerated_identifiers:None,enumerated_discriminants:None,decode_fn:Some(decode_TestString),encode_fn:Some(encode_TestString),clone_fn:Some(clone_TestString),get_field_fn:None,set_field_fn:None,choice_variant_index_fn:None,}}
        pub static TEST_STRING_VAL: LazyLock<TestString> = LazyLock::new(||
            TestString(
                BmpString::try_from("012345").unwrap()
            )
        );
        }"#
);

e2e_pdu!(
    numeric,
    r#" Test-String ::= NumericString
        test-string-val Test-String ::= "012345""#,
    r#" #[derive(AsnType, Metadata, Debug, Clone, Decode, Encode, PartialEq, Eq, Hash)]
        #[rasn(delegate, identifier = "Test-String")]
        pub struct TestString(pub NumericString);
        fn decode_TestString(bytes: &[u8], codec: rasn::Codec,) -> Result<alloc::boxed::Box<dyn core::any::Any>, rasn::error::DecodeError> {
            let value: TestString = codec.decode_from_binary(bytes)?;
            Ok(alloc::boxed::Box::new(value))
        }
        fn encode_TestString(any: &dyn core::any::Any, codec: rasn::Codec,) -> Result<alloc::vec::Vec<u8>, rasn::error::EncodeError> {
            let value = any.downcast_ref::<TestString>().ok_or_else(|| {
                rasn::error::EncodeError::from_kind(rasn::error::EncodeErrorKind::Custom {
                    msg: alloc::format!("Type mismatch: expected {}", stringify!(TestString)),
                }, codec,)
            })?;
            codec.encode_to_binary(value)
        }
        fn clone_TestString(any: &dyn core::any::Any) -> alloc::boxed::Box<dyn core::any::Any> {
            let value = any.downcast_ref::<TestString>().expect("Type mismatch in clone_fn");
            alloc::boxed::Box::new(value.clone())
        }
        inventory::submit!{rasn::types::TypeMetadata{name:stringify!(TestString),identifier:Some("Test-String"),asn_type_name:"NumericString",optionality:rasn::types::FieldOptionality::Required,is_extensible:false,constraints:&[],fields:None,is_recursive:false,is_extension:false,tag:None,enumerated_identifiers:None,enumerated_discriminants:None,decode_fn:Some(decode_TestString),encode_fn:Some(encode_TestString),clone_fn:Some(clone_TestString),get_field_fn:None,set_field_fn:None,choice_variant_index_fn:None,}}
        pub static TEST_STRING_VAL: LazyLock<TestString> = LazyLock::new(||
            TestString(
                NumericString::try_from("012345").unwrap()
            )
        );
        }"#
);
e2e_pdu!(
    numeric_strict,
    r#" Test-String ::= NumericString SIZE (4)
        test-string-val Test-String ::= "012345""#,
    r#" #[derive(AsnType, Metadata, Debug, Clone, Decode, Encode, PartialEq, Eq, Hash)]
        #[rasn(delegate, identifier = "Test-String", size("4"))]
        pub struct TestString(pub NumericString);
        const TESTSTRING_CONSTRAINTS:&[rasn::types::Constraint]=&[rasn::types::Constraint::Size(rasn::types::constraints::Extensible::new(rasn::types::constraints::Size::new(rasn::types::constraints::Bounded::Single(4usize),)).set_extensible(false),)];
        fn decode_TestString(bytes: &[u8], codec: rasn::Codec,) -> Result<alloc::boxed::Box<dyn core::any::Any>, rasn::error::DecodeError> {
            let value: TestString = codec.decode_from_binary(bytes)?;
            Ok(alloc::boxed::Box::new(value))
        }
        fn encode_TestString(any: &dyn core::any::Any, codec: rasn::Codec,) -> Result<alloc::vec::Vec<u8>, rasn::error::EncodeError> {
            let value = any.downcast_ref::<TestString>().ok_or_else(|| {
                rasn::error::EncodeError::from_kind(rasn::error::EncodeErrorKind::Custom {
                    msg: alloc::format!("Type mismatch: expected {}", stringify!(TestString)),
                }, codec,)
            })?;
            codec.encode_to_binary(value)
        }
        fn clone_TestString(any: &dyn core::any::Any) -> alloc::boxed::Box<dyn core::any::Any> {
            let value = any.downcast_ref::<TestString>().expect("Type mismatch in clone_fn");
            alloc::boxed::Box::new(value.clone())
        }
        inventory::submit!{rasn::types::TypeMetadata{name:stringify!(TestString),identifier:Some("Test-String"),asn_type_name:"NumericString",optionality:rasn::types::FieldOptionality::Required,is_extensible:false,constraints:TESTSTRING_CONSTRAINTS,fields:None,is_recursive:false,is_extension:false,tag:None,enumerated_identifiers:None,enumerated_discriminants:None,decode_fn:Some(decode_TestString),encode_fn:Some(encode_TestString),clone_fn:Some(clone_TestString),get_field_fn:None,set_field_fn:None,choice_variant_index_fn:None,}}
        pub static TEST_STRING_VAL: LazyLock<TestString> = LazyLock::new(||
            TestString(
                NumericString::try_from("012345").unwrap()
            )
        );
        }"#
);

e2e_pdu!(
    numeric_strict_ext,
    r#" Test-String ::= NumericString SIZE (4,...)
        test-string-val Test-String ::= "012345""#,
    r#" #[derive(AsnType, Metadata, Debug, Clone, Decode, Encode, PartialEq, Eq, Hash)]
        #[rasn(delegate, identifier = "Test-String", size("4", extensible))]
        pub struct TestString(pub NumericString);
        const TESTSTRING_CONSTRAINTS:&[rasn::types::Constraint]=&[rasn::types::Constraint::Size(rasn::types::constraints::Extensible::new(rasn::types::constraints::Size::new(rasn::types::constraints::Bounded::Single(4usize),)).set_extensible(true),)];
        fn decode_TestString(bytes: &[u8], codec: rasn::Codec,) -> Result<alloc::boxed::Box<dyn core::any::Any>, rasn::error::DecodeError> {
            let value: TestString = codec.decode_from_binary(bytes)?;
            Ok(alloc::boxed::Box::new(value))
        }
        fn encode_TestString(any: &dyn core::any::Any, codec: rasn::Codec,) -> Result<alloc::vec::Vec<u8>, rasn::error::EncodeError> {
            let value = any.downcast_ref::<TestString>().ok_or_else(|| {
                rasn::error::EncodeError::from_kind(rasn::error::EncodeErrorKind::Custom {
                    msg: alloc::format!("Type mismatch: expected {}", stringify!(TestString)),
                }, codec,)
            })?;
            codec.encode_to_binary(value)
        }
        fn clone_TestString(any: &dyn core::any::Any) -> alloc::boxed::Box<dyn core::any::Any> {
            let value = any.downcast_ref::<TestString>().expect("Type mismatch in clone_fn");
            alloc::boxed::Box::new(value.clone())
        }
        inventory::submit!{rasn::types::TypeMetadata{name:stringify!(TestString),identifier:Some("Test-String"),asn_type_name:"NumericString",optionality:rasn::types::FieldOptionality::Required,is_extensible:false,constraints:TESTSTRING_CONSTRAINTS,fields:None,is_recursive:false,is_extension:false,tag:None,enumerated_identifiers:None,enumerated_discriminants:None,decode_fn:Some(decode_TestString),encode_fn:Some(encode_TestString),clone_fn:Some(clone_TestString),get_field_fn:None,set_field_fn:None,choice_variant_index_fn:None,}}
        pub static TEST_STRING_VAL: LazyLock<TestString> = LazyLock::new(||
            TestString(
                NumericString::try_from("012345").unwrap()
            )
        );
        }"#
);

e2e_pdu!(
    numeric_range,
    r#" Test-String ::= NumericString SIZE (4..6)
        test-string-val Test-String ::= "012345""#,
    r#" #[derive(AsnType, Metadata, Debug, Clone, Decode, Encode, PartialEq, Eq, Hash)]
        #[rasn(delegate, identifier = "Test-String", size("4..=6"))]
        pub struct TestString(pub NumericString);
        const TESTSTRING_CONSTRAINTS:&[rasn::types::Constraint]=&[rasn::types::Constraint::Size(rasn::types::constraints::Extensible::new(rasn::types::constraints::Size::new(rasn::types::constraints::Bounded::Range{start:Some(4usize),end:Some(6usize),},)).set_extensible(false),)];
        fn decode_TestString(bytes: &[u8], codec: rasn::Codec,) -> Result<alloc::boxed::Box<dyn core::any::Any>, rasn::error::DecodeError> {
            let value: TestString = codec.decode_from_binary(bytes)?;
            Ok(alloc::boxed::Box::new(value))
        }
        fn encode_TestString(any: &dyn core::any::Any, codec: rasn::Codec,) -> Result<alloc::vec::Vec<u8>, rasn::error::EncodeError> {
            let value = any.downcast_ref::<TestString>().ok_or_else(|| {
                rasn::error::EncodeError::from_kind(rasn::error::EncodeErrorKind::Custom {
                    msg: alloc::format!("Type mismatch: expected {}", stringify!(TestString)),
                }, codec,)
            })?;
            codec.encode_to_binary(value)
        }
        fn clone_TestString(any: &dyn core::any::Any) -> alloc::boxed::Box<dyn core::any::Any> {
            let value = any.downcast_ref::<TestString>().expect("Type mismatch in clone_fn");
            alloc::boxed::Box::new(value.clone())
        }
        inventory::submit!{rasn::types::TypeMetadata{name:stringify!(TestString),identifier:Some("Test-String"),asn_type_name:"NumericString",optionality:rasn::types::FieldOptionality::Required,is_extensible:false,constraints:TESTSTRING_CONSTRAINTS,fields:None,is_recursive:false,is_extension:false,tag:None,enumerated_identifiers:None,enumerated_discriminants:None,decode_fn:Some(decode_TestString),encode_fn:Some(encode_TestString),clone_fn:Some(clone_TestString),get_field_fn:None,set_field_fn:None,choice_variant_index_fn:None,}}
        pub static TEST_STRING_VAL: LazyLock<TestString> = LazyLock::new(||
            TestString(
                NumericString::try_from("012345").unwrap()
            )
        );
        }"#
);

e2e_pdu!(
    numeric_range_ext,
    r#" Test-String ::= NumericString SIZE (4..6,...)
        test-string-val Test-String ::= "012345""#,
    r#" #[derive(AsnType, Metadata, Debug, Clone, Decode, Encode, PartialEq, Eq, Hash)]
        #[rasn(delegate, identifier = "Test-String", size("4..=6", extensible))]
        pub struct TestString(pub NumericString);
        const TESTSTRING_CONSTRAINTS:&[rasn::types::Constraint]=&[rasn::types::Constraint::Size(rasn::types::constraints::Extensible::new(rasn::types::constraints::Size::new(rasn::types::constraints::Bounded::Range{start:Some(4usize),end:Some(6usize),},)).set_extensible(true),)];
        fn decode_TestString(bytes: &[u8], codec: rasn::Codec,) -> Result<alloc::boxed::Box<dyn core::any::Any>, rasn::error::DecodeError> {
            let value: TestString = codec.decode_from_binary(bytes)?;
            Ok(alloc::boxed::Box::new(value))
        }
        fn encode_TestString(any: &dyn core::any::Any, codec: rasn::Codec,) -> Result<alloc::vec::Vec<u8>, rasn::error::EncodeError> {
            let value = any.downcast_ref::<TestString>().ok_or_else(|| {
                rasn::error::EncodeError::from_kind(rasn::error::EncodeErrorKind::Custom {
                    msg: alloc::format!("Type mismatch: expected {}", stringify!(TestString)),
                }, codec,)
            })?;
            codec.encode_to_binary(value)
        }
        fn clone_TestString(any: &dyn core::any::Any) -> alloc::boxed::Box<dyn core::any::Any> {
            let value = any.downcast_ref::<TestString>().expect("Type mismatch in clone_fn");
            alloc::boxed::Box::new(value.clone())
        }
        inventory::submit!{rasn::types::TypeMetadata{name:stringify!(TestString),identifier:Some("Test-String"),asn_type_name:"NumericString",optionality:rasn::types::FieldOptionality::Required,is_extensible:false,constraints:TESTSTRING_CONSTRAINTS,fields:None,is_recursive:false,is_extension:false,tag:None,enumerated_identifiers:None,enumerated_discriminants:None,decode_fn:Some(decode_TestString),encode_fn:Some(encode_TestString),clone_fn:Some(clone_TestString),get_field_fn:None,set_field_fn:None,choice_variant_index_fn:None,}}
        pub static TEST_STRING_VAL: LazyLock<TestString> = LazyLock::new(||
            TestString(
                NumericString::try_from("012345").unwrap()
            )
        );
        }"#
);

e2e_pdu!(
    ia5,
    r#" Test-String ::= IA5String
        test-string-val Test-String ::= "012345""#,
    r#" #[derive(AsnType, Metadata, Debug, Clone, Decode, Encode, PartialEq, Eq, Hash)]
        #[rasn(delegate, identifier = "Test-String")]
        pub struct TestString(pub Ia5String);
        fn decode_TestString(bytes: &[u8], codec: rasn::Codec,) -> Result<alloc::boxed::Box<dyn core::any::Any>, rasn::error::DecodeError> {
            let value: TestString = codec.decode_from_binary(bytes)?;
            Ok(alloc::boxed::Box::new(value))
        }
        fn encode_TestString(any: &dyn core::any::Any, codec: rasn::Codec,) -> Result<alloc::vec::Vec<u8>, rasn::error::EncodeError> {
            let value = any.downcast_ref::<TestString>().ok_or_else(|| {
                rasn::error::EncodeError::from_kind(rasn::error::EncodeErrorKind::Custom {
                    msg: alloc::format!("Type mismatch: expected {}", stringify!(TestString)),
                }, codec,)
            })?;
            codec.encode_to_binary(value)
        }
        fn clone_TestString(any: &dyn core::any::Any) -> alloc::boxed::Box<dyn core::any::Any> {
            let value = any.downcast_ref::<TestString>().expect("Type mismatch in clone_fn");
            alloc::boxed::Box::new(value.clone())
        }
        inventory::submit!{rasn::types::TypeMetadata{name:stringify!(TestString),identifier:Some("Test-String"),asn_type_name:"IA5String",optionality:rasn::types::FieldOptionality::Required,is_extensible:false,constraints:&[],fields:None,is_recursive:false,is_extension:false,tag:None,enumerated_identifiers:None,enumerated_discriminants:None,decode_fn:Some(decode_TestString),encode_fn:Some(encode_TestString),clone_fn:Some(clone_TestString),get_field_fn:None,set_field_fn:None,choice_variant_index_fn:None,}}
        pub static TEST_STRING_VAL: LazyLock<TestString> = LazyLock::new(||
            TestString(
                Ia5String::try_from("012345").unwrap()
            )
        );
        }"#
);
e2e_pdu!(
    ia5_strict,
    r#" Test-String ::= IA5String SIZE (4)
        test-string-val Test-String ::= "012345""#,
    r#" #[derive(AsnType, Metadata, Debug, Clone, Decode, Encode, PartialEq, Eq, Hash)]
        #[rasn(delegate, identifier = "Test-String", size("4"))]
        pub struct TestString(pub Ia5String);
        const TESTSTRING_CONSTRAINTS:&[rasn::types::Constraint]=&[rasn::types::Constraint::Size(rasn::types::constraints::Extensible::new(rasn::types::constraints::Size::new(rasn::types::constraints::Bounded::Single(4usize),)).set_extensible(false),)];
        fn decode_TestString(bytes: &[u8], codec: rasn::Codec,) -> Result<alloc::boxed::Box<dyn core::any::Any>, rasn::error::DecodeError> {
            let value: TestString = codec.decode_from_binary(bytes)?;
            Ok(alloc::boxed::Box::new(value))
        }
        fn encode_TestString(any: &dyn core::any::Any, codec: rasn::Codec,) -> Result<alloc::vec::Vec<u8>, rasn::error::EncodeError> {
            let value = any.downcast_ref::<TestString>().ok_or_else(|| {
                rasn::error::EncodeError::from_kind(rasn::error::EncodeErrorKind::Custom {
                    msg: alloc::format!("Type mismatch: expected {}", stringify!(TestString)),
                }, codec,)
            })?;
            codec.encode_to_binary(value)
        }
        fn clone_TestString(any: &dyn core::any::Any) -> alloc::boxed::Box<dyn core::any::Any> {
            let value = any.downcast_ref::<TestString>().expect("Type mismatch in clone_fn");
            alloc::boxed::Box::new(value.clone())
        }
        inventory::submit!{rasn::types::TypeMetadata{name:stringify!(TestString),identifier:Some("Test-String"),asn_type_name:"IA5String",optionality:rasn::types::FieldOptionality::Required,is_extensible:false,constraints:TESTSTRING_CONSTRAINTS,fields:None,is_recursive:false,is_extension:false,tag:None,enumerated_identifiers:None,enumerated_discriminants:None,decode_fn:Some(decode_TestString),encode_fn:Some(encode_TestString),clone_fn:Some(clone_TestString),get_field_fn:None,set_field_fn:None,choice_variant_index_fn:None,}}
        pub static TEST_STRING_VAL: LazyLock<TestString> = LazyLock::new(||
            TestString(
                Ia5String::try_from("012345").unwrap()
            )
        );
        }"#
);

e2e_pdu!(
    ia5_strict_ext,
    r#" Test-String ::= IA5String SIZE (4,...)
        test-string-val Test-String ::= "012345""#,
    r#" #[derive(AsnType, Metadata, Debug, Clone, Decode, Encode, PartialEq, Eq, Hash)]
        #[rasn(delegate, identifier = "Test-String", size("4", extensible))]
        pub struct TestString(pub Ia5String);
        const TESTSTRING_CONSTRAINTS:&[rasn::types::Constraint]=&[rasn::types::Constraint::Size(rasn::types::constraints::Extensible::new(rasn::types::constraints::Size::new(rasn::types::constraints::Bounded::Single(4usize),)).set_extensible(true),)];
        fn decode_TestString(bytes: &[u8], codec: rasn::Codec,) -> Result<alloc::boxed::Box<dyn core::any::Any>, rasn::error::DecodeError> {
            let value: TestString = codec.decode_from_binary(bytes)?;
            Ok(alloc::boxed::Box::new(value))
        }
        fn encode_TestString(any: &dyn core::any::Any, codec: rasn::Codec,) -> Result<alloc::vec::Vec<u8>, rasn::error::EncodeError> {
            let value = any.downcast_ref::<TestString>().ok_or_else(|| {
                rasn::error::EncodeError::from_kind(rasn::error::EncodeErrorKind::Custom {
                    msg: alloc::format!("Type mismatch: expected {}", stringify!(TestString)),
                }, codec,)
            })?;
            codec.encode_to_binary(value)
        }
        fn clone_TestString(any: &dyn core::any::Any) -> alloc::boxed::Box<dyn core::any::Any> {
            let value = any.downcast_ref::<TestString>().expect("Type mismatch in clone_fn");
            alloc::boxed::Box::new(value.clone())
        }
        inventory::submit!{rasn::types::TypeMetadata{name:stringify!(TestString),identifier:Some("Test-String"),asn_type_name:"IA5String",optionality:rasn::types::FieldOptionality::Required,is_extensible:false,constraints:TESTSTRING_CONSTRAINTS,fields:None,is_recursive:false,is_extension:false,tag:None,enumerated_identifiers:None,enumerated_discriminants:None,decode_fn:Some(decode_TestString),encode_fn:Some(encode_TestString),clone_fn:Some(clone_TestString),get_field_fn:None,set_field_fn:None,choice_variant_index_fn:None,}}
        pub static TEST_STRING_VAL: LazyLock<TestString> = LazyLock::new(||
            TestString(
                Ia5String::try_from("012345").unwrap()
            )
        );
        }"#
);

e2e_pdu!(
    ia5_range,
    r#" Test-String ::= IA5String SIZE (4..6)
        test-string-val Test-String ::= "012345""#,
    r#" #[derive(AsnType, Metadata, Debug, Clone, Decode, Encode, PartialEq, Eq, Hash)]
        #[rasn(delegate, identifier = "Test-String", size("4..=6"))]
        pub struct TestString(pub Ia5String);
        const TESTSTRING_CONSTRAINTS:&[rasn::types::Constraint]=&[rasn::types::Constraint::Size(rasn::types::constraints::Extensible::new(rasn::types::constraints::Size::new(rasn::types::constraints::Bounded::Range{start:Some(4usize),end:Some(6usize),},)).set_extensible(false),)];
        fn decode_TestString(bytes: &[u8], codec: rasn::Codec,) -> Result<alloc::boxed::Box<dyn core::any::Any>, rasn::error::DecodeError> {
            let value: TestString = codec.decode_from_binary(bytes)?;
            Ok(alloc::boxed::Box::new(value))
        }
        fn encode_TestString(any: &dyn core::any::Any, codec: rasn::Codec,) -> Result<alloc::vec::Vec<u8>, rasn::error::EncodeError> {
            let value = any.downcast_ref::<TestString>().ok_or_else(|| {
                rasn::error::EncodeError::from_kind(rasn::error::EncodeErrorKind::Custom {
                    msg: alloc::format!("Type mismatch: expected {}", stringify!(TestString)),
                }, codec,)
            })?;
            codec.encode_to_binary(value)
        }
        fn clone_TestString(any: &dyn core::any::Any) -> alloc::boxed::Box<dyn core::any::Any> {
            let value = any.downcast_ref::<TestString>().expect("Type mismatch in clone_fn");
            alloc::boxed::Box::new(value.clone())
        }
        inventory::submit!{rasn::types::TypeMetadata{name:stringify!(TestString),identifier:Some("Test-String"),asn_type_name:"IA5String",optionality:rasn::types::FieldOptionality::Required,is_extensible:false,constraints:TESTSTRING_CONSTRAINTS,fields:None,is_recursive:false,is_extension:false,tag:None,enumerated_identifiers:None,enumerated_discriminants:None,decode_fn:Some(decode_TestString),encode_fn:Some(encode_TestString),clone_fn:Some(clone_TestString),get_field_fn:None,set_field_fn:None,choice_variant_index_fn:None,}}
        pub static TEST_STRING_VAL: LazyLock<TestString> = LazyLock::new(||
            TestString(
                Ia5String::try_from("012345").unwrap()
            )
        );
        }"#
);

e2e_pdu!(
    ia5_range_ext,
    r#" Test-String ::= IA5String SIZE (4..6,...)
        test-string-val Test-String ::= "012345""#,
    r#" #[derive(AsnType, Metadata, Debug, Clone, Decode, Encode, PartialEq, Eq, Hash)]
        #[rasn(delegate, identifier = "Test-String", size("4..=6", extensible))]
        pub struct TestString(pub Ia5String);
        const TESTSTRING_CONSTRAINTS:&[rasn::types::Constraint]=&[rasn::types::Constraint::Size(rasn::types::constraints::Extensible::new(rasn::types::constraints::Size::new(rasn::types::constraints::Bounded::Range{start:Some(4usize),end:Some(6usize),},)).set_extensible(true),)];
        fn decode_TestString(bytes: &[u8], codec: rasn::Codec,) -> Result<alloc::boxed::Box<dyn core::any::Any>, rasn::error::DecodeError> {
            let value: TestString = codec.decode_from_binary(bytes)?;
            Ok(alloc::boxed::Box::new(value))
        }
        fn encode_TestString(any: &dyn core::any::Any, codec: rasn::Codec,) -> Result<alloc::vec::Vec<u8>, rasn::error::EncodeError> {
            let value = any.downcast_ref::<TestString>().ok_or_else(|| {
                rasn::error::EncodeError::from_kind(rasn::error::EncodeErrorKind::Custom {
                    msg: alloc::format!("Type mismatch: expected {}", stringify!(TestString)),
                }, codec,)
            })?;
            codec.encode_to_binary(value)
        }
        fn clone_TestString(any: &dyn core::any::Any) -> alloc::boxed::Box<dyn core::any::Any> {
            let value = any.downcast_ref::<TestString>().expect("Type mismatch in clone_fn");
            alloc::boxed::Box::new(value.clone())
        }
        inventory::submit!{rasn::types::TypeMetadata{name:stringify!(TestString),identifier:Some("Test-String"),asn_type_name:"IA5String",optionality:rasn::types::FieldOptionality::Required,is_extensible:false,constraints:TESTSTRING_CONSTRAINTS,fields:None,is_recursive:false,is_extension:false,tag:None,enumerated_identifiers:None,enumerated_discriminants:None,decode_fn:Some(decode_TestString),encode_fn:Some(encode_TestString),clone_fn:Some(clone_TestString),get_field_fn:None,set_field_fn:None,choice_variant_index_fn:None,}}
        pub static TEST_STRING_VAL: LazyLock<TestString> = LazyLock::new(||
            TestString(
                Ia5String::try_from("012345").unwrap()
            )
        );
        }"#
);

e2e_pdu!(
    printable,
    r#" Test-String ::= PrintableString
        test-string-val Test-String ::= "012345""#,
    r#" #[derive(AsnType, Metadata, Debug, Clone, Decode, Encode, PartialEq, Eq, Hash)]
        #[rasn(delegate, identifier = "Test-String")]
        pub struct TestString(pub PrintableString);
        fn decode_TestString(bytes: &[u8], codec: rasn::Codec,) -> Result<alloc::boxed::Box<dyn core::any::Any>, rasn::error::DecodeError> {
            let value: TestString = codec.decode_from_binary(bytes)?;
            Ok(alloc::boxed::Box::new(value))
        }
        fn encode_TestString(any: &dyn core::any::Any, codec: rasn::Codec,) -> Result<alloc::vec::Vec<u8>, rasn::error::EncodeError> {
            let value = any.downcast_ref::<TestString>().ok_or_else(|| {
                rasn::error::EncodeError::from_kind(rasn::error::EncodeErrorKind::Custom {
                    msg: alloc::format!("Type mismatch: expected {}", stringify!(TestString)),
                }, codec,)
            })?;
            codec.encode_to_binary(value)
        }
        fn clone_TestString(any: &dyn core::any::Any) -> alloc::boxed::Box<dyn core::any::Any> {
            let value = any.downcast_ref::<TestString>().expect("Type mismatch in clone_fn");
            alloc::boxed::Box::new(value.clone())
        }
        inventory::submit!{rasn::types::TypeMetadata{name:stringify!(TestString),identifier:Some("Test-String"),asn_type_name:"PrintableString",optionality:rasn::types::FieldOptionality::Required,is_extensible:false,constraints:&[],fields:None,is_recursive:false,is_extension:false,tag:None,enumerated_identifiers:None,enumerated_discriminants:None,decode_fn:Some(decode_TestString),encode_fn:Some(encode_TestString),clone_fn:Some(clone_TestString),get_field_fn:None,set_field_fn:None,choice_variant_index_fn:None,}}
        pub static TEST_STRING_VAL: LazyLock<TestString> = LazyLock::new(||
            TestString(
                PrintableString::try_from("012345").unwrap()
            )
        );
        }"#
);
e2e_pdu!(
    printable_strict,
    r#" Test-String ::= PrintableString SIZE (4)
        test-string-val Test-String ::= "012345""#,
    r#" #[derive(AsnType, Metadata, Debug, Clone, Decode, Encode, PartialEq, Eq, Hash)]
        #[rasn(delegate, identifier = "Test-String", size("4"))]
        pub struct TestString(pub PrintableString);
        const TESTSTRING_CONSTRAINTS:&[rasn::types::Constraint]=&[rasn::types::Constraint::Size(rasn::types::constraints::Extensible::new(rasn::types::constraints::Size::new(rasn::types::constraints::Bounded::Single(4usize),)).set_extensible(false),)];
        fn decode_TestString(bytes: &[u8], codec: rasn::Codec,) -> Result<alloc::boxed::Box<dyn core::any::Any>, rasn::error::DecodeError> {
            let value: TestString = codec.decode_from_binary(bytes)?;
            Ok(alloc::boxed::Box::new(value))
        }
        fn encode_TestString(any: &dyn core::any::Any, codec: rasn::Codec,) -> Result<alloc::vec::Vec<u8>, rasn::error::EncodeError> {
            let value = any.downcast_ref::<TestString>().ok_or_else(|| {
                rasn::error::EncodeError::from_kind(rasn::error::EncodeErrorKind::Custom {
                    msg: alloc::format!("Type mismatch: expected {}", stringify!(TestString)),
                }, codec,)
            })?;
            codec.encode_to_binary(value)
        }
        fn clone_TestString(any: &dyn core::any::Any) -> alloc::boxed::Box<dyn core::any::Any> {
            let value = any.downcast_ref::<TestString>().expect("Type mismatch in clone_fn");
            alloc::boxed::Box::new(value.clone())
        }
        inventory::submit!{rasn::types::TypeMetadata{name:stringify!(TestString),identifier:Some("Test-String"),asn_type_name:"PrintableString",optionality:rasn::types::FieldOptionality::Required,is_extensible:false,constraints:TESTSTRING_CONSTRAINTS,fields:None,is_recursive:false,is_extension:false,tag:None,enumerated_identifiers:None,enumerated_discriminants:None,decode_fn:Some(decode_TestString),encode_fn:Some(encode_TestString),clone_fn:Some(clone_TestString),get_field_fn:None,set_field_fn:None,choice_variant_index_fn:None,}}
        pub static TEST_STRING_VAL: LazyLock<TestString> = LazyLock::new(||
            TestString(
                PrintableString::try_from("012345").unwrap()
            )
        );
        }"#
);

e2e_pdu!(
    printable_strict_ext,
    r#" Test-String ::= PrintableString SIZE (4,...)
        test-string-val Test-String ::= "012345""#,
    r#" #[derive(AsnType, Metadata, Debug, Clone, Decode, Encode, PartialEq, Eq, Hash)]
        #[rasn(delegate, identifier = "Test-String", size("4", extensible))]
        pub struct TestString(pub PrintableString);
        const TESTSTRING_CONSTRAINTS:&[rasn::types::Constraint]=&[rasn::types::Constraint::Size(rasn::types::constraints::Extensible::new(rasn::types::constraints::Size::new(rasn::types::constraints::Bounded::Single(4usize),)).set_extensible(true),)];
        fn decode_TestString(bytes: &[u8], codec: rasn::Codec,) -> Result<alloc::boxed::Box<dyn core::any::Any>, rasn::error::DecodeError> {
            let value: TestString = codec.decode_from_binary(bytes)?;
            Ok(alloc::boxed::Box::new(value))
        }
        fn encode_TestString(any: &dyn core::any::Any, codec: rasn::Codec,) -> Result<alloc::vec::Vec<u8>, rasn::error::EncodeError> {
            let value = any.downcast_ref::<TestString>().ok_or_else(|| {
                rasn::error::EncodeError::from_kind(rasn::error::EncodeErrorKind::Custom {
                    msg: alloc::format!("Type mismatch: expected {}", stringify!(TestString)),
                }, codec,)
            })?;
            codec.encode_to_binary(value)
        }
        fn clone_TestString(any: &dyn core::any::Any) -> alloc::boxed::Box<dyn core::any::Any> {
            let value = any.downcast_ref::<TestString>().expect("Type mismatch in clone_fn");
            alloc::boxed::Box::new(value.clone())
        }
        inventory::submit!{rasn::types::TypeMetadata{name:stringify!(TestString),identifier:Some("Test-String"),asn_type_name:"PrintableString",optionality:rasn::types::FieldOptionality::Required,is_extensible:false,constraints:TESTSTRING_CONSTRAINTS,fields:None,is_recursive:false,is_extension:false,tag:None,enumerated_identifiers:None,enumerated_discriminants:None,decode_fn:Some(decode_TestString),encode_fn:Some(encode_TestString),clone_fn:Some(clone_TestString),get_field_fn:None,set_field_fn:None,choice_variant_index_fn:None,}}
        pub static TEST_STRING_VAL: LazyLock<TestString> = LazyLock::new(||
            TestString(
                PrintableString::try_from("012345").unwrap()
            )
        );
        }"#
);

e2e_pdu!(
    printable_range,
    r#" Test-String ::= PrintableString SIZE (4..6)
        test-string-val Test-String ::= "012345""#,
    r#" #[derive(AsnType, Metadata, Debug, Clone, Decode, Encode, PartialEq, Eq, Hash)]
        #[rasn(delegate, identifier = "Test-String", size("4..=6"))]
        pub struct TestString(pub PrintableString);
        const TESTSTRING_CONSTRAINTS:&[rasn::types::Constraint]=&[rasn::types::Constraint::Size(rasn::types::constraints::Extensible::new(rasn::types::constraints::Size::new(rasn::types::constraints::Bounded::Range{start:Some(4usize),end:Some(6usize),},)).set_extensible(false),)];
        fn decode_TestString(bytes: &[u8], codec: rasn::Codec,) -> Result<alloc::boxed::Box<dyn core::any::Any>, rasn::error::DecodeError> {
            let value: TestString = codec.decode_from_binary(bytes)?;
            Ok(alloc::boxed::Box::new(value))
        }
        fn encode_TestString(any: &dyn core::any::Any, codec: rasn::Codec,) -> Result<alloc::vec::Vec<u8>, rasn::error::EncodeError> {
            let value = any.downcast_ref::<TestString>().ok_or_else(|| {
                rasn::error::EncodeError::from_kind(rasn::error::EncodeErrorKind::Custom {
                    msg: alloc::format!("Type mismatch: expected {}", stringify!(TestString)),
                }, codec,)
            })?;
            codec.encode_to_binary(value)
        }
        fn clone_TestString(any: &dyn core::any::Any) -> alloc::boxed::Box<dyn core::any::Any> {
            let value = any.downcast_ref::<TestString>().expect("Type mismatch in clone_fn");
            alloc::boxed::Box::new(value.clone())
        }
        inventory::submit!{rasn::types::TypeMetadata{name:stringify!(TestString),identifier:Some("Test-String"),asn_type_name:"PrintableString",optionality:rasn::types::FieldOptionality::Required,is_extensible:false,constraints:TESTSTRING_CONSTRAINTS,fields:None,is_recursive:false,is_extension:false,tag:None,enumerated_identifiers:None,enumerated_discriminants:None,decode_fn:Some(decode_TestString),encode_fn:Some(encode_TestString),clone_fn:Some(clone_TestString),get_field_fn:None,set_field_fn:None,choice_variant_index_fn:None,}}
        pub static TEST_STRING_VAL: LazyLock<TestString> = LazyLock::new(||
            TestString(PrintableString::try_from("012345").unwrap())
        );
        }"#
);

e2e_pdu!(
    printable_range_ext,
    r#" Test-String ::= PrintableString SIZE (4..6,...)
        test-string-val Test-String ::= "012345""#,
    r#" #[derive(AsnType, Metadata, Debug, Clone, Decode, Encode, PartialEq, Eq, Hash)]
        #[rasn(delegate, identifier = "Test-String", size("4..=6", extensible))]
        pub struct TestString(pub PrintableString);
        const TESTSTRING_CONSTRAINTS:&[rasn::types::Constraint]=&[rasn::types::Constraint::Size(rasn::types::constraints::Extensible::new(rasn::types::constraints::Size::new(rasn::types::constraints::Bounded::Range{start:Some(4usize),end:Some(6usize),},)).set_extensible(true),)];
        fn decode_TestString(bytes: &[u8], codec: rasn::Codec,) -> Result<alloc::boxed::Box<dyn core::any::Any>, rasn::error::DecodeError> {
            let value: TestString = codec.decode_from_binary(bytes)?;
            Ok(alloc::boxed::Box::new(value))
        }
        fn encode_TestString(any: &dyn core::any::Any, codec: rasn::Codec,) -> Result<alloc::vec::Vec<u8>, rasn::error::EncodeError> {
            let value = any.downcast_ref::<TestString>().ok_or_else(|| {
                rasn::error::EncodeError::from_kind(rasn::error::EncodeErrorKind::Custom {
                    msg: alloc::format!("Type mismatch: expected {}", stringify!(TestString)),
                }, codec,)
            })?;
            codec.encode_to_binary(value)
        }
        fn clone_TestString(any: &dyn core::any::Any) -> alloc::boxed::Box<dyn core::any::Any> {
            let value = any.downcast_ref::<TestString>().expect("Type mismatch in clone_fn");
            alloc::boxed::Box::new(value.clone())
        }
        inventory::submit!{rasn::types::TypeMetadata{name:stringify!(TestString),identifier:Some("Test-String"),asn_type_name:"PrintableString",optionality:rasn::types::FieldOptionality::Required,is_extensible:false,constraints:TESTSTRING_CONSTRAINTS,fields:None,is_recursive:false,is_extension:false,tag:None,enumerated_identifiers:None,enumerated_discriminants:None,decode_fn:Some(decode_TestString),encode_fn:Some(encode_TestString),clone_fn:Some(clone_TestString),get_field_fn:None,set_field_fn:None,choice_variant_index_fn:None,}}
        pub static TEST_STRING_VAL: LazyLock<TestString> = LazyLock::new(||
            TestString(PrintableString::try_from("012345").unwrap())
        );
        }"#
);

e2e_pdu!(
    general,
    r#" Test-String ::= GeneralString
        test-string-val Test-String ::= "012345""#,
    r#" #[derive(AsnType, Metadata, Debug, Clone, Decode, Encode, PartialEq, Eq, Hash)]
        #[rasn(delegate, identifier = "Test-String")]
        pub struct TestString(pub GeneralString);
        fn decode_TestString(bytes: &[u8], codec: rasn::Codec,) -> Result<alloc::boxed::Box<dyn core::any::Any>, rasn::error::DecodeError> {
            let value: TestString = codec.decode_from_binary(bytes)?;
            Ok(alloc::boxed::Box::new(value))
        }
        fn encode_TestString(any: &dyn core::any::Any, codec: rasn::Codec,) -> Result<alloc::vec::Vec<u8>, rasn::error::EncodeError> {
            let value = any.downcast_ref::<TestString>().ok_or_else(|| {
                rasn::error::EncodeError::from_kind(rasn::error::EncodeErrorKind::Custom {
                    msg: alloc::format!("Type mismatch: expected {}", stringify!(TestString)),
                }, codec,)
            })?;
            codec.encode_to_binary(value)
        }
        fn clone_TestString(any: &dyn core::any::Any) -> alloc::boxed::Box<dyn core::any::Any> {
            let value = any.downcast_ref::<TestString>().expect("Type mismatch in clone_fn");
            alloc::boxed::Box::new(value.clone())
        }
        inventory::submit!{rasn::types::TypeMetadata{name:stringify!(TestString),identifier:Some("Test-String"),asn_type_name:"GeneralString",optionality:rasn::types::FieldOptionality::Required,is_extensible:false,constraints:&[],fields:None,is_recursive:false,is_extension:false,tag:None,enumerated_identifiers:None,enumerated_discriminants:None,decode_fn:Some(decode_TestString),encode_fn:Some(encode_TestString),clone_fn:Some(clone_TestString),get_field_fn:None,set_field_fn:None,choice_variant_index_fn:None,}}
        pub static TEST_STRING_VAL: LazyLock<TestString> = LazyLock::new(||
            TestString(GeneralString::try_from(String::from("012345")).unwrap())
        );
        }"#
);
e2e_pdu!(
    general_strict,
    r#" Test-String ::= GeneralString SIZE (4)
        test-string-val Test-String ::= "012345""#,
    r#" #[derive(AsnType, Metadata, Debug, Clone, Decode, Encode, PartialEq, Eq, Hash)]
        #[rasn(delegate, identifier = "Test-String", size("4"))]
        pub struct TestString(pub GeneralString);
        const TESTSTRING_CONSTRAINTS:&[rasn::types::Constraint]=&[rasn::types::Constraint::Size(rasn::types::constraints::Extensible::new(rasn::types::constraints::Size::new(rasn::types::constraints::Bounded::Single(4usize),)).set_extensible(false),)];
        fn decode_TestString(bytes: &[u8], codec: rasn::Codec,) -> Result<alloc::boxed::Box<dyn core::any::Any>, rasn::error::DecodeError> {
            let value: TestString = codec.decode_from_binary(bytes)?;
            Ok(alloc::boxed::Box::new(value))
        }
        fn encode_TestString(any: &dyn core::any::Any, codec: rasn::Codec,) -> Result<alloc::vec::Vec<u8>, rasn::error::EncodeError> {
            let value = any.downcast_ref::<TestString>().ok_or_else(|| {
                rasn::error::EncodeError::from_kind(rasn::error::EncodeErrorKind::Custom {
                    msg: alloc::format!("Type mismatch: expected {}", stringify!(TestString)),
                }, codec,)
            })?;
            codec.encode_to_binary(value)
        }
        fn clone_TestString(any: &dyn core::any::Any) -> alloc::boxed::Box<dyn core::any::Any> {
            let value = any.downcast_ref::<TestString>().expect("Type mismatch in clone_fn");
            alloc::boxed::Box::new(value.clone())
        }
        inventory::submit!{rasn::types::TypeMetadata{name:stringify!(TestString),identifier:Some("Test-String"),asn_type_name:"GeneralString",optionality:rasn::types::FieldOptionality::Required,is_extensible:false,constraints:TESTSTRING_CONSTRAINTS,fields:None,is_recursive:false,is_extension:false,tag:None,enumerated_identifiers:None,enumerated_discriminants:None,decode_fn:Some(decode_TestString),encode_fn:Some(encode_TestString),clone_fn:Some(clone_TestString),get_field_fn:None,set_field_fn:None,choice_variant_index_fn:None,}}
        pub static  TEST_STRING_VAL: LazyLock<TestString> = LazyLock::new(||
            TestString(GeneralString::try_from(String::from("012345")).unwrap())
        );
        }"#
);

e2e_pdu!(
    general_strict_ext,
    r#" Test-String ::= GeneralString SIZE (4,...)
        test-string-val Test-String ::= "012345""#,
    r#" #[derive(AsnType, Metadata, Debug, Clone, Decode, Encode, PartialEq, Eq, Hash)]
        #[rasn(delegate, identifier = "Test-String", size("4", extensible))]
        pub struct TestString(pub GeneralString);
        const TESTSTRING_CONSTRAINTS:&[rasn::types::Constraint]=&[rasn::types::Constraint::Size(rasn::types::constraints::Extensible::new(rasn::types::constraints::Size::new(rasn::types::constraints::Bounded::Single(4usize),)).set_extensible(true),)];
        fn decode_TestString(bytes: &[u8], codec: rasn::Codec,) -> Result<alloc::boxed::Box<dyn core::any::Any>, rasn::error::DecodeError> {
            let value: TestString = codec.decode_from_binary(bytes)?;
            Ok(alloc::boxed::Box::new(value))
        }
        fn encode_TestString(any: &dyn core::any::Any, codec: rasn::Codec,) -> Result<alloc::vec::Vec<u8>, rasn::error::EncodeError> {
            let value = any.downcast_ref::<TestString>().ok_or_else(|| {
                rasn::error::EncodeError::from_kind(rasn::error::EncodeErrorKind::Custom {
                    msg: alloc::format!("Type mismatch: expected {}", stringify!(TestString)),
                }, codec,)
            })?;
            codec.encode_to_binary(value)
        }
        fn clone_TestString(any: &dyn core::any::Any) -> alloc::boxed::Box<dyn core::any::Any> {
            let value = any.downcast_ref::<TestString>().expect("Type mismatch in clone_fn");
            alloc::boxed::Box::new(value.clone())
        }
        inventory::submit!{rasn::types::TypeMetadata{name:stringify!(TestString),identifier:Some("Test-String"),asn_type_name:"GeneralString",optionality:rasn::types::FieldOptionality::Required,is_extensible:false,constraints:TESTSTRING_CONSTRAINTS,fields:None,is_recursive:false,is_extension:false,tag:None,enumerated_identifiers:None,enumerated_discriminants:None,decode_fn:Some(decode_TestString),encode_fn:Some(encode_TestString),clone_fn:Some(clone_TestString),get_field_fn:None,set_field_fn:None,choice_variant_index_fn:None,}}
        pub static  TEST_STRING_VAL: LazyLock<TestString> = LazyLock::new(||
            TestString(GeneralString::try_from(String::from("012345")).unwrap())
        );
        }"#
);

e2e_pdu!(
    general_range,
    r#" Test-String ::= GeneralString SIZE (4..6)
        test-string-val Test-String ::= "012345""#,
    r#" #[derive(AsnType, Metadata, Debug, Clone, Decode, Encode, PartialEq, Eq, Hash)]
        #[rasn(delegate, identifier = "Test-String", size("4..=6"))]
        pub struct TestString(pub GeneralString);
        const TESTSTRING_CONSTRAINTS:&[rasn::types::Constraint]=&[rasn::types::Constraint::Size(rasn::types::constraints::Extensible::new(rasn::types::constraints::Size::new(rasn::types::constraints::Bounded::Range{start:Some(4usize),end:Some(6usize),},)).set_extensible(false),)];
        fn decode_TestString(bytes: &[u8], codec: rasn::Codec,) -> Result<alloc::boxed::Box<dyn core::any::Any>, rasn::error::DecodeError> {
            let value: TestString = codec.decode_from_binary(bytes)?;
            Ok(alloc::boxed::Box::new(value))
        }
        fn encode_TestString(any: &dyn core::any::Any, codec: rasn::Codec,) -> Result<alloc::vec::Vec<u8>, rasn::error::EncodeError> {
            let value = any.downcast_ref::<TestString>().ok_or_else(|| {
                rasn::error::EncodeError::from_kind(rasn::error::EncodeErrorKind::Custom {
                    msg: alloc::format!("Type mismatch: expected {}", stringify!(TestString)),
                }, codec,)
            })?;
            codec.encode_to_binary(value)
        }
        fn clone_TestString(any: &dyn core::any::Any) -> alloc::boxed::Box<dyn core::any::Any> {
            let value = any.downcast_ref::<TestString>().expect("Type mismatch in clone_fn");
            alloc::boxed::Box::new(value.clone())
        }
        inventory::submit!{rasn::types::TypeMetadata{name:stringify!(TestString),identifier:Some("Test-String"),asn_type_name:"GeneralString",optionality:rasn::types::FieldOptionality::Required,is_extensible:false,constraints:TESTSTRING_CONSTRAINTS,fields:None,is_recursive:false,is_extension:false,tag:None,enumerated_identifiers:None,enumerated_discriminants:None,decode_fn:Some(decode_TestString),encode_fn:Some(encode_TestString),clone_fn:Some(clone_TestString),get_field_fn:None,set_field_fn:None,choice_variant_index_fn:None,}}
        pub static TEST_STRING_VAL: LazyLock<TestString> = LazyLock::new(||
            TestString(GeneralString::try_from(String::from("012345")).unwrap())
        );
        }"#
);

e2e_pdu!(
    general_range_ext,
    r#" Test-String ::= GeneralString SIZE (4..6,...)
        test-string-val Test-String ::= "012345""#,
    r#" #[derive(AsnType, Metadata, Debug, Clone, Decode, Encode, PartialEq, Eq, Hash)]
        #[rasn(delegate, identifier = "Test-String", size("4..=6", extensible))]
        pub struct TestString(pub GeneralString);
        const TESTSTRING_CONSTRAINTS:&[rasn::types::Constraint]=&[rasn::types::Constraint::Size(rasn::types::constraints::Extensible::new(rasn::types::constraints::Size::new(rasn::types::constraints::Bounded::Range{start:Some(4usize),end:Some(6usize),},)).set_extensible(true),)];
        fn decode_TestString(bytes: &[u8], codec: rasn::Codec,) -> Result<alloc::boxed::Box<dyn core::any::Any>, rasn::error::DecodeError> {
            let value: TestString = codec.decode_from_binary(bytes)?;
            Ok(alloc::boxed::Box::new(value))
        }
        fn encode_TestString(any: &dyn core::any::Any, codec: rasn::Codec,) -> Result<alloc::vec::Vec<u8>, rasn::error::EncodeError> {
            let value = any.downcast_ref::<TestString>().ok_or_else(|| {
                rasn::error::EncodeError::from_kind(rasn::error::EncodeErrorKind::Custom {
                    msg: alloc::format!("Type mismatch: expected {}", stringify!(TestString)),
                }, codec,)
            })?;
            codec.encode_to_binary(value)
        }
        fn clone_TestString(any: &dyn core::any::Any) -> alloc::boxed::Box<dyn core::any::Any> {
            let value = any.downcast_ref::<TestString>().expect("Type mismatch in clone_fn");
            alloc::boxed::Box::new(value.clone())
        }
        inventory::submit!{rasn::types::TypeMetadata{name:stringify!(TestString),identifier:Some("Test-String"),asn_type_name:"GeneralString",optionality:rasn::types::FieldOptionality::Required,is_extensible:false,constraints:TESTSTRING_CONSTRAINTS,fields:None,is_recursive:false,is_extension:false,tag:None,enumerated_identifiers:None,enumerated_discriminants:None,decode_fn:Some(decode_TestString),encode_fn:Some(encode_TestString),clone_fn:Some(clone_TestString),get_field_fn:None,set_field_fn:None,choice_variant_index_fn:None,}}
        pub static TEST_STRING_VAL: LazyLock<TestString> = LazyLock::new(||
            TestString(GeneralString::try_from(String::from("012345")).unwrap())
        );
        }"#
);

e2e_pdu!(
    graphic,
    r#" Test-String ::= GraphicString
        test-string-val Test-String ::= "012345""#,
    r#" #[derive(AsnType, Metadata, Debug, Clone, Decode, Encode, PartialEq, Eq, Hash)]
        #[rasn(delegate, identifier = "Test-String")]
        pub struct TestString(pub GraphicString);
        fn decode_TestString(bytes: &[u8], codec: rasn::Codec,) -> Result<alloc::boxed::Box<dyn core::any::Any>, rasn::error::DecodeError> {
            let value: TestString = codec.decode_from_binary(bytes)?;
            Ok(alloc::boxed::Box::new(value))
        }
        fn encode_TestString(any: &dyn core::any::Any, codec: rasn::Codec,) -> Result<alloc::vec::Vec<u8>, rasn::error::EncodeError> {
            let value = any.downcast_ref::<TestString>().ok_or_else(|| {
                rasn::error::EncodeError::from_kind(rasn::error::EncodeErrorKind::Custom {
                    msg: alloc::format!("Type mismatch: expected {}", stringify!(TestString)),
                }, codec,)
            })?;
            codec.encode_to_binary(value)
        }
        fn clone_TestString(any: &dyn core::any::Any) -> alloc::boxed::Box<dyn core::any::Any> {
            let value = any.downcast_ref::<TestString>().expect("Type mismatch in clone_fn");
            alloc::boxed::Box::new(value.clone())
        }
        inventory::submit!{rasn::types::TypeMetadata{name:stringify!(TestString),identifier:Some("Test-String"),asn_type_name:"GraphicString",optionality:rasn::types::FieldOptionality::Required,is_extensible:false,constraints:&[],fields:None,is_recursive:false,is_extension:false,tag:None,enumerated_identifiers:None,enumerated_discriminants:None,decode_fn:Some(decode_TestString),encode_fn:Some(encode_TestString),clone_fn:Some(clone_TestString),get_field_fn:None,set_field_fn:None,choice_variant_index_fn:None,}}
        pub static TEST_STRING_VAL: LazyLock<TestString> = LazyLock::new(||
            TestString(GraphicString::try_from(String::from("012345")).unwrap())
        );
        }"#
);

e2e_pdu!(
    graphic_strict,
    r#" Test-String ::= GraphicString SIZE (4)
        test-string-val Test-String ::= "012345""#,
    r#" #[derive(AsnType, Metadata, Debug, Clone, Decode, Encode, PartialEq, Eq, Hash)]
        #[rasn(delegate, identifier = "Test-String", size("4"))]
        pub struct TestString(pub GraphicString);
        const TESTSTRING_CONSTRAINTS:&[rasn::types::Constraint]=&[rasn::types::Constraint::Size(rasn::types::constraints::Extensible::new(rasn::types::constraints::Size::new(rasn::types::constraints::Bounded::Single(4usize),)).set_extensible(false),)];
        fn decode_TestString(bytes: &[u8], codec: rasn::Codec,) -> Result<alloc::boxed::Box<dyn core::any::Any>, rasn::error::DecodeError> {
            let value: TestString = codec.decode_from_binary(bytes)?;
            Ok(alloc::boxed::Box::new(value))
        }
        fn encode_TestString(any: &dyn core::any::Any, codec: rasn::Codec,) -> Result<alloc::vec::Vec<u8>, rasn::error::EncodeError> {
            let value = any.downcast_ref::<TestString>().ok_or_else(|| {
                rasn::error::EncodeError::from_kind(rasn::error::EncodeErrorKind::Custom {
                    msg: alloc::format!("Type mismatch: expected {}", stringify!(TestString)),
                }, codec,)
            })?;
            codec.encode_to_binary(value)
        }
        fn clone_TestString(any: &dyn core::any::Any) -> alloc::boxed::Box<dyn core::any::Any> {
            let value = any.downcast_ref::<TestString>().expect("Type mismatch in clone_fn");
            alloc::boxed::Box::new(value.clone())
        }
        inventory::submit!{rasn::types::TypeMetadata{name:stringify!(TestString),identifier:Some("Test-String"),asn_type_name:"GraphicString",optionality:rasn::types::FieldOptionality::Required,is_extensible:false,constraints:TESTSTRING_CONSTRAINTS,fields:None,is_recursive:false,is_extension:false,tag:None,enumerated_identifiers:None,enumerated_discriminants:None,decode_fn:Some(decode_TestString),encode_fn:Some(encode_TestString),clone_fn:Some(clone_TestString),get_field_fn:None,set_field_fn:None,choice_variant_index_fn:None,}}
        pub static TEST_STRING_VAL: LazyLock<TestString> = LazyLock::new(||
            TestString(GraphicString::try_from(String::from("012345")).unwrap())
        );
        }"#
);

e2e_pdu!(
    graphic_strict_ext,
    r#" Test-String ::= GraphicString SIZE (4,...)
        test-string-val Test-String ::= "012345""#,
    r#" #[derive(AsnType, Metadata, Debug, Clone, Decode, Encode, PartialEq, Eq, Hash)]
        #[rasn(delegate, identifier = "Test-String", size("4", extensible))]
        pub struct TestString(pub GraphicString);
        const TESTSTRING_CONSTRAINTS:&[rasn::types::Constraint]=&[rasn::types::Constraint::Size(rasn::types::constraints::Extensible::new(rasn::types::constraints::Size::new(rasn::types::constraints::Bounded::Single(4usize),)).set_extensible(true),)];
        fn decode_TestString(bytes: &[u8], codec: rasn::Codec,) -> Result<alloc::boxed::Box<dyn core::any::Any>, rasn::error::DecodeError> {
            let value: TestString = codec.decode_from_binary(bytes)?;
            Ok(alloc::boxed::Box::new(value))
        }
        fn encode_TestString(any: &dyn core::any::Any, codec: rasn::Codec,) -> Result<alloc::vec::Vec<u8>, rasn::error::EncodeError> {
            let value = any.downcast_ref::<TestString>().ok_or_else(|| {
                rasn::error::EncodeError::from_kind(rasn::error::EncodeErrorKind::Custom {
                    msg: alloc::format!("Type mismatch: expected {}", stringify!(TestString)),
                }, codec,)
            })?;
            codec.encode_to_binary(value)
        }
        fn clone_TestString(any: &dyn core::any::Any) -> alloc::boxed::Box<dyn core::any::Any> {
            let value = any.downcast_ref::<TestString>().expect("Type mismatch in clone_fn");
            alloc::boxed::Box::new(value.clone())
        }
        inventory::submit!{rasn::types::TypeMetadata{name:stringify!(TestString),identifier:Some("Test-String"),asn_type_name:"GraphicString",optionality:rasn::types::FieldOptionality::Required,is_extensible:false,constraints:TESTSTRING_CONSTRAINTS,fields:None,is_recursive:false,is_extension:false,tag:None,enumerated_identifiers:None,enumerated_discriminants:None,decode_fn:Some(decode_TestString),encode_fn:Some(encode_TestString),clone_fn:Some(clone_TestString),get_field_fn:None,set_field_fn:None,choice_variant_index_fn:None,}}
        pub static TEST_STRING_VAL: LazyLock<TestString> = LazyLock::new(||
            TestString(GraphicString::try_from(String::from("012345")).unwrap())
        );
        }"#
);

e2e_pdu!(
    graphic_range,
    r#" Test-String ::= GraphicString SIZE (4..6)
        test-string-val Test-String ::= "012345""#,
    r#" #[derive(AsnType, Metadata, Debug, Clone, Decode, Encode, PartialEq, Eq, Hash)]
        #[rasn(delegate, identifier = "Test-String", size("4..=6"))]
        pub struct TestString(pub GraphicString);
        const TESTSTRING_CONSTRAINTS:&[rasn::types::Constraint]=&[rasn::types::Constraint::Size(rasn::types::constraints::Extensible::new(rasn::types::constraints::Size::new(rasn::types::constraints::Bounded::Range{start:Some(4usize),end:Some(6usize),},)).set_extensible(false),)];
        fn decode_TestString(bytes: &[u8], codec: rasn::Codec,) -> Result<alloc::boxed::Box<dyn core::any::Any>, rasn::error::DecodeError> {
            let value: TestString = codec.decode_from_binary(bytes)?;
            Ok(alloc::boxed::Box::new(value))
        }
        fn encode_TestString(any: &dyn core::any::Any, codec: rasn::Codec,) -> Result<alloc::vec::Vec<u8>, rasn::error::EncodeError> {
            let value = any.downcast_ref::<TestString>().ok_or_else(|| {
                rasn::error::EncodeError::from_kind(rasn::error::EncodeErrorKind::Custom {
                    msg: alloc::format!("Type mismatch: expected {}", stringify!(TestString)),
                }, codec,)
            })?;
            codec.encode_to_binary(value)
        }
        fn clone_TestString(any: &dyn core::any::Any) -> alloc::boxed::Box<dyn core::any::Any> {
            let value = any.downcast_ref::<TestString>().expect("Type mismatch in clone_fn");
            alloc::boxed::Box::new(value.clone())
        }
        inventory::submit!{rasn::types::TypeMetadata{name:stringify!(TestString),identifier:Some("Test-String"),asn_type_name:"GraphicString",optionality:rasn::types::FieldOptionality::Required,is_extensible:false,constraints:TESTSTRING_CONSTRAINTS,fields:None,is_recursive:false,is_extension:false,tag:None,enumerated_identifiers:None,enumerated_discriminants:None,decode_fn:Some(decode_TestString),encode_fn:Some(encode_TestString),clone_fn:Some(clone_TestString),get_field_fn:None,set_field_fn:None,choice_variant_index_fn:None,}}
        pub static TEST_STRING_VAL: LazyLock<TestString> = LazyLock::new(||
            TestString(GraphicString::try_from(String::from("012345")).unwrap())
        );
        }"#
);

e2e_pdu!(
    graphic_range_ext,
    r#" Test-String ::= GraphicString SIZE (4..6,...)
        test-string-val Test-String ::= "012345""#,
    r#" #[derive(AsnType, Metadata, Debug, Clone, Decode, Encode, PartialEq, Eq, Hash)]
        #[rasn(delegate, identifier = "Test-String", size("4..=6", extensible))]
        pub struct TestString(pub GraphicString);
        const TESTSTRING_CONSTRAINTS:&[rasn::types::Constraint]=&[rasn::types::Constraint::Size(rasn::types::constraints::Extensible::new(rasn::types::constraints::Size::new(rasn::types::constraints::Bounded::Range{start:Some(4usize),end:Some(6usize),},)).set_extensible(true),)];
        fn decode_TestString(bytes: &[u8], codec: rasn::Codec,) -> Result<alloc::boxed::Box<dyn core::any::Any>, rasn::error::DecodeError> {
            let value: TestString = codec.decode_from_binary(bytes)?;
            Ok(alloc::boxed::Box::new(value))
        }
        fn encode_TestString(any: &dyn core::any::Any, codec: rasn::Codec,) -> Result<alloc::vec::Vec<u8>, rasn::error::EncodeError> {
            let value = any.downcast_ref::<TestString>().ok_or_else(|| {
                rasn::error::EncodeError::from_kind(rasn::error::EncodeErrorKind::Custom {
                    msg: alloc::format!("Type mismatch: expected {}", stringify!(TestString)),
                }, codec,)
            })?;
            codec.encode_to_binary(value)
        }
        fn clone_TestString(any: &dyn core::any::Any) -> alloc::boxed::Box<dyn core::any::Any> {
            let value = any.downcast_ref::<TestString>().expect("Type mismatch in clone_fn");
            alloc::boxed::Box::new(value.clone())
        }
        inventory::submit!{rasn::types::TypeMetadata{name:stringify!(TestString),identifier:Some("Test-String"),asn_type_name:"GraphicString",optionality:rasn::types::FieldOptionality::Required,is_extensible:false,constraints:TESTSTRING_CONSTRAINTS,fields:None,is_recursive:false,is_extension:false,tag:None,enumerated_identifiers:None,enumerated_discriminants:None,decode_fn:Some(decode_TestString),encode_fn:Some(encode_TestString),clone_fn:Some(clone_TestString),get_field_fn:None,set_field_fn:None,choice_variant_index_fn:None,}}
        pub static TEST_STRING_VAL: LazyLock<TestString> = LazyLock::new(||
            TestString(GraphicString::try_from(String::from("012345")).unwrap())
        );
        }"#
);

e2e_pdu!(
    utf8,
    r#" Test-String ::= UTF8String
        test-string-val Test-String ::= "012345""#,
    r#" #[derive(AsnType, Metadata, Debug, Clone, Decode, Encode, PartialEq, Eq, Hash)]
        #[rasn(delegate, identifier = "Test-String")]
        pub struct TestString(pub Utf8String);
        fn decode_TestString(bytes: &[u8], codec: rasn::Codec,) -> Result<alloc::boxed::Box<dyn core::any::Any>, rasn::error::DecodeError> {
            let value: TestString = codec.decode_from_binary(bytes)?;
            Ok(alloc::boxed::Box::new(value))
        }
        fn encode_TestString(any: &dyn core::any::Any, codec: rasn::Codec,) -> Result<alloc::vec::Vec<u8>, rasn::error::EncodeError> {
            let value = any.downcast_ref::<TestString>().ok_or_else(|| {
                rasn::error::EncodeError::from_kind(rasn::error::EncodeErrorKind::Custom {
                    msg: alloc::format!("Type mismatch: expected {}", stringify!(TestString)),
                }, codec,)
            })?;
            codec.encode_to_binary(value)
        }
        fn clone_TestString(any: &dyn core::any::Any) -> alloc::boxed::Box<dyn core::any::Any> {
            let value = any.downcast_ref::<TestString>().expect("Type mismatch in clone_fn");
            alloc::boxed::Box::new(value.clone())
        }
        inventory::submit!{rasn::types::TypeMetadata{name:stringify!(TestString),identifier:Some("Test-String"),asn_type_name:"UTF8String",optionality:rasn::types::FieldOptionality::Required,is_extensible:false,constraints:&[],fields:None,is_recursive:false,is_extension:false,tag:None,enumerated_identifiers:None,enumerated_discriminants:None,decode_fn:Some(decode_TestString),encode_fn:Some(encode_TestString),clone_fn:Some(clone_TestString),get_field_fn:None,set_field_fn:None,choice_variant_index_fn:None,}}
        pub static TEST_STRING_VAL: LazyLock<TestString> = LazyLock::new(||
            TestString(String::from("012345"))
        );
        }"#
);
e2e_pdu!(
    utf8_strict,
    r#" Test-String ::= UTF8String SIZE (4)
        test-string-val Test-String ::= "012345""#,
    r#" #[derive(AsnType, Metadata, Debug, Clone, Decode, Encode, PartialEq, Eq, Hash)]
        #[rasn(delegate, identifier = "Test-String", size("4"))]
        pub struct TestString(pub Utf8String);
        const TESTSTRING_CONSTRAINTS:&[rasn::types::Constraint]=&[rasn::types::Constraint::Size(rasn::types::constraints::Extensible::new(rasn::types::constraints::Size::new(rasn::types::constraints::Bounded::Single(4usize),)).set_extensible(false),)];
        fn decode_TestString(bytes: &[u8], codec: rasn::Codec,) -> Result<alloc::boxed::Box<dyn core::any::Any>, rasn::error::DecodeError> {
            let value: TestString = codec.decode_from_binary(bytes)?;
            Ok(alloc::boxed::Box::new(value))
        }
        fn encode_TestString(any: &dyn core::any::Any, codec: rasn::Codec,) -> Result<alloc::vec::Vec<u8>, rasn::error::EncodeError> {
            let value = any.downcast_ref::<TestString>().ok_or_else(|| {
                rasn::error::EncodeError::from_kind(rasn::error::EncodeErrorKind::Custom {
                    msg: alloc::format!("Type mismatch: expected {}", stringify!(TestString)),
                }, codec,)
            })?;
            codec.encode_to_binary(value)
        }
        fn clone_TestString(any: &dyn core::any::Any) -> alloc::boxed::Box<dyn core::any::Any> {
            let value = any.downcast_ref::<TestString>().expect("Type mismatch in clone_fn");
            alloc::boxed::Box::new(value.clone())
        }
        inventory::submit!{rasn::types::TypeMetadata{name:stringify!(TestString),identifier:Some("Test-String"),asn_type_name:"UTF8String",optionality:rasn::types::FieldOptionality::Required,is_extensible:false,constraints:TESTSTRING_CONSTRAINTS,fields:None,is_recursive:false,is_extension:false,tag:None,enumerated_identifiers:None,enumerated_discriminants:None,decode_fn:Some(decode_TestString),encode_fn:Some(encode_TestString),clone_fn:Some(clone_TestString),get_field_fn:None,set_field_fn:None,choice_variant_index_fn:None,}}
        pub static TEST_STRING_VAL: LazyLock<TestString> = LazyLock::new(||
            TestString(String::from("012345"))
        );
        }"#
);

e2e_pdu!(
    utf8_strict_ext,
    r#" Test-String ::= UTF8String SIZE (4,...)
        test-string-val Test-String ::= "012345""#,
    r#" #[derive(AsnType, Metadata, Debug, Clone, Decode, Encode, PartialEq, Eq, Hash)]
        #[rasn(delegate, identifier = "Test-String", size("4", extensible))]
        pub struct TestString(pub Utf8String);
        const TESTSTRING_CONSTRAINTS:&[rasn::types::Constraint]=&[rasn::types::Constraint::Size(rasn::types::constraints::Extensible::new(rasn::types::constraints::Size::new(rasn::types::constraints::Bounded::Single(4usize),)).set_extensible(true),)];
        fn decode_TestString(bytes: &[u8], codec: rasn::Codec,) -> Result<alloc::boxed::Box<dyn core::any::Any>, rasn::error::DecodeError> {
            let value: TestString = codec.decode_from_binary(bytes)?;
            Ok(alloc::boxed::Box::new(value))
        }
        fn encode_TestString(any: &dyn core::any::Any, codec: rasn::Codec,) -> Result<alloc::vec::Vec<u8>, rasn::error::EncodeError> {
            let value = any.downcast_ref::<TestString>().ok_or_else(|| {
                rasn::error::EncodeError::from_kind(rasn::error::EncodeErrorKind::Custom {
                    msg: alloc::format!("Type mismatch: expected {}", stringify!(TestString)),
                }, codec,)
            })?;
            codec.encode_to_binary(value)
        }
        fn clone_TestString(any: &dyn core::any::Any) -> alloc::boxed::Box<dyn core::any::Any> {
            let value = any.downcast_ref::<TestString>().expect("Type mismatch in clone_fn");
            alloc::boxed::Box::new(value.clone())
        }
        inventory::submit!{rasn::types::TypeMetadata{name:stringify!(TestString),identifier:Some("Test-String"),asn_type_name:"UTF8String",optionality:rasn::types::FieldOptionality::Required,is_extensible:false,constraints:TESTSTRING_CONSTRAINTS,fields:None,is_recursive:false,is_extension:false,tag:None,enumerated_identifiers:None,enumerated_discriminants:None,decode_fn:Some(decode_TestString),encode_fn:Some(encode_TestString),clone_fn:Some(clone_TestString),get_field_fn:None,set_field_fn:None,choice_variant_index_fn:None,}}
        pub static TEST_STRING_VAL: LazyLock<TestString> = LazyLock::new(||
            TestString(String::from("012345"))
        );
        }"#
);

e2e_pdu!(
    utf8_range,
    r#" Test-String ::= UTF8String SIZE (4..6)
        test-string-val Test-String ::= "012345""#,
    r#" #[derive(AsnType, Metadata, Debug, Clone, Decode, Encode, PartialEq, Eq, Hash)]
        #[rasn(delegate, identifier = "Test-String", size("4..=6"))]
        pub struct TestString(pub Utf8String);
        const TESTSTRING_CONSTRAINTS:&[rasn::types::Constraint]=&[rasn::types::Constraint::Size(rasn::types::constraints::Extensible::new(rasn::types::constraints::Size::new(rasn::types::constraints::Bounded::Range{start:Some(4usize),end:Some(6usize),},)).set_extensible(false),)];
        fn decode_TestString(bytes: &[u8], codec: rasn::Codec,) -> Result<alloc::boxed::Box<dyn core::any::Any>, rasn::error::DecodeError> {
            let value: TestString = codec.decode_from_binary(bytes)?;
            Ok(alloc::boxed::Box::new(value))
        }
        fn encode_TestString(any: &dyn core::any::Any, codec: rasn::Codec,) -> Result<alloc::vec::Vec<u8>, rasn::error::EncodeError> {
            let value = any.downcast_ref::<TestString>().ok_or_else(|| {
                rasn::error::EncodeError::from_kind(rasn::error::EncodeErrorKind::Custom {
                    msg: alloc::format!("Type mismatch: expected {}", stringify!(TestString)),
                }, codec,)
            })?;
            codec.encode_to_binary(value)
        }
        fn clone_TestString(any: &dyn core::any::Any) -> alloc::boxed::Box<dyn core::any::Any> {
            let value = any.downcast_ref::<TestString>().expect("Type mismatch in clone_fn");
            alloc::boxed::Box::new(value.clone())
        }
        inventory::submit!{rasn::types::TypeMetadata{name:stringify!(TestString),identifier:Some("Test-String"),asn_type_name:"UTF8String",optionality:rasn::types::FieldOptionality::Required,is_extensible:false,constraints:TESTSTRING_CONSTRAINTS,fields:None,is_recursive:false,is_extension:false,tag:None,enumerated_identifiers:None,enumerated_discriminants:None,decode_fn:Some(decode_TestString),encode_fn:Some(encode_TestString),clone_fn:Some(clone_TestString),get_field_fn:None,set_field_fn:None,choice_variant_index_fn:None,}}
        pub static TEST_STRING_VAL: LazyLock<TestString> = LazyLock::new(||
            TestString(String::from("012345"))
        );
        }"#
);

e2e_pdu!(
    utf8_range_ext,
    r#" Test-String ::= UTF8String SIZE (4..6,...)
        test-string-val Test-String ::= "012345""#,
    r#" #[derive(AsnType, Metadata, Debug, Clone, Decode, Encode, PartialEq, Eq, Hash)]
        #[rasn(delegate, identifier = "Test-String", size("4..=6", extensible))]
        pub struct TestString(pub Utf8String);
        const TESTSTRING_CONSTRAINTS:&[rasn::types::Constraint]=&[rasn::types::Constraint::Size(rasn::types::constraints::Extensible::new(rasn::types::constraints::Size::new(rasn::types::constraints::Bounded::Range{start:Some(4usize),end:Some(6usize),},)).set_extensible(true),)];
        fn decode_TestString(bytes: &[u8], codec: rasn::Codec,) -> Result<alloc::boxed::Box<dyn core::any::Any>, rasn::error::DecodeError> {
            let value: TestString = codec.decode_from_binary(bytes)?;
            Ok(alloc::boxed::Box::new(value))
        }
        fn encode_TestString(any: &dyn core::any::Any, codec: rasn::Codec,) -> Result<alloc::vec::Vec<u8>, rasn::error::EncodeError> {
            let value = any.downcast_ref::<TestString>().ok_or_else(|| {
                rasn::error::EncodeError::from_kind(rasn::error::EncodeErrorKind::Custom {
                    msg: alloc::format!("Type mismatch: expected {}", stringify!(TestString)),
                }, codec,)
            })?;
            codec.encode_to_binary(value)
        }
        fn clone_TestString(any: &dyn core::any::Any) -> alloc::boxed::Box<dyn core::any::Any> {
            let value = any.downcast_ref::<TestString>().expect("Type mismatch in clone_fn");
            alloc::boxed::Box::new(value.clone())
        }
        inventory::submit!{rasn::types::TypeMetadata{name:stringify!(TestString),identifier:Some("Test-String"),asn_type_name:"UTF8String",optionality:rasn::types::FieldOptionality::Required,is_extensible:false,constraints:TESTSTRING_CONSTRAINTS,fields:None,is_recursive:false,is_extension:false,tag:None,enumerated_identifiers:None,enumerated_discriminants:None,decode_fn:Some(decode_TestString),encode_fn:Some(encode_TestString),clone_fn:Some(clone_TestString),get_field_fn:None,set_field_fn:None,choice_variant_index_fn:None,}}
        pub static TEST_STRING_VAL: LazyLock<TestString> = LazyLock::new(||
            TestString(String::from("012345"))
        );
        }"#
);

e2e_pdu!(
    visible,
    r#" Test-String ::= VisibleString
        test-string-val Test-String ::= "012345""#,
    r#" #[derive(AsnType, Metadata, Debug, Clone, Decode, Encode, PartialEq, Eq, Hash)]
        #[rasn(delegate, identifier = "Test-String")]
        pub struct TestString(pub VisibleString);
        fn decode_TestString(bytes: &[u8], codec: rasn::Codec,) -> Result<alloc::boxed::Box<dyn core::any::Any>, rasn::error::DecodeError> {
            let value: TestString = codec.decode_from_binary(bytes)?;
            Ok(alloc::boxed::Box::new(value))
        }
        fn encode_TestString(any: &dyn core::any::Any, codec: rasn::Codec,) -> Result<alloc::vec::Vec<u8>, rasn::error::EncodeError> {
            let value = any.downcast_ref::<TestString>().ok_or_else(|| {
                rasn::error::EncodeError::from_kind(rasn::error::EncodeErrorKind::Custom {
                    msg: alloc::format!("Type mismatch: expected {}", stringify!(TestString)),
                }, codec,)
            })?;
            codec.encode_to_binary(value)
        }
        fn clone_TestString(any: &dyn core::any::Any) -> alloc::boxed::Box<dyn core::any::Any> {
            let value = any.downcast_ref::<TestString>().expect("Type mismatch in clone_fn");
            alloc::boxed::Box::new(value.clone())
        }
        inventory::submit!{rasn::types::TypeMetadata{name:stringify!(TestString),identifier:Some("Test-String"),asn_type_name:"VisibleString",optionality:rasn::types::FieldOptionality::Required,is_extensible:false,constraints:&[],fields:None,is_recursive:false,is_extension:false,tag:None,enumerated_identifiers:None,enumerated_discriminants:None,decode_fn:Some(decode_TestString),encode_fn:Some(encode_TestString),clone_fn:Some(clone_TestString),get_field_fn:None,set_field_fn:None,choice_variant_index_fn:None,}}
        pub static TEST_STRING_VAL: LazyLock<TestString> = LazyLock::new(||
            TestString(VisibleString::try_from("012345").unwrap())
        );
        }"#
);
e2e_pdu!(
    visible_strict,
    r#" Test-String ::= VisibleString SIZE (4)
        test-string-val Test-String ::= "012345""#,
    r#" #[derive(AsnType, Metadata, Debug, Clone, Decode, Encode, PartialEq, Eq, Hash)]
        #[rasn(delegate, identifier = "Test-String", size("4"))]
        pub struct TestString(pub VisibleString);
        const TESTSTRING_CONSTRAINTS:&[rasn::types::Constraint]=&[rasn::types::Constraint::Size(rasn::types::constraints::Extensible::new(rasn::types::constraints::Size::new(rasn::types::constraints::Bounded::Single(4usize),)).set_extensible(false),)];
        fn decode_TestString(bytes: &[u8], codec: rasn::Codec,) -> Result<alloc::boxed::Box<dyn core::any::Any>, rasn::error::DecodeError> {
            let value: TestString = codec.decode_from_binary(bytes)?;
            Ok(alloc::boxed::Box::new(value))
        }
        fn encode_TestString(any: &dyn core::any::Any, codec: rasn::Codec,) -> Result<alloc::vec::Vec<u8>, rasn::error::EncodeError> {
            let value = any.downcast_ref::<TestString>().ok_or_else(|| {
                rasn::error::EncodeError::from_kind(rasn::error::EncodeErrorKind::Custom {
                    msg: alloc::format!("Type mismatch: expected {}", stringify!(TestString)),
                }, codec,)
            })?;
            codec.encode_to_binary(value)
        }
        fn clone_TestString(any: &dyn core::any::Any) -> alloc::boxed::Box<dyn core::any::Any> {
            let value = any.downcast_ref::<TestString>().expect("Type mismatch in clone_fn");
            alloc::boxed::Box::new(value.clone())
        }
        inventory::submit!{rasn::types::TypeMetadata{name:stringify!(TestString),identifier:Some("Test-String"),asn_type_name:"VisibleString",optionality:rasn::types::FieldOptionality::Required,is_extensible:false,constraints:TESTSTRING_CONSTRAINTS,fields:None,is_recursive:false,is_extension:false,tag:None,enumerated_identifiers:None,enumerated_discriminants:None,decode_fn:Some(decode_TestString),encode_fn:Some(encode_TestString),clone_fn:Some(clone_TestString),get_field_fn:None,set_field_fn:None,choice_variant_index_fn:None,}}
        pub static TEST_STRING_VAL: LazyLock<TestString> = LazyLock::new(||
            TestString(VisibleString::try_from("012345").unwrap())
        );
        }"#
);

e2e_pdu!(
    visible_strict_ext,
    r#" Test-String ::= VisibleString SIZE (4,...)
        test-string-val Test-String ::= "012345""#,
    r#" #[derive(AsnType, Metadata, Debug, Clone, Decode, Encode, PartialEq, Eq, Hash)]
        #[rasn(delegate, identifier = "Test-String", size("4", extensible))]
        pub struct TestString(pub VisibleString);
        const TESTSTRING_CONSTRAINTS:&[rasn::types::Constraint]=&[rasn::types::Constraint::Size(rasn::types::constraints::Extensible::new(rasn::types::constraints::Size::new(rasn::types::constraints::Bounded::Single(4usize),)).set_extensible(true),)];
        fn decode_TestString(bytes: &[u8], codec: rasn::Codec,) -> Result<alloc::boxed::Box<dyn core::any::Any>, rasn::error::DecodeError> {
            let value: TestString = codec.decode_from_binary(bytes)?;
            Ok(alloc::boxed::Box::new(value))
        }
        fn encode_TestString(any: &dyn core::any::Any, codec: rasn::Codec,) -> Result<alloc::vec::Vec<u8>, rasn::error::EncodeError> {
            let value = any.downcast_ref::<TestString>().ok_or_else(|| {
                rasn::error::EncodeError::from_kind(rasn::error::EncodeErrorKind::Custom {
                    msg: alloc::format!("Type mismatch: expected {}", stringify!(TestString)),
                }, codec,)
            })?;
            codec.encode_to_binary(value)
        }
        fn clone_TestString(any: &dyn core::any::Any) -> alloc::boxed::Box<dyn core::any::Any> {
            let value = any.downcast_ref::<TestString>().expect("Type mismatch in clone_fn");
            alloc::boxed::Box::new(value.clone())
        }
        inventory::submit!{rasn::types::TypeMetadata{name:stringify!(TestString),identifier:Some("Test-String"),asn_type_name:"VisibleString",optionality:rasn::types::FieldOptionality::Required,is_extensible:false,constraints:TESTSTRING_CONSTRAINTS,fields:None,is_recursive:false,is_extension:false,tag:None,enumerated_identifiers:None,enumerated_discriminants:None,decode_fn:Some(decode_TestString),encode_fn:Some(encode_TestString),clone_fn:Some(clone_TestString),get_field_fn:None,set_field_fn:None,choice_variant_index_fn:None,}}
        pub static TEST_STRING_VAL: LazyLock<TestString> = LazyLock::new(||
            TestString(VisibleString::try_from("012345").unwrap())
        );
        }"#
);

e2e_pdu!(
    visible_range,
    r#" Test-String ::= VisibleString SIZE (4..6)
        test-string-val Test-String ::= "012345""#,
    r#" #[derive(AsnType, Metadata, Debug, Clone, Decode, Encode, PartialEq, Eq, Hash)]
        #[rasn(delegate, identifier = "Test-String", size("4..=6"))]
        pub struct TestString(pub VisibleString);
        const TESTSTRING_CONSTRAINTS:&[rasn::types::Constraint]=&[rasn::types::Constraint::Size(rasn::types::constraints::Extensible::new(rasn::types::constraints::Size::new(rasn::types::constraints::Bounded::Range{start:Some(4usize),end:Some(6usize),},)).set_extensible(false),)];
        fn decode_TestString(bytes: &[u8], codec: rasn::Codec,) -> Result<alloc::boxed::Box<dyn core::any::Any>, rasn::error::DecodeError> {
            let value: TestString = codec.decode_from_binary(bytes)?;
            Ok(alloc::boxed::Box::new(value))
        }
        fn encode_TestString(any: &dyn core::any::Any, codec: rasn::Codec,) -> Result<alloc::vec::Vec<u8>, rasn::error::EncodeError> {
            let value = any.downcast_ref::<TestString>().ok_or_else(|| {
                rasn::error::EncodeError::from_kind(rasn::error::EncodeErrorKind::Custom {
                    msg: alloc::format!("Type mismatch: expected {}", stringify!(TestString)),
                }, codec,)
            })?;
            codec.encode_to_binary(value)
        }
        fn clone_TestString(any: &dyn core::any::Any) -> alloc::boxed::Box<dyn core::any::Any> {
            let value = any.downcast_ref::<TestString>().expect("Type mismatch in clone_fn");
            alloc::boxed::Box::new(value.clone())
        }
        inventory::submit!{rasn::types::TypeMetadata{name:stringify!(TestString),identifier:Some("Test-String"),asn_type_name:"VisibleString",optionality:rasn::types::FieldOptionality::Required,is_extensible:false,constraints:TESTSTRING_CONSTRAINTS,fields:None,is_recursive:false,is_extension:false,tag:None,enumerated_identifiers:None,enumerated_discriminants:None,decode_fn:Some(decode_TestString),encode_fn:Some(encode_TestString),clone_fn:Some(clone_TestString),get_field_fn:None,set_field_fn:None,choice_variant_index_fn:None,}}
        pub static TEST_STRING_VAL: LazyLock<TestString> = LazyLock::new(||
            TestString(VisibleString::try_from("012345").unwrap())
        );
        }"#
);

e2e_pdu!(
    visible_range_ext,
    r#" Test-String ::= VisibleString SIZE (4..6,...)
        test-string-val Test-String ::= "012345""#,
    r#" #[derive(AsnType, Metadata, Debug, Clone, Decode, Encode, PartialEq, Eq, Hash)]
        #[rasn(delegate, identifier = "Test-String", size("4..=6", extensible))]
        pub struct TestString(pub VisibleString);
        const TESTSTRING_CONSTRAINTS:&[rasn::types::Constraint]=&[rasn::types::Constraint::Size(rasn::types::constraints::Extensible::new(rasn::types::constraints::Size::new(rasn::types::constraints::Bounded::Range{start:Some(4usize),end:Some(6usize),},)).set_extensible(true),)];
        fn decode_TestString(bytes: &[u8], codec: rasn::Codec,) -> Result<alloc::boxed::Box<dyn core::any::Any>, rasn::error::DecodeError> {
            let value: TestString = codec.decode_from_binary(bytes)?;
            Ok(alloc::boxed::Box::new(value))
        }
        fn encode_TestString(any: &dyn core::any::Any, codec: rasn::Codec,) -> Result<alloc::vec::Vec<u8>, rasn::error::EncodeError> {
            let value = any.downcast_ref::<TestString>().ok_or_else(|| {
                rasn::error::EncodeError::from_kind(rasn::error::EncodeErrorKind::Custom {
                    msg: alloc::format!("Type mismatch: expected {}", stringify!(TestString)),
                }, codec,)
            })?;
            codec.encode_to_binary(value)
        }
        fn clone_TestString(any: &dyn core::any::Any) -> alloc::boxed::Box<dyn core::any::Any> {
            let value = any.downcast_ref::<TestString>().expect("Type mismatch in clone_fn");
            alloc::boxed::Box::new(value.clone())
        }
        inventory::submit!{rasn::types::TypeMetadata{name:stringify!(TestString),identifier:Some("Test-String"),asn_type_name:"VisibleString",optionality:rasn::types::FieldOptionality::Required,is_extensible:false,constraints:TESTSTRING_CONSTRAINTS,fields:None,is_recursive:false,is_extension:false,tag:None,enumerated_identifiers:None,enumerated_discriminants:None,decode_fn:Some(decode_TestString),encode_fn:Some(encode_TestString),clone_fn:Some(clone_TestString),get_field_fn:None,set_field_fn:None,choice_variant_index_fn:None,}}
        pub static TEST_STRING_VAL: LazyLock<TestString> = LazyLock::new(||
            TestString(VisibleString::try_from("012345").unwrap())
        );
        }"#
);

e2e_pdu!(
    visible_from,
    r#" FQDN ::= VisibleString(FROM ("a".."z" | "A".."Z" | "0".."9" | ".-")) (SIZE (1..255))"#,
    r#" #[derive(AsnType, Metadata, Debug, Clone, Decode, Encode, PartialEq, Eq, Hash)]
        #[rasn(delegate, size("1..=255"), from("\u{2d}", "\u{2e}", "\u{30}..=\u{39}", "\u{41}..=\u{5a}", "\u{61}..=\u{7a}"))]
        pub struct FQDN(pub VisibleString);
        const FQDN_CONSTRAINTS:&[rasn::types::Constraint]=&[rasn::types::Constraint::Size(rasn::types::constraints::Extensible::new(rasn::types::constraints::Size::new(rasn::types::constraints::Bounded::Range{start:Some(1usize),end:Some(255usize),},)).set_extensible(false),)];
        fn decode_FQDN(bytes: &[u8], codec: rasn::Codec,) -> Result<alloc::boxed::Box<dyn core::any::Any>, rasn::error::DecodeError> {
            let value: FQDN = codec.decode_from_binary(bytes)?;
            Ok(alloc::boxed::Box::new(value))
        }
        fn encode_FQDN(any: &dyn core::any::Any, codec: rasn::Codec,) -> Result<alloc::vec::Vec<u8>, rasn::error::EncodeError> {
            let value = any.downcast_ref::<FQDN>().ok_or_else(|| {
                rasn::error::EncodeError::from_kind(rasn::error::EncodeErrorKind::Custom {
                    msg: alloc::format!("Type mismatch: expected {}", stringify!(FQDN)),
                }, codec,)
            })?;
            codec.encode_to_binary(value)
        }
        fn clone_FQDN(any: &dyn core::any::Any) -> alloc::boxed::Box<dyn core::any::Any> {
            let value = any.downcast_ref::<FQDN>().expect("Type mismatch in clone_fn");
            alloc::boxed::Box::new(value.clone())
        }
        inventory::submit!{rasn::types::TypeMetadata{name:stringify!(FQDN),identifier:Some("FQDN"),asn_type_name:"VisibleString",optionality:rasn::types::FieldOptionality::Required,is_extensible:false,constraints:FQDN_CONSTRAINTS,fields:None,is_recursive:false,is_extension:false,tag:None,enumerated_identifiers:None,enumerated_discriminants:None,decode_fn:Some(decode_FQDN),encode_fn:Some(encode_FQDN),clone_fn:Some(clone_FQDN),get_field_fn:None,set_field_fn:None,choice_variant_index_fn:None,}}                            }
        "#
);

e2e_pdu!(
    oid_value,
    r#"organizationRoot OBJECT IDENTIFIER ::= { iso(1) identified-organization(3) teletrust(36) gematik(15) organization(2) legal-entity(3) type(1) }"#,
    r#"
        pub static ORGANIZATION_ROOT: LazyLock<ObjectIdentifier> = LazyLock::new(||
            Oid::const_new(&[1u32, 3u32, 36u32, 15u32, 2u32, 3u32, 1u32]).to_owned()
        );
        }"#
);

e2e_pdu!(
    oid_value_with_well_known_references,
    r#"organizationRoot OBJECT IDENTIFIER ::= { iso identified-organization teletrust(36) gematik(15) organization(2) legal-entity(3) type(1) }"#,
    r#"
        pub static ORGANIZATION_ROOT: LazyLock<ObjectIdentifier> = LazyLock::new(||
            Oid::const_new(&[1u32, 3u32, 36u32, 15u32, 2u32, 3u32, 1u32]).to_owned()
        );
        }"#
);

e2e_pdu!(
    oid_value_with_local_references,
    r#"
        organizationRoot OBJECT IDENTIFIER ::= { iso identified-organization teletrust(36) gematik(15) organization(2) legal-entity(3) type(1) }
        oidMedicalPractice OBJECT IDENTIFIER ::= { organizationRoot medicalPractice(2) }
    "#,
    r#"
        pub static OID_MEDICAL_PRACTICE: LazyLock<ObjectIdentifier> = LazyLock::new(|| {
            Oid::new(&[&***ORGANIZATION_ROOT, &[2u32]].concat()).unwrap().to_owned()
        });
        pub static ORGANIZATION_ROOT: LazyLock<ObjectIdentifier> = LazyLock::new(||
            Oid::const_new(&[1u32, 3u32, 36u32, 15u32, 2u32, 3u32, 1u32]).to_owned()
        );
        }"#
);
