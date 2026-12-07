#![allow(non_camel_case_types)]
use rasn_compiler_tests::e2e_pdu;

e2e_pdu!(
    distinguished_value_range,
    r#" Restricted ::= Distinguished (second|fourth..sixth|eighth)
        Distinguished ::= INTEGER {
            first(1),
            second(2),
            third(3),
            fourth(4),
            fifth(5),
            sixth(6),
            seventh(7),
            eighth(8),
            ninth(9),
            tenth(10),
        } (1..10)"#,
    r#"#[derive(AsnType,Metadata,Debug,Clone,Decode,Encode,PartialEq,Eq,Hash)]#[rasn(delegate,value("1..=10"))]pubstructDistinguished(pubu8);constDISTINGUISHED_CONSTRAINTS:&[rasn::types::Constraint]=&[rasn::types::Constraint::Value(rasn::types::constraints::Extensible::new(rasn::types::constraints::Value::new(rasn::types::constraints::Bounded::Range{start:Some(1i128),end:Some(10i128),},)).set_extensible(false),)];fndecode_Distinguished(bytes:&[u8],codec:rasn::Codec,)->Result<alloc::boxed::Box<dyncore::any::Any>,rasn::error::DecodeError>{letvalue:Distinguished=codec.decode_from_binary(bytes)?;Ok(alloc::boxed::Box::new(value))}fnencode_Distinguished(any:&dyncore::any::Any,codec:rasn::Codec,)->Result<alloc::vec::Vec<u8>,rasn::error::EncodeError>{letvalue=any.downcast_ref::<Distinguished>().ok_or_else(||{rasn::error::EncodeError::from_kind(rasn::error::EncodeErrorKind::Custom{msg:alloc::format!("Typemismatch:expected{}",stringify!(Distinguished)),},codec,)})?;codec.encode_to_binary(value)}fnclone_Distinguished(any:&dyncore::any::Any)->alloc::boxed::Box<dyncore::any::Any>{letvalue=any.downcast_ref::<Distinguished>().expect("Typemismatchinclone_fn");alloc::boxed::Box::new(value.clone())}inventory::submit!{rasn::types::TypeMetadata{name:stringify!(Distinguished),identifier:Some("Distinguished"),asn_type_name:"INTEGER",optionality:rasn::types::FieldOptionality::Required,is_extensible:false,constraints:DISTINGUISHED_CONSTRAINTS,fields:None,is_recursive:false,is_extension:false,tag:None,enumerated_identifiers:None,enumerated_discriminants:None,decode_fn:Some(decode_Distinguished),encode_fn:Some(encode_Distinguished),clone_fn:Some(clone_Distinguished),get_field_fn:None,set_field_fn:None,choice_variant_index_fn:None,}}#[derive(AsnType,Metadata,Debug,Clone,Decode,Encode,PartialEq,Eq,Hash)]#[rasn(delegate,value("2..=8"))]pubstructRestricted(pubDistinguished);constRESTRICTED_CONSTRAINTS:&[rasn::types::Constraint]=&[rasn::types::Constraint::Value(rasn::types::constraints::Extensible::new(rasn::types::constraints::Value::new(rasn::types::constraints::Bounded::Single(2i128),)).set_extensible(false),)];fndecode_Restricted(bytes:&[u8],codec:rasn::Codec,)->Result<alloc::boxed::Box<dyncore::any::Any>,rasn::error::DecodeError>{letvalue:Restricted=codec.decode_from_binary(bytes)?;Ok(alloc::boxed::Box::new(value))}fnencode_Restricted(any:&dyncore::any::Any,codec:rasn::Codec,)->Result<alloc::vec::Vec<u8>,rasn::error::EncodeError>{letvalue=any.downcast_ref::<Restricted>().ok_or_else(||{rasn::error::EncodeError::from_kind(rasn::error::EncodeErrorKind::Custom{msg:alloc::format!("Typemismatch:expected{}",stringify!(Restricted)),},codec,)})?;codec.encode_to_binary(value)}fnclone_Restricted(any:&dyncore::any::Any)->alloc::boxed::Box<dyncore::any::Any>{letvalue=any.downcast_ref::<Restricted>().expect("Typemismatchinclone_fn");alloc::boxed::Box::new(value.clone())}inventory::submit!{rasn::types::TypeMetadata{name:stringify!(Restricted),identifier:Some("Restricted"),asn_type_name:"Distinguished",optionality:rasn::types::FieldOptionality::Required,is_extensible:false,constraints:RESTRICTED_CONSTRAINTS,fields:None,is_recursive:false,is_extension:false,tag:None,enumerated_identifiers:None,enumerated_discriminants:None,decode_fn:Some(decode_Restricted),encode_fn:Some(encode_Restricted),clone_fn:Some(clone_Restricted),get_field_fn:None,set_field_fn:None,choice_variant_index_fn:None,}}}         "#
);

e2e_pdu!(
    distinguished_value_range_in_choice,
    r#"
        TestChoice ::= CHOICE {
            restricted Distinguished (second|fourth..sixth|eighth),
            ...
        }
        Distinguished ::= INTEGER {
            first(1),
            second(2),
            third(3),
            fourth(4),
            fifth(5),
            sixth(6),
            seventh(7),
            eighth(8),
            ninth(9),
            tenth(10),
        } (1..10)"#,
    r#"#[derive(AsnType,Metadata,Debug,Clone,Decode,Encode,PartialEq,Eq,Hash)]#[rasn(delegate,value("1..=10"))]pubstructDistinguished(pubu8);constDISTINGUISHED_CONSTRAINTS:&[rasn::types::Constraint]=&[rasn::types::Constraint::Value(rasn::types::constraints::Extensible::new(rasn::types::constraints::Value::new(rasn::types::constraints::Bounded::Range{start:Some(1i128),end:Some(10i128),},)).set_extensible(false),)];fndecode_Distinguished(bytes:&[u8],codec:rasn::Codec,)->Result<alloc::boxed::Box<dyncore::any::Any>,rasn::error::DecodeError>{letvalue:Distinguished=codec.decode_from_binary(bytes)?;Ok(alloc::boxed::Box::new(value))}fnencode_Distinguished(any:&dyncore::any::Any,codec:rasn::Codec,)->Result<alloc::vec::Vec<u8>,rasn::error::EncodeError>{letvalue=any.downcast_ref::<Distinguished>().ok_or_else(||{rasn::error::EncodeError::from_kind(rasn::error::EncodeErrorKind::Custom{msg:alloc::format!("Typemismatch:expected{}",stringify!(Distinguished)),},codec,)})?;codec.encode_to_binary(value)}fnclone_Distinguished(any:&dyncore::any::Any)->alloc::boxed::Box<dyncore::any::Any>{letvalue=any.downcast_ref::<Distinguished>().expect("Typemismatchinclone_fn");alloc::boxed::Box::new(value.clone())}inventory::submit!{rasn::types::TypeMetadata{name:stringify!(Distinguished),identifier:Some("Distinguished"),asn_type_name:"INTEGER",optionality:rasn::types::FieldOptionality::Required,is_extensible:false,constraints:DISTINGUISHED_CONSTRAINTS,fields:None,is_recursive:false,is_extension:false,tag:None,enumerated_identifiers:None,enumerated_discriminants:None,decode_fn:Some(decode_Distinguished),encode_fn:Some(encode_Distinguished),clone_fn:Some(clone_Distinguished),get_field_fn:None,set_field_fn:None,choice_variant_index_fn:None,}}#[derive(AsnType,Metadata,Debug,Clone,Decode,Encode,PartialEq,Eq,Hash)]#[rasn(choice,automatic_tags)]#[non_exhaustive]pubenumTestChoice{#[rasn(value("2..=8"))]restricted(Distinguished),}constTESTCHOICERESTRICTED_CONSTRAINTS:&[rasn::types::Constraint]=&[rasn::types::Constraint::Value(rasn::types::constraints::Extensible::new(rasn::types::constraints::Value::new(rasn::types::constraints::Bounded::Single(2i128),)).set_extensible(false),)];fndecode_field_testchoice_testchoicerestricted(bytes:&[u8],codec:rasn::Codec,)->Result<alloc::boxed::Box<dyncore::any::Any>,rasn::error::DecodeError>{letvalue:Distinguished=codec.decode_from_binary(bytes)?;Ok(alloc::boxed::Box::new(value))}fnencode_field_testchoice_testchoicerestricted(any:&dyncore::any::Any,codec:rasn::Codec,)->Result<alloc::vec::Vec<u8>,rasn::error::EncodeError>{letvalue=any.downcast_ref::<Distinguished>().ok_or_else(||{rasn::error::EncodeError::from_kind(rasn::error::EncodeErrorKind::Custom{msg:alloc::format!("Typemismatch:expected{}",stringify!(Distinguished)),},codec,)})?;codec.encode_to_binary(value)}constTESTCHOICE_FIELDS:&[rasn::types::TypeMetadata]=&[rasn::types::TypeMetadata{name:"restricted",identifier:Some("restricted"),asn_type_name:"Distinguished",optionality:rasn::types::FieldOptionality::Required,is_extensible:false,constraints:TESTCHOICERESTRICTED_CONSTRAINTS,fields:None,is_recursive:false,is_extension:false,tag:None,enumerated_identifiers:None,enumerated_discriminants:None,decode_fn:Some(decode_field_testchoice_testchoicerestricted),encode_fn:Some(encode_field_testchoice_testchoicerestricted),clone_fn:None,get_field_fn:None,set_field_fn:None,choice_variant_index_fn:None,}];fndecode_TestChoice(bytes:&[u8],codec:rasn::Codec,)->Result<alloc::boxed::Box<dyncore::any::Any>,rasn::error::DecodeError>{letvalue:TestChoice=codec.decode_from_binary(bytes)?;Ok(alloc::boxed::Box::new(value))}fnencode_TestChoice(any:&dyncore::any::Any,codec:rasn::Codec,)->Result<alloc::vec::Vec<u8>,rasn::error::EncodeError>{letvalue=any.downcast_ref::<TestChoice>().ok_or_else(||{rasn::error::EncodeError::from_kind(rasn::error::EncodeErrorKind::Custom{msg:alloc::format!("Typemismatch:expected{}",stringify!(TestChoice)),},codec,)})?;codec.encode_to_binary(value)}fnclone_TestChoice(any:&dyncore::any::Any)->alloc::boxed::Box<dyncore::any::Any>{letvalue=any.downcast_ref::<TestChoice>().expect("Typemismatchinclone_fn");alloc::boxed::Box::new(value.clone())}fnget_field_TestChoice(any:&dyncore::any::Any,_index:usize,)->Option<alloc::boxed::Box<dyncore::any::Any>>{letvalue=any.downcast_ref::<TestChoice>()?;matchvalue{TestChoice::restricted(inner)=>{Some(alloc::boxed::Box::new(inner.clone())asalloc::boxed::Box<dyncore::any::Any>)}}}fnchoice_variant_TestChoice(any:&dyncore::any::Any)->Option<usize>{letvalue=any.downcast_ref::<TestChoice>()?;Some(matchvalue{TestChoice::restricted(_)=>0usize,})}inventory::submit!{rasn::types::TypeMetadata{name:stringify!(TestChoice),identifier:Some("TestChoice"),asn_type_name:"CHOICE",optionality:rasn::types::FieldOptionality::Required,is_extensible:true,constraints:&[],fields:Some(TESTCHOICE_FIELDS),is_recursive:false,is_extension:false,tag:None,enumerated_identifiers:None,enumerated_discriminants:None,decode_fn:Some(decode_TestChoice),encode_fn:Some(encode_TestChoice),clone_fn:Some(clone_TestChoice),get_field_fn:Some(get_field_TestChoice),set_field_fn:None,choice_variant_index_fn:Some(choice_variant_TestChoice),}}}                                           "#
);

