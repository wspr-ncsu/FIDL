use rasn_compiler_tests::e2e_pdu;

// This suite contains tests to test x681 Information Object Classes and its
// associated notations
e2e_pdu!(
    information_object,
    rasn_compiler::prelude::RasnConfig {
        opaque_open_types: false,
        ..Default::default()
    },
    r#"
          ERROR ::= CLASS {
            &errorCode ErrorCode UNIQUE,
            &ParameterType
          } WITH SYNTAX { [&ParameterType] IDENTIFIED BY &errorCode }

          ErrorCode ::= CHOICE {
                local INTEGER,
                global OBJECT IDENTIFIER
            }

          Errors ERROR ::= {
              { BOOLEAN IDENTIFIED BY asn-val-security-failure} |
              { INTEGER IDENTIFIED BY asn-val-unknown-branch} |
              { IDENTIFIED BY asn-val-unknown-order} |
              { BIT STRING (SIZE(4)) IDENTIFIED BY local: 4},
              ...
          }

          Actual ::= SEQUENCE {
            errorCode ERROR.&errorCode ({Errors}),
            parameter ERROR.&ParameterType ({Errors}{@errorCode}) OPTIONAL
          }

          asn-val-security-failure ErrorCode ::= local: 1
          asn-val-unknown-branch ErrorCode ::= local: 2
          asn-val-unknown-order ErrorCode ::= local: 3
          "#,
          r#"
    #[derive(AsnType, Metadata, Debug, Clone, Decode, Encode, PartialEq, Eq, Hash)]
    #[rasn(automatic_tags)]
    pub struct Actual {
        #[rasn(identifier = "errorCode")]
        pub error_code: ErrorCode,
        pub parameter: Option<Any>,
    }
    impl Actual {
        pub fn new(error_code: ErrorCode, parameter: Option<Any>) -> Self {
            Self {
                error_code,
                parameter,
            }
        }
    }
    impl Actual {
        pub fn decode_parameter<D: Decoder>(
            &self,
            decoder: &mut D,
        ) -> Result<Errors_ParameterType, D::Error> {
            Errors_ParameterType::decode(decoder, self.parameter.as_ref(), &self.error_code)
        }
    }
    fn decode_field_actual_actualerrorcode(
        bytes: &[u8],
        codec: rasn::Codec,
    ) -> Result<alloc::boxed::Box<dyn core::any::Any>, rasn::error::DecodeError> {
        let value: ErrorCode = codec.decode_from_binary(bytes)?;
        Ok(alloc::boxed::Box::new(value))
    }
    fn encode_field_actual_actualerrorcode(
        any: &dyn core::any::Any,
        codec: rasn::Codec,
    ) -> Result<alloc::vec::Vec<u8>, rasn::error::EncodeError> {
        let value = any.downcast_ref::<ErrorCode>().ok_or_else(|| {
            rasn::error::EncodeError::from_kind(
                rasn::error::EncodeErrorKind::Custom {
                    msg: alloc::format!("Type mismatch: expected {}", stringify!(ErrorCode)),
                },
                codec,
            )
        })?;
        codec.encode_to_binary(value)
    }
    const ACTUALPARAMETER_TABLE_0_LINKED: &[rasn::types::RelationalConstraint] = &[rasn::types::RelationalConstraint{field_name:"errorCode",level:0usize,}];
    const ACTUALPARAMETER_TABLE_0: rasn::types::TableConstraint = rasn::types::TableConstraint{object_set_name:"Errors",linked_fields:ACTUALPARAMETER_TABLE_0_LINKED,};
    const ACTUALPARAMETER_CONSTRAINTS: &[rasn::types::Constraint] = &[rasn::types::Constraint::Table(&ACTUALPARAMETER_TABLE_0)];
    const ACTUAL_FIELDS: &[rasn::types::TypeMetadata] = &[rasn::types::TypeMetadata{name:"errorCode",identifier:Some("errorCode"),asn_type_name:"ErrorCode",optionality:rasn::types::FieldOptionality::Required,is_extensible:false,constraints:&[],fields:None,is_recursive:false,is_extension:false,tag:None,enumerated_identifiers:None,enumerated_discriminants:None,decode_fn:Some(decode_field_actual_actualerrorcode),encode_fn:Some(encode_field_actual_actualerrorcode),clone_fn:None,get_field_fn:None,set_field_fn:None,choice_variant_index_fn:None,},rasn::types::TypeMetadata{name:"parameter",identifier:Some("parameter"),asn_type_name:"OBJECTCLASSFIELD",optionality:rasn::types::FieldOptionality::Optional,is_extensible:false,constraints:ACTUALPARAMETER_CONSTRAINTS,fields:None,is_recursive:false,is_extension:false,tag:None,enumerated_identifiers:None,enumerated_discriminants:None,decode_fn:None,encode_fn:None,clone_fn:None,get_field_fn:None,set_field_fn:None,choice_variant_index_fn:None,},];
        fn decode_Actual(
                bytes: &[u8],
                codec: rasn::Codec,
            ) -> Result<alloc::boxed::Box<dyn core::any::Any>, rasn::error::DecodeError> {
                let value: Actual = codec.decode_from_binary(bytes)?;
                Ok(alloc::boxed::Box::new(value))
            }
            fn encode_Actual(
                any: &dyn core::any::Any,
                codec: rasn::Codec,
            ) -> Result<alloc::vec::Vec<u8>, rasn::error::EncodeError> {
                let value = any.downcast_ref::<Actual>().ok_or_else(|| {
                    rasn::error::EncodeError::from_kind(
                        rasn::error::EncodeErrorKind::Custom {
                            msg: alloc::format!("Type mismatch: expected {}", stringify!(Actual)),
                        },
                        codec,
                    )
                })?;
                codec.encode_to_binary(value)
            }
    fn clone_Actual(any: &dyn core::any::Any) -> alloc::boxed::Box<dyn core::any::Any> {
        let value = any.downcast_ref::<Actual>().expect("Type mismatch in clone_fn");
        alloc::boxed::Box::new(value.clone())
    }
    fn get_field_Actual(
        any: &dyn core::any::Any,
        index: usize,
    ) -> Option<alloc::boxed::Box<dyn core::any::Any>> {
        let value = any.downcast_ref::<Actual>()?;
        match index {
            0usize => Some(alloc::boxed::Box::new(value.error_code.clone()) as alloc::boxed::Box<dyn core::any::Any>),
            1usize => Some(alloc::boxed::Box::new(value.parameter.clone()) as alloc::boxed::Box<dyn core::any::Any>),
            _ => None,
        }
    }
    fn set_field_Actual(
        any: &mut dyn core::any::Any,
        index: usize,
        field_value: alloc::boxed::Box<dyn core::any::Any>,
    ) -> bool {
        let Some(value) = any.downcast_mut::<Actual>() else {
            return false;
        };
        match index {
            0usize => {
                if let Ok(field_val) = field_value.downcast::<ErrorCode>() {
                    value.error_code = *field_val;
                    true
                } else {
                    false
                }
            }
            1usize => {
                if let Ok(field_val) = field_value.downcast::<Option<Any>>() {
                    value.parameter = *field_val;
                    true
                } else {
                    false
                }
            }
            _ => false,
        }
    }
        inventory::submit!{rasn::types::TypeMetadata{name:stringify!(Actual),identifier:Some("Actual"),asn_type_name:"SEQUENCE",optionality:rasn::types::FieldOptionality::Required,is_extensible:false,constraints:&[],fields:Some(ACTUAL_FIELDS),is_recursive:false,is_extension:false,tag:None,enumerated_identifiers:None,enumerated_discriminants:None,decode_fn:Some(decode_Actual),encode_fn:Some(encode_Actual),clone_fn:Some(clone_Actual),get_field_fn:Some(get_field_Actual),set_field_fn:Some(set_field_Actual),choice_variant_index_fn:None,}}
    #[derive(AsnType, Metadata, Debug, Clone, Decode, Encode, PartialEq, Eq, Hash)]
    #[rasn(choice, automatic_tags)]
    pub enum ErrorCode {
        local(Integer),
        global(ObjectIdentifier),
    }
    fn decode_field_errorcode_errorcodelocal(
        bytes: &[u8],
        codec: rasn::Codec,
    ) -> Result<alloc::boxed::Box<dyn core::any::Any>, rasn::error::DecodeError> {
        let value: rasn::types::Integer = codec.decode_from_binary(bytes)?;
        Ok(alloc::boxed::Box::new(value))
    }
    fn encode_field_errorcode_errorcodelocal(
        any: &dyn core::any::Any,
        codec: rasn::Codec,
    ) -> Result<alloc::vec::Vec<u8>, rasn::error::EncodeError> {
        let value = any.downcast_ref::<rasn::types::Integer>().ok_or_else(|| {
            rasn::error::EncodeError::from_kind(
                rasn::error::EncodeErrorKind::Custom {
                    msg: alloc::format!("Type mismatch: expected {}", stringify!(rasn::types::Integer)),
                },
                codec,
            )
        })?;
        codec.encode_to_binary(value)
    }
    fn decode_field_errorcode_errorcodeglobal(
        bytes: &[u8],
        codec: rasn::Codec,
    ) -> Result<alloc::boxed::Box<dyn core::any::Any>, rasn::error::DecodeError> {
        let value: rasn::types::ObjectIdentifier = codec.decode_from_binary(bytes)?;
        Ok(alloc::boxed::Box::new(value))
    }
    fn encode_field_errorcode_errorcodeglobal(
        any: &dyn core::any::Any,
        codec: rasn::Codec,
    ) -> Result<alloc::vec::Vec<u8>, rasn::error::EncodeError> {
        let value = any.downcast_ref::<rasn::types::ObjectIdentifier>().ok_or_else(|| {
            rasn::error::EncodeError::from_kind(
                rasn::error::EncodeErrorKind::Custom {
                    msg: alloc::format!("Type mismatch: expected {}", stringify!(rasn::types::ObjectIdentifier)),
                },
                codec,
            )
        })?;
        codec.encode_to_binary(value)
    }
    const ERRORCODE_FIELDS: &[rasn::types::TypeMetadata] = &[rasn::types::TypeMetadata{name:"local",identifier:Some("local"),asn_type_name:"INTEGER",optionality:rasn::types::FieldOptionality::Required,is_extensible:false,constraints:&[],fields:None,is_recursive:false,is_extension:false,tag:None,enumerated_identifiers:None,enumerated_discriminants:None,decode_fn:Some(decode_field_errorcode_errorcodelocal),encode_fn:Some(encode_field_errorcode_errorcodelocal),clone_fn:None,get_field_fn:None,set_field_fn:None,choice_variant_index_fn:None,},rasn::types::TypeMetadata{name:"global",identifier:Some("global"),asn_type_name:"OBJECTIDENTIFIER",optionality:rasn::types::FieldOptionality::Required,is_extensible:false,constraints:&[],fields:None,is_recursive:false,is_extension:false,tag:None,enumerated_identifiers:None,enumerated_discriminants:None,decode_fn:Some(decode_field_errorcode_errorcodeglobal),encode_fn:Some(encode_field_errorcode_errorcodeglobal),clone_fn:None,get_field_fn:None,set_field_fn:None,choice_variant_index_fn:None,},];
        fn decode_ErrorCode(
                bytes: &[u8],
                codec: rasn::Codec,
            ) -> Result<alloc::boxed::Box<dyn core::any::Any>, rasn::error::DecodeError> {
                let value: ErrorCode = codec.decode_from_binary(bytes)?;
                Ok(alloc::boxed::Box::new(value))
            }
            fn encode_ErrorCode(
                any: &dyn core::any::Any,
                codec: rasn::Codec,
            ) -> Result<alloc::vec::Vec<u8>, rasn::error::EncodeError> {
                let value = any.downcast_ref::<ErrorCode>().ok_or_else(|| {
                    rasn::error::EncodeError::from_kind(
                        rasn::error::EncodeErrorKind::Custom {
                            msg: alloc::format!("Type mismatch: expected {}", stringify!(ErrorCode)),
                        },
                        codec,
                    )
                })?;
                codec.encode_to_binary(value)
            }
    fn clone_ErrorCode(any: &dyn core::any::Any) -> alloc::boxed::Box<dyn core::any::Any> {
        let value = any.downcast_ref::<ErrorCode>().expect("Type mismatch in clone_fn");
        alloc::boxed::Box::new(value.clone())
    }
    fn get_field_ErrorCode(
        any: &dyn core::any::Any,
        _index: usize,
    ) -> Option<alloc::boxed::Box<dyn core::any::Any>> {
        let value = any.downcast_ref::<ErrorCode>()?;
        match value {
            ErrorCode::local(inner) => {
                Some(alloc::boxed::Box::new(inner.clone()) as alloc::boxed::Box<dyn core::any::Any>)
            }
            ErrorCode::global(inner) => {
                Some(alloc::boxed::Box::new(inner.clone()) as alloc::boxed::Box<dyn core::any::Any>)
            }
        }
    }
    fn choice_variant_ErrorCode(any: &dyn core::any::Any) -> Option<usize> {
        let value = any.downcast_ref::<ErrorCode>()?;
        Some(match value {
            ErrorCode::local(_) => 0usize,
            ErrorCode::global(_) => 1usize,
        })
    }
        inventory::submit!{rasn::types::TypeMetadata{name:stringify!(ErrorCode),identifier:Some("ErrorCode"),asn_type_name:"CHOICE",optionality:rasn::types::FieldOptionality::Required,is_extensible:false,constraints:&[],fields:Some(ERRORCODE_FIELDS),is_recursive:false,is_extension:false,tag:None,enumerated_identifiers:None,enumerated_discriminants:None,decode_fn:Some(decode_ErrorCode),encode_fn:Some(encode_ErrorCode),clone_fn:Some(clone_ErrorCode),get_field_fn:Some(get_field_ErrorCode),set_field_fn:None,choice_variant_index_fn:Some(choice_variant_ErrorCode),}}
    #[derive(AsnType, Metadata, Debug, Clone, Decode, Encode, PartialEq, Eq, Hash)]
    #[rasn(size("4"), delegate)]
    pub struct Inner_Errors_ParameterType_2(pub BitString);
    #[derive(Debug, Clone, PartialEq)]
    pub enum Errors_ParameterType {
        AsnValSecurityFailure(bool),
        AsnValUnknownBranch(Integer),
        Errors_ParameterType_2(Inner_Errors_ParameterType_2),
    }
    impl Errors_ParameterType {
        pub fn decode<D: Decoder>(
            decoder: &mut D,
            open_type_payload: Option<&Any>,
            identifier: &ErrorCode,
        ) -> Result<Self, D::Error> {
            match identifier {
                i if i == &*ASN_VAL_SECURITY_FAILURE => Ok(decoder
                    .codec()
                    .decode_from_binary(
                        open_type_payload
                            .ok_or_else(|| {
                                rasn::error::DecodeError::from_kind(
                                    rasn::error::DecodeErrorKind::Custom {
                                        msg: "Failed to decode open type! No input data given."
                                            .into(),
                                    },
                                    decoder.codec(),
                                )
                                .into()
                            })?
                            .as_bytes(),
                    )
                    .map(Self::AsnValSecurityFailure)?),
                i if i == &*ASN_VAL_UNKNOWN_BRANCH => Ok(decoder
                    .codec()
                    .decode_from_binary(
                        open_type_payload
                            .ok_or_else(|| {
                                rasn::error::DecodeError::from_kind(
                                    rasn::error::DecodeErrorKind::Custom {
                                        msg: "Failed to decode open type! No input data given."
                                            .into(),
                                    },
                                    decoder.codec(),
                                )
                                .into()
                            })?
                            .as_bytes(),
                    )
                    .map(Self::AsnValUnknownBranch)?),
                i if i == &ErrorCode::local(Integer::from(4i128)) => Ok(decoder
                    .codec()
                    .decode_from_binary(
                        open_type_payload
                            .ok_or_else(|| {
                                rasn::error::DecodeError::from_kind(
                                    rasn::error::DecodeErrorKind::Custom {
                                        msg: "Failed to decode open type! No input data given."
                                            .into(),
                                    },
                                    decoder.codec(),
                                )
                                .into()
                            })?
                            .as_bytes(),
                    )
                    .map(Self::Errors_ParameterType_2)?),
                _ => Err(rasn::error::DecodeError::from_kind(
                    rasn::error::DecodeErrorKind::Custom {
                        msg: alloc::format!(
                            "Unknown unique identifier for information object class instance."
                        ),
                    },
                    decoder.codec(),
                )
                .into()),
            }
        }
        pub fn encode<E: Encoder>(
            &self,
            encoder: &mut E,
            identifier: &ErrorCode,
        ) -> Result<(), E::Error> {
            match (self, identifier) {
                (Self::AsnValSecurityFailure(inner), i) if i == &*ASN_VAL_SECURITY_FAILURE => {
                    inner.encode(encoder)
                }
                (Self::AsnValUnknownBranch(inner), i) if i == &*ASN_VAL_UNKNOWN_BRANCH => {
                    inner.encode(encoder)
                }
                (Self::Errors_ParameterType_2(inner), i)
                    if i == &ErrorCode::local(Integer::from(4i128)) =>
                {
                    inner.encode(encoder)
                }
                _ => Err(rasn::error::EncodeError::from_kind(
                    rasn::error::EncodeErrorKind::Custom {
                        msg: alloc::format!(
                            "Unknown unique identifier for information object class instance."
                        ),
                    },
                    encoder.codec(),
                )
                .into()),
            }
        }
    }
    pub static ASN_VAL_SECURITY_FAILURE: LazyLock<ErrorCode> = LazyLock::new(||
        ErrorCode::local(Integer::from(1i128))
    );
    pub static ASN_VAL_UNKNOWN_BRANCH: LazyLock<ErrorCode> = LazyLock::new(||
        ErrorCode::local(Integer::from(2i128))
    );
    pub static ASN_VAL_UNKNOWN_ORDER: LazyLock<ErrorCode> = LazyLock::new(||
        ErrorCode::local(Integer::from(3i128))
    );}
          "#
);