e2e_pdu!(
    distinguished_value_range_in_choice_from_impl,
    rasn_compiler::prelude::RasnConfig {
        generate_from_impls: true,
        ..Default::default()
    },
    r#"
        TestChoice ::= CHOICE {
            restricted Distinguished (second|fourth..sixth|eighth),
            ...
        }
        Distinguished ::= INTEGER {
            first(1),
            second(2),
            third(3),
            fourth(4),
            fifth(5),
            sixth(6),
            seventh(7),
            eighth(8),
            ninth(9),
            tenth(10),
        } (1..10)"#,
    r#"#[derive(AsnType,Metadata,Debug,Clone,Decode,Encode,PartialEq,Eq,Hash)]#[rasn(delegate,value("1..=10"))]pubstructDistinguished(pubu8);constDISTINGUISHED_CONSTRAINTS:&[rasn::types::Constraint]=&[rasn::types::Constraint::Value(rasn::types::constraints::Extensible::new(rasn::types::constraints::Value::new(rasn::types::constraints::Bounded::Range{start:Some(1i128),end:Some(10i128),},)).set_extensible(false),)];fndecode_Distinguished(bytes:&[u8],codec:rasn::Codec,)->Result<alloc::boxed::Box<dyncore::any::Any>,rasn::error::DecodeError>{letvalue:Distinguished=codec.decode_from_binary(bytes)?;Ok(alloc::boxed::Box::new(value))}fnencode_Distinguished(any:&dyncore::any::Any,codec:rasn::Codec,)->Result<alloc::vec::Vec<u8>,rasn::error::EncodeError>{letvalue=any.downcast_ref::<Distinguished>().ok_or_else(||{rasn::error::EncodeError::from_kind(rasn::error::EncodeErrorKind::Custom{msg:alloc::format!("Typemismatch:expected{}",stringify!(Distinguished)),},codec,)})?;codec.encode_to_binary(value)}fnclone_Distinguished(any:&dyncore::any::Any)->alloc::boxed::Box<dyncore::any::Any>{letvalue=any.downcast_ref::<Distinguished>().expect("Typemismatchinclone_fn");alloc::boxed::Box::new(value.clone())}inventory::submit!{rasn::types::TypeMetadata{name:stringify!(Distinguished),identifier:Some("Distinguished"),asn_type_name:"INTEGER",optionality:rasn::types::FieldOptionality::Required,is_extensible:false,constraints:DISTINGUISHED_CONSTRAINTS,fields:None,is_recursive:false,is_extension:false,tag:None,enumerated_identifiers:None,enumerated_discriminants:None,decode_fn:Some(decode_Distinguished),encode_fn:Some(encode_Distinguished),clone_fn:Some(clone_Distinguished),get_field_fn:None,set_field_fn:None,choice_variant_index_fn:None,}}#[derive(AsnType,Metadata,Debug,Clone,Decode,Encode,PartialEq,Eq,Hash)]#[rasn(choice,automatic_tags)]#[non_exhaustive]pubenumTestChoice{#[rasn(value("2..=8"))]restricted(Distinguished),}constTESTCHOICERESTRICTED_CONSTRAINTS:&[rasn::types::Constraint]=&[rasn::types::Constraint::Value(rasn::types::constraints::Extensible::new(rasn::types::constraints::Value::new(rasn::types::constraints::Bounded::Single(2i128),)).set_extensible(false),)];fndecode_field_testchoice_testchoicerestricted(bytes:&[u8],codec:rasn::Codec,)->Result<alloc::boxed::Box<dyncore::any::Any>,rasn::error::DecodeError>{letvalue:Distinguished=codec.decode_from_binary(bytes)?;Ok(alloc::boxed::Box::new(value))}fnencode_field_testchoice_testchoicerestricted(any:&dyncore::any::Any,codec:rasn::Codec,)->Result<alloc::vec::Vec<u8>,rasn::error::EncodeError>{letvalue=any.downcast_ref::<Distinguished>().ok_or_else(||{rasn::error::EncodeError::from_kind(rasn::error::EncodeErrorKind::Custom{msg:alloc::format!("Typemismatch:expected{}",stringify!(Distinguished)),},codec,)})?;codec.encode_to_binary(value)}constTESTCHOICE_FIELDS:&[rasn::types::TypeMetadata]=&[rasn::types::TypeMetadata{name:"restricted",identifier:Some("restricted"),asn_type_name:"Distinguished",optionality:rasn::types::FieldOptionality::Required,is_extensible:false,constraints:TESTCHOICERESTRICTED_CONSTRAINTS,fields:None,is_recursive:false,is_extension:false,tag:None,enumerated_identifiers:None,enumerated_discriminants:None,decode_fn:Some(decode_field_testchoice_testchoicerestricted),encode_fn:Some(encode_field_testchoice_testchoicerestricted),clone_fn:None,get_field_fn:None,set_field_fn:None,choice_variant_index_fn:None,}];fndecode_TestChoice(bytes:&[u8],codec:rasn::Codec,)->Result<alloc::boxed::Box<dyncore::any::Any>,rasn::error::DecodeError>{letvalue:TestChoice=codec.decode_from_binary(bytes)?;Ok(alloc::boxed::Box::new(value))}fnencode_TestChoice(any:&dyncore::any::Any,codec:rasn::Codec,)->Result<alloc::vec::Vec<u8>,rasn::error::EncodeError>{letvalue=any.downcast_ref::<TestChoice>().ok_or_else(||{rasn::error::EncodeError::from_kind(rasn::error::EncodeErrorKind::Custom{msg:alloc::format!("Typemismatch:expected{}",stringify!(TestChoice)),},codec,)})?;codec.encode_to_binary(value)}fnclone_TestChoice(any:&dyncore::any::Any)->alloc::boxed::Box<dyncore::any::Any>{letvalue=any.downcast_ref::<TestChoice>().expect("Typemismatchinclone_fn");alloc::boxed::Box::new(value.clone())}fnget_field_TestChoice(any:&dyncore::any::Any,_index:usize,)->Option<alloc::boxed::Box<dyncore::any::Any>>{letvalue=any.downcast_ref::<TestChoice>()?;matchvalue{TestChoice::restricted(inner)=>{Some(alloc::boxed::Box::new(inner.clone())asalloc::boxed::Box<dyncore::any::Any>)}}}fnchoice_variant_TestChoice(any:&dyncore::any::Any)->Option<usize>{letvalue=any.downcast_ref::<TestChoice>()?;Some(matchvalue{TestChoice::restricted(_)=>0usize,})}inventory::submit!{rasn::types::TypeMetadata{name:stringify!(TestChoice),identifier:Some("TestChoice"),asn_type_name:"CHOICE",optionality:rasn::types::FieldOptionality::Required,is_extensible:true,constraints:&[],fields:Some(TESTCHOICE_FIELDS),is_recursive:false,is_extension:false,tag:None,enumerated_identifiers:None,enumerated_discriminants:None,decode_fn:Some(decode_TestChoice),encode_fn:Some(encode_TestChoice),clone_fn:Some(clone_TestChoice),get_field_fn:Some(get_field_TestChoice),set_field_fn:None,choice_variant_index_fn:Some(choice_variant_TestChoice),}}implFrom<Distinguished>forTestChoice{fnfrom(value:Distinguished)->Self{Self::restricted(value)}}}                                           "#
);

e2e_pdu!(
    enum_and_distinguished_defaults,
    r#"
        Test ::= SEQUENCE {
            int IntWithDefault DEFAULT first,
            enum EnumWithDefault DEFAULT first,
        }

        IntWithDefault ::= INTEGER {
            first(1),
            second(2)
        } (1..10)

        EnumWithDefault ::= ENUMERATED {
            first(1),
            second(2)
        }
    "#,
    r#"#[derive(AsnType,Metadata,Debug,Clone,Decode,Encode,PartialEq,Eq,Hash,Copy)]#[rasn(enumerated)]pubenumEnumWithDefault{first=1,second=2,}constENUMWITHDEFAULT_ENUM_DISCRIMINANTS:&[isize]=&[1isize,2isize];fndecode_EnumWithDefault(bytes:&[u8],codec:rasn::Codec,)->Result<alloc::boxed::Box<dyncore::any::Any>,rasn::error::DecodeError>{letvalue:EnumWithDefault=codec.decode_from_binary(bytes)?;Ok(alloc::boxed::Box::new(value))}fnencode_EnumWithDefault(any:&dyncore::any::Any,codec:rasn::Codec,)->Result<alloc::vec::Vec<u8>,rasn::error::EncodeError>{letvalue=any.downcast_ref::<EnumWithDefault>().ok_or_else(||{rasn::error::EncodeError::from_kind(rasn::error::EncodeErrorKind::Custom{msg:alloc::format!("Typemismatch:expected{}",stringify!(EnumWithDefault)),},codec,)})?;codec.encode_to_binary(value)}fnclone_EnumWithDefault(any:&dyncore::any::Any)->alloc::boxed::Box<dyncore::any::Any>{letvalue=any.downcast_ref::<EnumWithDefault>().expect("Typemismatchinclone_fn");alloc::boxed::Box::new(value.clone())}inventory::submit!{rasn::types::TypeMetadata{name:stringify!(EnumWithDefault),identifier:Some("EnumWithDefault"),asn_type_name:"ENUMERATED",optionality:rasn::types::FieldOptionality::Required,is_extensible:false,constraints:&[],fields:None,is_recursive:false,is_extension:false,tag:None,enumerated_identifiers:Some(<EnumWithDefaultasrasn::types::Enumerated>::IDENTIFIERS),enumerated_discriminants:Some(ENUMWITHDEFAULT_ENUM_DISCRIMINANTS),decode_fn:Some(decode_EnumWithDefault),encode_fn:Some(encode_EnumWithDefault),clone_fn:Some(clone_EnumWithDefault),get_field_fn:None,set_field_fn:None,choice_variant_index_fn:None,}}#[derive(AsnType,Metadata,Debug,Clone,Decode,Encode,PartialEq,Eq,Hash)]#[rasn(delegate,value("1..=10"))]pubstructIntWithDefault(pubu8);constINTWITHDEFAULT_CONSTRAINTS:&[rasn::types::Constraint]=&[rasn::types::Constraint::Value(rasn::types::constraints::Extensible::new(rasn::types::constraints::Value::new(rasn::types::constraints::Bounded::Range{start:Some(1i128),end:Some(10i128),},)).set_extensible(false),)];fndecode_IntWithDefault(bytes:&[u8],codec:rasn::Codec,)->Result<alloc::boxed::Box<dyncore::any::Any>,rasn::error::DecodeError>{letvalue:IntWithDefault=codec.decode_from_binary(bytes)?;Ok(alloc::boxed::Box::new(value))}fnencode_IntWithDefault(any:&dyncore::any::Any,codec:rasn::Codec,)->Result<alloc::vec::Vec<u8>,rasn::error::EncodeError>{letvalue=any.downcast_ref::<IntWithDefault>().ok_or_else(||{rasn::error::EncodeError::from_kind(rasn::error::EncodeErrorKind::Custom{msg:alloc::format!("Typemismatch:expected{}",stringify!(IntWithDefault)),},codec,)})?;codec.encode_to_binary(value)}fnclone_IntWithDefault(any:&dyncore::any::Any)->alloc::boxed::Box<dyncore::any::Any>{letvalue=any.downcast_ref::<IntWithDefault>().expect("Typemismatchinclone_fn");alloc::boxed::Box::new(value.clone())}inventory::submit!{rasn::types::TypeMetadata{name:stringify!(IntWithDefault),identifier:Some("IntWithDefault"),asn_type_name:"INTEGER",optionality:rasn::types::FieldOptionality::Required,is_extensible:false,constraints:INTWITHDEFAULT_CONSTRAINTS,fields:None,is_recursive:false,is_extension:false,tag:None,enumerated_identifiers:None,enumerated_discriminants:None,decode_fn:Some(decode_IntWithDefault),encode_fn:Some(encode_IntWithDefault),clone_fn:Some(clone_IntWithDefault),get_field_fn:None,set_field_fn:None,choice_variant_index_fn:None,}}#[derive(AsnType,Metadata,Debug,Clone,Decode,Encode,PartialEq,Eq,Hash)]#[rasn(automatic_tags)]pubstructTest{#[rasn(default="test_int_default")]pubint:IntWithDefault,#[rasn(default="test_r_enum_default",identifier="enum")]pubr_enum:EnumWithDefault,}implTest{pubfnnew(int:IntWithDefault,r_enum:EnumWithDefault)->Self{Self{int,r_enum}}}implstd::default::DefaultforTest{fndefault()->Self{Self{int:test_int_default(),r_enum:test_r_enum_default(),}}}fntest_int_default()->IntWithDefault{IntWithDefault(1u8)}fntest_r_enum_default()->EnumWithDefault{EnumWithDefault::first}constTESTINT_DEFAULT:rasn::types::DefaultValue=rasn::types::DefaultValue::Integer(1i128);fndecode_field_test_testint(bytes:&[u8],codec:rasn::Codec,)->Result<alloc::boxed::Box<dyncore::any::Any>,rasn::error::DecodeError>{letvalue:IntWithDefault=codec.decode_from_binary(bytes)?;Ok(alloc::boxed::Box::new(value))}fnencode_field_test_testint(any:&dyncore::any::Any,codec:rasn::Codec,)->Result<alloc::vec::Vec<u8>,rasn::error::EncodeError>{letvalue=any.downcast_ref::<IntWithDefault>().ok_or_else(||{rasn::error::EncodeError::from_kind(rasn::error::EncodeErrorKind::Custom{msg:alloc::format!("Typemismatch:expected{}",stringify!(IntWithDefault)),},codec,)})?;codec.encode_to_binary(value)}constTESTENUM_DEFAULT:rasn::types::DefaultValue=rasn::types::DefaultValue::Enumerated("first");fndecode_field_test_testenum(bytes:&[u8],codec:rasn::Codec,)->Result<alloc::boxed::Box<dyncore::any::Any>,rasn::error::DecodeError>{letvalue:EnumWithDefault=codec.decode_from_binary(bytes)?;Ok(alloc::boxed::Box::new(value))}fnencode_field_test_testenum(any:&dyncore::any::Any,codec:rasn::Codec,)->Result<alloc::vec::Vec<u8>,rasn::error::EncodeError>{letvalue=any.downcast_ref::<EnumWithDefault>().ok_or_else(||{rasn::error::EncodeError::from_kind(rasn::error::EncodeErrorKind::Custom{msg:alloc::format!("Typemismatch:expected{}",stringify!(EnumWithDefault)),},codec,)})?;codec.encode_to_binary(value)}constTEST_FIELDS:&[rasn::types::TypeMetadata]=&[rasn::types::TypeMetadata{name:"int",identifier:Some("int"),asn_type_name:"IntWithDefault",optionality:rasn::types::FieldOptionality::Default(&TESTINT_DEFAULT),is_extensible:false,constraints:&[],fields:None,is_recursive:false,is_extension:false,tag:None,enumerated_identifiers:None,enumerated_discriminants:None,decode_fn:Some(decode_field_test_testint),encode_fn:Some(encode_field_test_testint),clone_fn:None,get_field_fn:None,set_field_fn:None,choice_variant_index_fn:None,},rasn::types::TypeMetadata{name:"enum",identifier:Some("enum"),asn_type_name:"EnumWithDefault",optionality:rasn::types::FieldOptionality::Default(&TESTENUM_DEFAULT),is_extensible:false,constraints:&[],fields:None,is_recursive:false,is_extension:false,tag:None,enumerated_identifiers:None,enumerated_discriminants:None,decode_fn:Some(decode_field_test_testenum),encode_fn:Some(encode_field_test_testenum),clone_fn:None,get_field_fn:None,set_field_fn:None,choice_variant_index_fn:None,},];fndecode_Test(bytes:&[u8],codec:rasn::Codec,)->Result<alloc::boxed::Box<dyncore::any::Any>,rasn::error::DecodeError>{letvalue:Test=codec.decode_from_binary(bytes)?;Ok(alloc::boxed::Box::new(value))}fnencode_Test(any:&dyncore::any::Any,codec:rasn::Codec,)->Result<alloc::vec::Vec<u8>,rasn::error::EncodeError>{letvalue=any.downcast_ref::<Test>().ok_or_else(||{rasn::error::EncodeError::from_kind(rasn::error::EncodeErrorKind::Custom{msg:alloc::format!("Typemismatch:expected{}",stringify!(Test)),},codec,)})?;codec.encode_to_binary(value)}fnclone_Test(any:&dyncore::any::Any)->alloc::boxed::Box<dyncore::any::Any>{letvalue=any.downcast_ref::<Test>().expect("Typemismatchinclone_fn");alloc::boxed::Box::new(value.clone())}fnget_field_Test(any:&dyncore::any::Any,index:usize,)->Option<alloc::boxed::Box<dyncore::any::Any>>{letvalue=any.downcast_ref::<Test>()?;matchindex{0usize=>{Some(alloc::boxed::Box::new(value.int.clone())asalloc::boxed::Box<dyncore::any::Any>)}1usize=>Some(alloc::boxed::Box::new(value.r_enum.clone())asalloc::boxed::Box<dyncore::any::Any>),_=>None,}}fnset_field_Test(any:&mutdyncore::any::Any,index:usize,field_value:alloc::boxed::Box<dyncore::any::Any>,)->bool{letSome(value)=any.downcast_mut::<Test>()else{returnfalse;};matchindex{0usize=>{ifletOk(field_val)=field_value.downcast::<IntWithDefault>(){value.int=*field_val;true}else{false}}1usize=>{ifletOk(field_val)=field_value.downcast::<EnumWithDefault>(){value.r_enum=*field_val;true}else{false}}_=>false,}}inventory::submit!{rasn::types::TypeMetadata{name:stringify!(Test),identifier:Some("Test"),asn_type_name:"SEQUENCE",optionality:rasn::types::FieldOptionality::Required,is_extensible:false,constraints:&[],fields:Some(TEST_FIELDS),is_recursive:false,is_extension:false,tag:None,enumerated_identifiers:None,enumerated_discriminants:None,decode_fn:Some(decode_Test),encode_fn:Some(encode_Test),clone_fn:Some(clone_Test),get_field_fn:Some(get_field_Test),set_field_fn:Some(set_field_Test),choice_variant_index_fn:None,}}}                                           "#
);

e2e_pdu!(
    same_variant_name,
    rasn_compiler::prelude::RasnConfig {
        generate_from_impls: true,
        ..Default::default()
    },
    r#"
        ChoiceType ::= CHOICE {
            number INTEGER,
            anotherNumber INTEGER,
            bool BOOLEAN,
            oneMoreNumber INTEGER,
            aString IA5String
        }
    "#,
    r#"#[derive(AsnType,Metadata,Debug,Clone,Decode,Encode,PartialEq,Eq,Hash)]#[rasn(choice,automatic_tags)]pubenumChoiceType{number(Integer),anotherNumber(Integer),bool(bool),oneMoreNumber(Integer),aString(Ia5String),}fndecode_field_choicetype_choicetypenumber(bytes:&[u8],codec:rasn::Codec,)->Result<alloc::boxed::Box<dyncore::any::Any>,rasn::error::DecodeError>{letvalue:rasn::types::Integer=codec.decode_from_binary(bytes)?;Ok(alloc::boxed::Box::new(value))}fnencode_field_choicetype_choicetypenumber(any:&dyncore::any::Any,codec:rasn::Codec,)->Result<alloc::vec::Vec<u8>,rasn::error::EncodeError>{letvalue=any.downcast_ref::<rasn::types::Integer>().ok_or_else(||{rasn::error::EncodeError::from_kind(rasn::error::EncodeErrorKind::Custom{msg:alloc::format!("Typemismatch:expected{}",stringify!(rasn::types::Integer)),},codec,)})?;codec.encode_to_binary(value)}fndecode_field_choicetype_choicetypeanothernumber(bytes:&[u8],codec:rasn::Codec,)->Result<alloc::boxed::Box<dyncore::any::Any>,rasn::error::DecodeError>{letvalue:rasn::types::Integer=codec.decode_from_binary(bytes)?;Ok(alloc::boxed::Box::new(value))}fnencode_field_choicetype_choicetypeanothernumber(any:&dyncore::any::Any,codec:rasn::Codec,)->Result<alloc::vec::Vec<u8>,rasn::error::EncodeError>{letvalue=any.downcast_ref::<rasn::types::Integer>().ok_or_else(||{rasn::error::EncodeError::from_kind(rasn::error::EncodeErrorKind::Custom{msg:alloc::format!("Typemismatch:expected{}",stringify!(rasn::types::Integer)),},codec,)})?;codec.encode_to_binary(value)}fndecode_field_choicetype_choicetypebool(bytes:&[u8],codec:rasn::Codec,)->Result<alloc::boxed::Box<dyncore::any::Any>,rasn::error::DecodeError>{letvalue:bool=codec.decode_from_binary(bytes)?;Ok(alloc::boxed::Box::new(value))}fnencode_field_choicetype_choicetypebool(any:&dyncore::any::Any,codec:rasn::Codec,)->Result<alloc::vec::Vec<u8>,rasn::error::EncodeError>{letvalue=any.downcast_ref::<bool>().ok_or_else(||{rasn::error::EncodeError::from_kind(rasn::error::EncodeErrorKind::Custom{msg:alloc::format!("Typemismatch:expected{}",stringify!(bool)),},codec,)})?;codec.encode_to_binary(value)}fndecode_field_choicetype_choicetypeonemorenumber(bytes:&[u8],codec:rasn::Codec,)->Result<alloc::boxed::Box<dyncore::any::Any>,rasn::error::DecodeError>{letvalue:rasn::types::Integer=codec.decode_from_binary(bytes)?;Ok(alloc::boxed::Box::new(value))}fnencode_field_choicetype_choicetypeonemorenumber(any:&dyncore::any::Any,codec:rasn::Codec,)->Result<alloc::vec::Vec<u8>,rasn::error::EncodeError>{letvalue=any.downcast_ref::<rasn::types::Integer>().ok_or_else(||{rasn::error::EncodeError::from_kind(rasn::error::EncodeErrorKind::Custom{msg:alloc::format!("Typemismatch:expected{}",stringify!(rasn::types::Integer)),},codec,)})?;codec.encode_to_binary(value)}fndecode_field_choicetype_choicetypeastring(bytes:&[u8],codec:rasn::Codec,)->Result<alloc::boxed::Box<dyncore::any::Any>,rasn::error::DecodeError>{letvalue:rasn::types::Ia5String=codec.decode_from_binary(bytes)?;Ok(alloc::boxed::Box::new(value))}fnencode_field_choicetype_choicetypeastring(any:&dyncore::any::Any,codec:rasn::Codec,)->Result<alloc::vec::Vec<u8>,rasn::error::EncodeError>{letvalue=any.downcast_ref::<rasn::types::Ia5String>().ok_or_else(||{rasn::error::EncodeError::from_kind(rasn::error::EncodeErrorKind::Custom{msg:alloc::format!("Typemismatch:expected{}",stringify!(rasn::types::Ia5String)),},codec,)})?;codec.encode_to_binary(value)}constCHOICETYPE_FIELDS:&[rasn::types::TypeMetadata]=&[rasn::types::TypeMetadata{name:"number",identifier:Some("number"),asn_type_name:"INTEGER",optionality:rasn::types::FieldOptionality::Required,is_extensible:false,constraints:&[],fields:None,is_recursive:false,is_extension:false,tag:None,enumerated_identifiers:None,enumerated_discriminants:None,decode_fn:Some(decode_field_choicetype_choicetypenumber),encode_fn:Some(encode_field_choicetype_choicetypenumber),clone_fn:None,get_field_fn:None,set_field_fn:None,choice_variant_index_fn:None,},rasn::types::TypeMetadata{name:"anotherNumber",identifier:Some("anotherNumber"),asn_type_name:"INTEGER",optionality:rasn::types::FieldOptionality::Required,is_extensible:false,constraints:&[],fields:None,is_recursive:false,is_extension:false,tag:None,enumerated_identifiers:None,enumerated_discriminants:None,decode_fn:Some(decode_field_choicetype_choicetypeanothernumber),encode_fn:Some(encode_field_choicetype_choicetypeanothernumber),clone_fn:None,get_field_fn:None,set_field_fn:None,choice_variant_index_fn:None,},rasn::types::TypeMetadata{name:"bool",identifier:Some("bool"),asn_type_name:"BOOLEAN",optionality:rasn::types::FieldOptionality::Required,is_extensible:false,constraints:&[],fields:None,is_recursive:false,is_extension:false,tag:None,enumerated_identifiers:None,enumerated_discriminants:None,decode_fn:Some(decode_field_choicetype_choicetypebool),encode_fn:Some(encode_field_choicetype_choicetypebool),clone_fn:None,get_field_fn:None,set_field_fn:None,choice_variant_index_fn:None,},rasn::types::TypeMetadata{name:"oneMoreNumber",identifier:Some("oneMoreNumber"),asn_type_name:"INTEGER",optionality:rasn::types::FieldOptionality::Required,is_extensible:false,constraints:&[],fields:None,is_recursive:false,is_extension:false,tag:None,enumerated_identifiers:None,enumerated_discriminants:None,decode_fn:Some(decode_field_choicetype_choicetypeonemorenumber),encode_fn:Some(encode_field_choicetype_choicetypeonemorenumber),clone_fn:None,get_field_fn:None,set_field_fn:None,choice_variant_index_fn:None,},rasn::types::TypeMetadata{name:"aString",identifier:Some("aString"),asn_type_name:"IA5String",optionality:rasn::types::FieldOptionality::Required,is_extensible:false,constraints:&[],fields:None,is_recursive:false,is_extension:false,tag:None,enumerated_identifiers:None,enumerated_discriminants:None,decode_fn:Some(decode_field_choicetype_choicetypeastring),encode_fn:Some(encode_field_choicetype_choicetypeastring),clone_fn:None,get_field_fn:None,set_field_fn:None,choice_variant_index_fn:None,},];fndecode_ChoiceType(bytes:&[u8],codec:rasn::Codec,)->Result<alloc::boxed::Box<dyncore::any::Any>,rasn::error::DecodeError>{letvalue:ChoiceType=codec.decode_from_binary(bytes)?;Ok(alloc::boxed::Box::new(value))}fnencode_ChoiceType(any:&dyncore::any::Any,codec:rasn::Codec,)->Result<alloc::vec::Vec<u8>,rasn::error::EncodeError>{letvalue=any.downcast_ref::<ChoiceType>().ok_or_else(||{rasn::error::EncodeError::from_kind(rasn::error::EncodeErrorKind::Custom{msg:alloc::format!("Typemismatch:expected{}",stringify!(ChoiceType)),},codec,)})?;codec.encode_to_binary(value)}fnclone_ChoiceType(any:&dyncore::any::Any)->alloc::boxed::Box<dyncore::any::Any>{letvalue=any.downcast_ref::<ChoiceType>().expect("Typemismatchinclone_fn");alloc::boxed::Box::new(value.clone())}fnget_field_ChoiceType(any:&dyncore::any::Any,_index:usize,)->Option<alloc::boxed::Box<dyncore::any::Any>>{letvalue=any.downcast_ref::<ChoiceType>()?;matchvalue{ChoiceType::number(inner)=>{Some(alloc::boxed::Box::new(inner.clone())asalloc::boxed::Box<dyncore::any::Any>)}ChoiceType::anotherNumber(inner)=>{Some(alloc::boxed::Box::new(inner.clone())asalloc::boxed::Box<dyncore::any::Any>)}ChoiceType::bool(inner)=>{Some(alloc::boxed::Box::new(inner.clone())asalloc::boxed::Box<dyncore::any::Any>)}ChoiceType::oneMoreNumber(inner)=>{Some(alloc::boxed::Box::new(inner.clone())asalloc::boxed::Box<dyncore::any::Any>)}ChoiceType::aString(inner)=>{Some(alloc::boxed::Box::new(inner.clone())asalloc::boxed::Box<dyncore::any::Any>)}}}fnchoice_variant_ChoiceType(any:&dyncore::any::Any)->Option<usize>{letvalue=any.downcast_ref::<ChoiceType>()?;Some(matchvalue{ChoiceType::number(_)=>0usize,ChoiceType::anotherNumber(_)=>1usize,ChoiceType::bool(_)=>2usize,ChoiceType::oneMoreNumber(_)=>3usize,ChoiceType::aString(_)=>4usize,})}inventory::submit!{rasn::types::TypeMetadata{name:stringify!(ChoiceType),identifier:Some("ChoiceType"),asn_type_name:"CHOICE",optionality:rasn::types::FieldOptionality::Required,is_extensible:false,constraints:&[],fields:Some(CHOICETYPE_FIELDS),is_recursive:false,is_extension:false,tag:None,enumerated_identifiers:None,enumerated_discriminants:None,decode_fn:Some(decode_ChoiceType),encode_fn:Some(encode_ChoiceType),clone_fn:Some(clone_ChoiceType),get_field_fn:Some(get_field_ChoiceType),set_field_fn:None,choice_variant_index_fn:Some(choice_variant_ChoiceType),}}implFrom<bool>forChoiceType{fnfrom(value:bool)->Self{Self::bool(value)}}implFrom<Ia5String>forChoiceType{fnfrom(value:Ia5String)->Self{Self::aString(value)}}}                                           "#
);

e2e_pdu!(
    recursive_type,
    rasn_compiler::prelude::RasnConfig {
        ..Default::default()
    },
    r#"
        Filter ::= CHOICE {
            and             [0] SET SIZE (1..MAX) OF filter Filter,
            or              [1] SET SIZE (1..MAX) OF filter Filter,
            not             [2] Filter,
            equalityMatch   [3] AttributeValueAssertion,
            ...
        }

        AttributeValueAssertion ::= SEQUENCE {
            attributeDesc   AttributeDescription,
            assertionValue  AssertionValue }

        AssertionValue ::= OCTET STRING

        AttributeDescription ::= LDAPString

        LDAPString ::= [UNIVERSAL 4] IMPLICIT UTF8String
    "#,
    r#"
        #[derive(AsnType, Metadata, Debug, Clone, Decode, Encode, PartialEq, Eq, Hash)]
        #[rasn(delegate)]
        pub struct AssertionValue(pub OctetString);
        fn decode_AssertionValue(
                bytes: &[u8],
                codec: rasn::Codec,
            ) -> Result<alloc::boxed::Box<dyncore::any::Any>, rasn::error::DecodeError> {
                let value: AssertionValue = codec.decode_from_binary(bytes)?;
                Ok(alloc::boxed::Box::new(value))
            }
            fn encode_AssertionValue(
                any: &dyncore::any::Any,
                codec: rasn::Codec,
            ) -> Result<alloc::vec::Vec<u8>, rasn::error::EncodeError> {
                let value = any.downcast_ref::<AssertionValue>().ok_or_else(|| {
                    rasn::error::EncodeError::from_kind(
                        rasn::error::EncodeErrorKind::Custom {
                            msg: alloc::format!("Type mismatch: expected {}", stringify!(AssertionValue)),
                        },
                        codec,
                    )
                })?;
                codec.encode_to_binary(value)
            }
            fn clone_AssertionValue(any: &dyncore::any::Any) -> alloc::boxed::Box<dyncore::any::Any> {
                let value = any.downcast_ref::<AssertionValue>().expect("Type mismatch in clone_fn");
                alloc::boxed::Box::new(value.clone())
            }
        inventory::submit!{rasn::types::TypeMetadata{name:stringify!(AssertionValue),identifier:Some("AssertionValue"),asn_type_name:"OCTETSTRING",optionality:rasn::types::FieldOptionality::Required,is_extensible:false,constraints:&[],fields:None,is_recursive:false,is_extension:false,tag:None,enumerated_identifiers:None,enumerated_discriminants:None,decode_fn:Some(decode_AssertionValue),encode_fn:Some(encode_AssertionValue),clone_fn:Some(clone_AssertionValue),get_field_fn:None,set_field_fn:None,choice_variant_index_fn:None,}}

        #[derive(AsnType, Metadata, Debug, Clone, Decode, Encode, PartialEq, Eq, Hash)]
        #[rasn(delegate)]
        pub struct AttributeDescription(pub LDAPString);
        fn decode_AttributeDescription(
                bytes: &[u8],
                codec: rasn::Codec,
            ) -> Result<alloc::boxed::Box<dyncore::any::Any>, rasn::error::DecodeError> {
                let value: AttributeDescription = codec.decode_from_binary(bytes)?;
                Ok(alloc::boxed::Box::new(value))
            }
            fn encode_AttributeDescription(
                any: &dyncore::any::Any,
                codec: rasn::Codec,
            ) -> Result<alloc::vec::Vec<u8>, rasn::error::EncodeError> {
                let value = any.downcast_ref::<AttributeDescription>().ok_or_else(|| {
                    rasn::error::EncodeError::from_kind(
                        rasn::error::EncodeErrorKind::Custom {
                            msg: alloc::format!("Type mismatch: expected {}", stringify!(AttributeDescription)),
                        },
                        codec,
                    )
                })?;
                codec.encode_to_binary(value)
            }
            fn clone_AttributeDescription(any: &dyncore::any::Any,) -> alloc::boxed::Box<dyncore::any::Any> {
                let value = any.downcast_ref::<AttributeDescription>().expect("Type mismatch in clone_fn");
                alloc::boxed::Box::new(value.clone())
            }
        inventory::submit!{rasn::types::TypeMetadata{name:stringify!(AttributeDescription),identifier:Some("AttributeDescription"),asn_type_name:"LDAPString",optionality:rasn::types::FieldOptionality::Required,is_extensible:false,constraints:&[],fields:None,is_recursive:false,is_extension:false,tag:None,enumerated_identifiers:None,enumerated_discriminants:None,decode_fn:Some(decode_AttributeDescription),encode_fn:Some(encode_AttributeDescription),clone_fn:Some(clone_AttributeDescription),get_field_fn:None,set_field_fn:None,choice_variant_index_fn:None,}}

        #[derive(AsnType, Metadata, Debug, Clone, Decode, Encode, PartialEq, Eq, Hash)]
        #[rasn(automatic_tags)]
        pub struct AttributeValueAssertion {
            #[rasn(identifier = "attributeDesc")]
            pub attribute_desc: AttributeDescription,
            #[rasn(identifier = "assertionValue")]
            pub assertion_value: AssertionValue,
        }

        impl AttributeValueAssertion {
            pub fn new(attribute_desc: AttributeDescription, assertion_value: AssertionValue) -> Self {
                Self {
                    attribute_desc,
                    assertion_value,
                }
            }
        }
        fn decode_field_attributevalueassertion_attributevalueassertionattributedesc(
                bytes: &[u8],
                codec: rasn::Codec,
            ) -> Result<alloc::boxed::Box<dyncore::any::Any>, rasn::error::DecodeError> {
                let value: AttributeDescription = codec.decode_from_binary(bytes)?;
                Ok(alloc::boxed::Box::new(value))
            }
            fn encode_field_attributevalueassertion_attributevalueassertionattributedesc(
                any: &dyncore::any::Any,
                codec: rasn::Codec,
            ) -> Result<alloc::vec::Vec<u8>, rasn::error::EncodeError> {
                let value = any.downcast_ref::<AttributeDescription>().ok_or_else(|| {
                    rasn::error::EncodeError::from_kind(
                        rasn::error::EncodeErrorKind::Custom {
                            msg: alloc::format!("Type mismatch: expected {}", stringify!(AttributeDescription)),
                        },
                        codec,
                    )
                })?;
                codec.encode_to_binary(value)
            }
        fn decode_field_attributevalueassertion_attributevalueassertionassertionvalue(
                bytes: &[u8],
                codec: rasn::Codec,
            ) -> Result<alloc::boxed::Box<dyncore::any::Any>, rasn::error::DecodeError> {
                let value: AssertionValue = codec.decode_from_binary(bytes)?;
                Ok(alloc::boxed::Box::new(value))
            }
            fn encode_field_attributevalueassertion_attributevalueassertionassertionvalue(
                any: &dyncore::any::Any,
                codec: rasn::Codec,
            ) -> Result<alloc::vec::Vec<u8>, rasn::error::EncodeError> {
                let value = any.downcast_ref::<AssertionValue>().ok_or_else(|| {
                    rasn::error::EncodeError::from_kind(
                        rasn::error::EncodeErrorKind::Custom {
                            msg: alloc::format!("Type mismatch: expected {}", stringify!(AssertionValue)),
                        },
                        codec,
                    )
                })?;
                codec.encode_to_binary(value)
            }
        const ATTRIBUTEVALUEASSERTION_FIELDS: &[rasn::types::TypeMetadata] = &[rasn::types::TypeMetadata{name:"attributeDesc",identifier:Some("attributeDesc"),asn_type_name:"AttributeDescription",optionality:rasn::types::FieldOptionality::Required,is_extensible:false,constraints:&[],fields:None,is_recursive:false,is_extension:false,tag:None,enumerated_identifiers:None,enumerated_discriminants:None,decode_fn:Some(decode_field_attributevalueassertion_attributevalueassertionattributedesc,),encode_fn:Some(encode_field_attributevalueassertion_attributevalueassertionattributedesc,),clone_fn:None,get_field_fn:None,set_field_fn:None,choice_variant_index_fn:None,},rasn::types::TypeMetadata{name:"assertionValue",identifier:Some("assertionValue"),asn_type_name:"AssertionValue",optionality:rasn::types::FieldOptionality::Required,is_extensible:false,constraints:&[],fields:None,is_recursive:false,is_extension:false,tag:None,enumerated_identifiers:None,enumerated_discriminants:None,decode_fn:Some(decode_field_attributevalueassertion_attributevalueassertionassertionvalue,),encode_fn:Some(encode_field_attributevalueassertion_attributevalueassertionassertionvalue,),clone_fn:None,get_field_fn:None,set_field_fn:None,choice_variant_index_fn:None,},];
        fn decode_AttributeValueAssertion(
                bytes: &[u8],
                codec: rasn::Codec,
            ) -> Result<alloc::boxed::Box<dyncore::any::Any>, rasn::error::DecodeError> {
                let value: AttributeValueAssertion = codec.decode_from_binary(bytes)?;
                Ok(alloc::boxed::Box::new(value))
            }
            fn encode_AttributeValueAssertion(
                any: &dyncore::any::Any,
                codec: rasn::Codec,
            ) -> Result<alloc::vec::Vec<u8>, rasn::error::EncodeError> {
                let value = any.downcast_ref::<AttributeValueAssertion>().ok_or_else(|| {
                    rasn::error::EncodeError::from_kind(
                        rasn::error::EncodeErrorKind::Custom {
                            msg: alloc::format!("Type mismatch: expected {}", stringify!(AttributeValueAssertion)),
                        },
                        codec,
                    )
                })?;
                codec.encode_to_binary(value)
            }
            fn clone_AttributeValueAssertion(any: &dyncore::any::Any,) -> alloc::boxed::Box<dyncore::any::Any> {
                let value = any.downcast_ref::<AttributeValueAssertion>().expect("Type mismatch in clone_fn");
                alloc::boxed::Box::new(value.clone())
            }
            fn get_field_AttributeValueAssertion(any: &dyncore::any::Any, index: usize,) -> Option<alloc::boxed::Box<dyncore::any::Any>> {
                let value = any.downcast_ref::<AttributeValueAssertion>()?;
                match index {
                    0usize => Some(alloc::boxed::Box::new(value.attribute_desc.clone()) as alloc::boxed::Box<dyncore::any::Any>),
                    1usize => Some(alloc::boxed::Box::new(value.assertion_value.clone()) as alloc::boxed::Box<dyncore::any::Any>),
                    _ => None,
                }
            }
            fn set_field_AttributeValueAssertion(any: &mut dyncore::any::Any, index: usize, field_value: alloc::boxed::Box<dyncore::any::Any>,) -> bool {
                let Some(value) = any.downcast_mut::<AttributeValueAssertion>() else { return false; };
                match index {
                    0usize => { if let Ok(field_val) = field_value.downcast::<AttributeDescription>() { value.attribute_desc = *field_val; true } else { false } }
                    1usize => { if let Ok(field_val) = field_value.downcast::<AssertionValue>() { value.assertion_value = *field_val; true } else { false } }
                    _ => false,
                }
            }
        inventory::submit!{rasn::types::TypeMetadata{name:stringify!(AttributeValueAssertion),identifier:Some("AttributeValueAssertion"),asn_type_name:"SEQUENCE",optionality:rasn::types::FieldOptionality::Required,is_extensible:false,constraints:&[],fields:Some(ATTRIBUTEVALUEASSERTION_FIELDS),is_recursive:false,is_extension:false,tag:None,enumerated_identifiers:None,enumerated_discriminants:None,decode_fn:Some(decode_AttributeValueAssertion),encode_fn:Some(encode_AttributeValueAssertion),clone_fn:Some(clone_AttributeValueAssertion),get_field_fn:Some(get_field_AttributeValueAssertion),set_field_fn:Some(set_field_AttributeValueAssertion),choice_variant_index_fn:None,}}

        #[derive(AsnType, Metadata, Debug, Clone, Decode, Encode, PartialEq, Eq, Hash)]
        #[rasn(choice)]
        #[non_exhaustive]
        pub enum Filter {
            #[rasn(size("1.."), tag(context, 0))]
            and(SetOf<Filter>),
            #[rasn(size("1.."), tag(context, 1))]
            or(SetOf<Filter>),
            #[rasn(tag(context, 2))]
            not(Box<Filter>),
            #[rasn(tag(context, 3))]
            equalityMatch(AttributeValueAssertion),
        }
        const FILTERAND_CONSTRAINTS: &[rasn::types::Constraint] = &[rasn::types::Constraint::Size(rasn::types::constraints::Extensible::new(rasn::types::constraints::Size::new(rasn::types::constraints::Bounded::start_from(1usize),)).set_extensible(false),)];
        fn decode_field_filterand_anonymousfilterand(
                bytes: &[u8],
                codec: rasn::Codec,
            ) -> Result<alloc::boxed::Box<dyncore::any::Any>, rasn::error::DecodeError> {
                let value: Filter = codec.decode_from_binary(bytes)?;
                Ok(alloc::boxed::Box::new(value))
            }
            fn encode_field_filterand_anonymousfilterand(
                any: &dyncore::any::Any,
                codec: rasn::Codec,
            ) -> Result<alloc::vec::Vec<u8>, rasn::error::EncodeError> {
                let value = any.downcast_ref::<Filter>().ok_or_else(|| {
                    rasn::error::EncodeError::from_kind(
                        rasn::error::EncodeErrorKind::Custom {
                            msg: alloc::format!("Type mismatch: expected {}", stringify!(Filter)),
                        },
                        codec,
                    )
                })?;
                codec.encode_to_binary(value)
            }
        const FILTERAND_FIELDS: &[rasn::types::TypeMetadata] = &[rasn::types::TypeMetadata{name:"element",identifier:Some("element"),asn_type_name:"Filter",optionality:rasn::types::FieldOptionality::Required,is_extensible:false,constraints:&[],fields:None,is_recursive:false,is_extension:false,tag:None,enumerated_identifiers:None,enumerated_discriminants:None,decode_fn:Some(decode_field_filterand_anonymousfilterand),encode_fn:Some(encode_field_filterand_anonymousfilterand),clone_fn:None,get_field_fn:None,set_field_fn:None,choice_variant_index_fn:None,}];
        fn decode_field_filter_filterand(
                bytes: &[u8],
                codec: rasn::Codec,
            ) -> Result<alloc::boxed::Box<dyncore::any::Any>, rasn::error::DecodeError> {
                let value: rasn::types::SetOf<Filter> = codec.decode_from_binary(bytes)?;
                Ok(alloc::boxed::Box::new(value))
            }
            fn encode_field_filter_filterand(
                any: &dyncore::any::Any,
                codec: rasn::Codec,
            ) -> Result<alloc::vec::Vec<u8>, rasn::error::EncodeError> {
                let value = any.downcast_ref::<rasn::types::SetOf<Filter>>().ok_or_else(|| {
                    rasn::error::EncodeError::from_kind(
                        rasn::error::EncodeErrorKind::Custom {
                            msg: alloc::format!("Type mismatch: expected {}", stringify!(rasn::types::SetOf<Filter>)),
                        },
                        codec,
                    )
                })?;
                codec.encode_to_binary(value)
            }
        const FILTEROR_CONSTRAINTS: &[rasn::types::Constraint] = &[rasn::types::Constraint::Size(rasn::types::constraints::Extensible::new(rasn::types::constraints::Size::new(rasn::types::constraints::Bounded::start_from(1usize),)).set_extensible(false),)];
        fn decode_field_filteror_anonymousfilteror(
                bytes: &[u8],
                codec: rasn::Codec,
            ) -> Result<alloc::boxed::Box<dyncore::any::Any>, rasn::error::DecodeError> {
                let value: Filter = codec.decode_from_binary(bytes)?;
                Ok(alloc::boxed::Box::new(value))
            }
            fn encode_field_filteror_anonymousfilteror(
                any: &dyncore::any::Any,
                codec: rasn::Codec,
            ) -> Result<alloc::vec::Vec<u8>, rasn::error::EncodeError> {
                let value = any.downcast_ref::<Filter>().ok_or_else(|| {
                    rasn::error::EncodeError::from_kind(
                        rasn::error::EncodeErrorKind::Custom {
                            msg: alloc::format!("Type mismatch: expected {}", stringify!(Filter)),
                        },
                        codec,
                    )
                })?;
                codec.encode_to_binary(value)
            }
        const FILTEROR_FIELDS: &[rasn::types::TypeMetadata] = &[rasn::types::TypeMetadata{name:"element",identifier:Some("element"),asn_type_name:"Filter",optionality:rasn::types::FieldOptionality::Required,is_extensible:false,constraints:&[],fields:None,is_recursive:false,is_extension:false,tag:None,enumerated_identifiers:None,enumerated_discriminants:None,decode_fn:Some(decode_field_filteror_anonymousfilteror),encode_fn:Some(encode_field_filteror_anonymousfilteror),clone_fn:None,get_field_fn:None,set_field_fn:None,choice_variant_index_fn:None,}];
        fn decode_field_filter_filteror(
                bytes: &[u8],
                codec: rasn::Codec,
            ) -> Result<alloc::boxed::Box<dyncore::any::Any>, rasn::error::DecodeError> {
                let value: rasn::types::SetOf<Filter> = codec.decode_from_binary(bytes)?;
                Ok(alloc::boxed::Box::new(value))
            }
            fn encode_field_filter_filteror(
                any: &dyncore::any::Any,
                codec: rasn::Codec,
            ) -> Result<alloc::vec::Vec<u8>, rasn::error::EncodeError> {
                let value = any.downcast_ref::<rasn::types::SetOf<Filter>>().ok_or_else(|| {
                    rasn::error::EncodeError::from_kind(
                        rasn::error::EncodeErrorKind::Custom {
                            msg: alloc::format!("Type mismatch: expected {}", stringify!(rasn::types::SetOf<Filter>)),
                        },
                        codec,
                    )
                })?;
                codec.encode_to_binary(value)
            }
        fn decode_field_filter_filternot(
                bytes: &[u8],
                codec: rasn::Codec,
            ) -> Result<alloc::boxed::Box<dyncore::any::Any>, rasn::error::DecodeError> {
                let value: Filter = codec.decode_from_binary(bytes)?;
                Ok(alloc::boxed::Box::new(value))
            }
            fn encode_field_filter_filternot(
                any: &dyncore::any::Any,
                codec: rasn::Codec,
            ) -> Result<alloc::vec::Vec<u8>, rasn::error::EncodeError> {
                let value = any.downcast_ref::<Filter>().ok_or_else(|| {
                    rasn::error::EncodeError::from_kind(
                        rasn::error::EncodeErrorKind::Custom {
                            msg: alloc::format!("Type mismatch: expected {}", stringify!(Filter)),
                        },
                        codec,
                    )
                })?;
                codec.encode_to_binary(value)
            }
        fn decode_field_filter_filterequalitymatch(
                bytes: &[u8],
                codec: rasn::Codec,
            ) -> Result<alloc::boxed::Box<dyncore::any::Any>, rasn::error::DecodeError> {
                let value: AttributeValueAssertion = codec.decode_from_binary(bytes)?;
                Ok(alloc::boxed::Box::new(value))
            }
            fn encode_field_filter_filterequalitymatch(
                any: &dyncore::any::Any,
                codec: rasn::Codec,
            ) -> Result<alloc::vec::Vec<u8>, rasn::error::EncodeError> {
                let value = any.downcast_ref::<AttributeValueAssertion>().ok_or_else(|| {
                    rasn::error::EncodeError::from_kind(
                        rasn::error::EncodeErrorKind::Custom {
                            msg: alloc::format!("Type mismatch: expected {}", stringify!(AttributeValueAssertion)),
                        },
                        codec,
                    )
                })?;
                codec.encode_to_binary(value)
            }
        const FILTER_FIELDS: &[rasn::types::TypeMetadata] = &[rasn::types::TypeMetadata{name:"and",identifier:Some("and"),asn_type_name:"SETOF",optionality:rasn::types::FieldOptionality::Required,is_extensible:false,constraints:FILTERAND_CONSTRAINTS,fields:Some(FILTERAND_FIELDS),is_recursive:false,is_extension:false,tag:Some(rasn::types::Tag::new(rasn::types::Class::Context,0u32)),enumerated_identifiers:None,enumerated_discriminants:None,decode_fn:Some(decode_field_filter_filterand),encode_fn:Some(encode_field_filter_filterand),clone_fn:None,get_field_fn:None,set_field_fn:None,choice_variant_index_fn:None,},rasn::types::TypeMetadata{name:"or",identifier:Some("or"),asn_type_name:"SETOF",optionality:rasn::types::FieldOptionality::Required,is_extensible:false,constraints:FILTEROR_CONSTRAINTS,fields:Some(FILTEROR_FIELDS),is_recursive:false,is_extension:false,tag:Some(rasn::types::Tag::new(rasn::types::Class::Context,1u32)),enumerated_identifiers:None,enumerated_discriminants:None,decode_fn:Some(decode_field_filter_filteror),encode_fn:Some(encode_field_filter_filteror),clone_fn:None,get_field_fn:None,set_field_fn:None,choice_variant_index_fn:None,},rasn::types::TypeMetadata{name:"not",identifier:Some("not"),asn_type_name:"Filter",optionality:rasn::types::FieldOptionality::Required,is_extensible:false,constraints:&[],fields:None,is_recursive:false,is_extension:false,tag:Some(rasn::types::Tag::new(rasn::types::Class::Context,2u32)),enumerated_identifiers:None,enumerated_discriminants:None,decode_fn:Some(decode_field_filter_filternot),encode_fn:Some(encode_field_filter_filternot),clone_fn:None,get_field_fn:None,set_field_fn:None,choice_variant_index_fn:None,},rasn::types::TypeMetadata{name:"equalityMatch",identifier:Some("equalityMatch"),asn_type_name:"AttributeValueAssertion",optionality:rasn::types::FieldOptionality::Required,is_extensible:false,constraints:&[],fields:None,is_recursive:false,is_extension:false,tag:Some(rasn::types::Tag::new(rasn::types::Class::Context,3u32)),enumerated_identifiers:None,enumerated_discriminants:None,decode_fn:Some(decode_field_filter_filterequalitymatch),encode_fn:Some(encode_field_filter_filterequalitymatch),clone_fn:None,get_field_fn:None,set_field_fn:None,choice_variant_index_fn:None,},];
        fn decode_Filter(
                bytes: &[u8],
                codec: rasn::Codec,
            ) -> Result<alloc::boxed::Box<dyncore::any::Any>, rasn::error::DecodeError> {
                let value: Filter = codec.decode_from_binary(bytes)?;
                Ok(alloc::boxed::Box::new(value))
            }
            fn encode_Filter(
                any: &dyncore::any::Any,
                codec: rasn::Codec,
            ) -> Result<alloc::vec::Vec<u8>, rasn::error::EncodeError> {
                let value = any.downcast_ref::<Filter>().ok_or_else(|| {
                    rasn::error::EncodeError::from_kind(
                        rasn::error::EncodeErrorKind::Custom {
                            msg: alloc::format!("Type mismatch: expected {}", stringify!(Filter)),
                        },
                        codec,
                    )
                })?;
                codec.encode_to_binary(value)
            }
            fn clone_Filter(any: &dyncore::any::Any) -> alloc::boxed::Box<dyncore::any::Any> {
                let value = any.downcast_ref::<Filter>().expect("Type mismatch in clone_fn");
                alloc::boxed::Box::new(value.clone())
            }
            fn get_field_Filter(any: &dyncore::any::Any, _index: usize,) -> Option<alloc::boxed::Box<dyncore::any::Any>> {
                let value = any.downcast_ref::<Filter>()?;
                match value {
                    Filter::and(inner) => {Some(alloc::boxed::Box::new(inner.clone()) as alloc::boxed::Box<dyncore::any::Any>)}
                    Filter::or(inner) => {Some(alloc::boxed::Box::new(inner.clone()) as alloc::boxed::Box<dyncore::any::Any>)}
                    Filter::not(inner) => {Some(alloc::boxed::Box::new(inner.clone()) as alloc::boxed::Box<dyncore::any::Any>)}
                    Filter::equalityMatch(inner) => {Some(alloc::boxed::Box::new(inner.clone()) as alloc::boxed::Box<dyncore::any::Any>)}
                }
            }
            fn choice_variant_Filter(any: &dyncore::any::Any) -> Option<usize> {
                let value = any.downcast_ref::<Filter>()?;
                Some(match value {
                    Filter::and(_) => 0usize,
                    Filter::or(_) => 1usize,
                    Filter::not(_) => 2usize,
                    Filter::equalityMatch(_) => 3usize,
                })
            }
        inventory::submit!{rasn::types::TypeMetadata{name:stringify!(Filter),identifier:Some("Filter"),asn_type_name:"CHOICE",optionality:rasn::types::FieldOptionality::Required,is_extensible:true,constraints:&[],fields:Some(FILTER_FIELDS),is_recursive:true,is_extension:false,tag:None,enumerated_identifiers:None,enumerated_discriminants:None,decode_fn:Some(decode_Filter),encode_fn:Some(encode_Filter),clone_fn:Some(clone_Filter),get_field_fn:Some(get_field_Filter),set_field_fn:None,choice_variant_index_fn:Some(choice_variant_Filter),}}

        #[derive(AsnType, Metadata, Debug, Clone, Decode, Encode, PartialEq, Eq, Hash)]
        #[rasn(delegate, tag(universal, 4))]
        pub struct LDAPString(pub Utf8String);
        fn decode_LDAPString(
                bytes: &[u8],
                codec: rasn::Codec,
            ) -> Result<alloc::boxed::Box<dyncore::any::Any>, rasn::error::DecodeError> {
                let value: LDAPString = codec.decode_from_binary(bytes)?;
                Ok(alloc::boxed::Box::new(value))
            }
            fn encode_LDAPString(
                any: &dyncore::any::Any,
                codec: rasn::Codec,
            ) -> Result<alloc::vec::Vec<u8>, rasn::error::EncodeError> {
                let value = any.downcast_ref::<LDAPString>().ok_or_else(|| {
                    rasn::error::EncodeError::from_kind(
                        rasn::error::EncodeErrorKind::Custom {
                            msg: alloc::format!("Type mismatch: expected {}", stringify!(LDAPString)),
                        },
                        codec,
                    )
                })?;
                codec.encode_to_binary(value)
            }
            fn clone_LDAPString(any: &dyncore::any::Any) -> alloc::boxed::Box<dyncore::any::Any> {
                let value = any.downcast_ref::<LDAPString>().expect("Type mismatch in clone_fn");
                alloc::boxed::Box::new(value.clone())
            }
        inventory::submit!{rasn::types::TypeMetadata{name:stringify!(LDAPString),identifier:Some("LDAPString"),asn_type_name:"UTF8String",optionality:rasn::types::FieldOptionality::Required,is_extensible:false,constraints:&[],fields:None,is_recursive:false,is_extension:false,tag:None,enumerated_identifiers:None,enumerated_discriminants:None,decode_fn:Some(decode_LDAPString),encode_fn:Some(encode_LDAPString),clone_fn:Some(clone_LDAPString),get_field_fn:None,set_field_fn:None,choice_variant_index_fn:None,}}}
                           "#
);
