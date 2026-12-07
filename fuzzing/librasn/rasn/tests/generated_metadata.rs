#[allow(
    non_camel_case_types,
    non_snake_case,
    non_upper_case_globals,
    unused,
    clippy::too_many_arguments
)]
pub mod test_module {
    extern crate alloc;
    use core::borrow::Borrow;
    use rasn::prelude::*;
    use std::sync::LazyLock;
    #[derive(AsnType, Metadata, Debug, Clone, Decode, Encode, PartialEq, Eq, Hash)]
    #[rasn(automatic_tags)]
    pub struct Address {
        pub street: Utf8String,
        pub city: Utf8String,
        #[rasn(identifier = "zipCode")]
        pub zip_code: Utf8String,
    }
    impl Address {
        pub fn new(street: Utf8String, city: Utf8String, zip_code: Utf8String) -> Self {
            Self {
                street,
                city,
                zip_code,
            }
        }
    }
    fn decode_field_address_addressstreet(
        bytes: &[u8],
        codec: rasn::Codec,
    ) -> Result<alloc::boxed::Box<dyn core::any::Any>, rasn::error::DecodeError> {
        let value: rasn::types::Utf8String = codec.decode_from_binary(bytes)?;
        Ok(alloc::boxed::Box::new(value))
    }
    fn encode_field_address_addressstreet(
        any: &dyn core::any::Any,
        codec: rasn::Codec,
    ) -> Result<alloc::vec::Vec<u8>, rasn::error::EncodeError> {
        let value = any
            .downcast_ref::<rasn::types::Utf8String>()
            .ok_or_else(|| {
                rasn::error::EncodeError::from_kind(
                    rasn::error::EncodeErrorKind::Custom {
                        msg: alloc::format!(
                            "Type mismatch: expected {}",
                            stringify!(rasn::types::Utf8String)
                        ),
                    },
                    codec,
                )
            })?;
        codec.encode_to_binary(value)
    }
    fn decode_field_address_addresscity(
        bytes: &[u8],
        codec: rasn::Codec,
    ) -> Result<alloc::boxed::Box<dyn core::any::Any>, rasn::error::DecodeError> {
        let value: rasn::types::Utf8String = codec.decode_from_binary(bytes)?;
        Ok(alloc::boxed::Box::new(value))
    }
    fn encode_field_address_addresscity(
        any: &dyn core::any::Any,
        codec: rasn::Codec,
    ) -> Result<alloc::vec::Vec<u8>, rasn::error::EncodeError> {
        let value = any
            .downcast_ref::<rasn::types::Utf8String>()
            .ok_or_else(|| {
                rasn::error::EncodeError::from_kind(
                    rasn::error::EncodeErrorKind::Custom {
                        msg: alloc::format!(
                            "Type mismatch: expected {}",
                            stringify!(rasn::types::Utf8String)
                        ),
                    },
                    codec,
                )
            })?;
        codec.encode_to_binary(value)
    }
    const ADDRESSZIPCODE_CONSTRAINTS: &[rasn::types::Constraint] =
        &[rasn::types::Constraint::Size(
            rasn::types::constraints::Extensible::new(rasn::types::constraints::Size::new(
                rasn::types::constraints::Bounded::Single(5usize),
            ))
            .set_extensible(false),
        )];
    fn decode_field_address_addresszipcode(
        bytes: &[u8],
        codec: rasn::Codec,
    ) -> Result<alloc::boxed::Box<dyn core::any::Any>, rasn::error::DecodeError> {
        let value: rasn::types::Utf8String = codec.decode_from_binary(bytes)?;
        Ok(alloc::boxed::Box::new(value))
    }
    fn encode_field_address_addresszipcode(
        any: &dyn core::any::Any,
        codec: rasn::Codec,
    ) -> Result<alloc::vec::Vec<u8>, rasn::error::EncodeError> {
        let value = any
            .downcast_ref::<rasn::types::Utf8String>()
            .ok_or_else(|| {
                rasn::error::EncodeError::from_kind(
                    rasn::error::EncodeErrorKind::Custom {
                        msg: alloc::format!(
                            "Type mismatch: expected {}",
                            stringify!(rasn::types::Utf8String)
                        ),
                    },
                    codec,
                )
            })?;
        codec.encode_to_binary(value)
    }
    const ADDRESS_FIELDS: &[rasn::types::TypeMetadata] = &[
        rasn::types::TypeMetadata {
            name: "street",
            identifier: Some("street"),
            asn_type_name: "UTF8String",
            optionality: rasn::types::FieldOptionality::Required,
            is_extensible: false,
            constraints: &[],
            fields: None,
            is_recursive: false,
            is_extension: false,
            tag: None,
            enumerated_identifiers: None,
            enumerated_discriminants: None,
            decode_fn: Some(decode_field_address_addressstreet),
            encode_fn: Some(encode_field_address_addressstreet),
            clone_fn: None,
            get_field_fn: None,
            set_field_fn: None,
            choice_variant_index_fn: None,
        },
        rasn::types::TypeMetadata {
            name: "city",
            identifier: Some("city"),
            asn_type_name: "UTF8String",
            optionality: rasn::types::FieldOptionality::Required,
            is_extensible: false,
            constraints: &[],
            fields: None,
            is_recursive: false,
            is_extension: false,
            tag: None,
            enumerated_identifiers: None,
            enumerated_discriminants: None,
            decode_fn: Some(decode_field_address_addresscity),
            encode_fn: Some(encode_field_address_addresscity),
            clone_fn: None,
            get_field_fn: None,
            set_field_fn: None,
            choice_variant_index_fn: None,
        },
        rasn::types::TypeMetadata {
            name: "zipCode",
            identifier: Some("zipCode"),
            asn_type_name: "UTF8String",
            optionality: rasn::types::FieldOptionality::Required,
            is_extensible: false,
            constraints: ADDRESSZIPCODE_CONSTRAINTS,
            fields: None,
            is_recursive: false,
            is_extension: false,
            tag: None,
            enumerated_identifiers: None,
            enumerated_discriminants: None,
            decode_fn: Some(decode_field_address_addresszipcode),
            encode_fn: Some(encode_field_address_addresszipcode),
            clone_fn: None,
            get_field_fn: None,
            set_field_fn: None,
            choice_variant_index_fn: None,
        },
    ];
    fn decode_Address(
        bytes: &[u8],
        codec: rasn::Codec,
    ) -> Result<alloc::boxed::Box<dyn core::any::Any>, rasn::error::DecodeError> {
        let value: Address = codec.decode_from_binary(bytes)?;
        Ok(alloc::boxed::Box::new(value))
    }
    fn encode_Address(
        any: &dyn core::any::Any,
        codec: rasn::Codec,
    ) -> Result<alloc::vec::Vec<u8>, rasn::error::EncodeError> {
        let value = any.downcast_ref::<Address>().ok_or_else(|| {
            rasn::error::EncodeError::from_kind(
                rasn::error::EncodeErrorKind::Custom {
                    msg: alloc::format!("Type mismatch: expected {}", stringify!(Address)),
                },
                codec,
            )
        })?;
        codec.encode_to_binary(value)
    }
    fn clone_Address(any: &dyn core::any::Any) -> alloc::boxed::Box<dyn core::any::Any> {
        let value = any
            .downcast_ref::<Address>()
            .expect("Type mismatch in clone_fn");
        alloc::boxed::Box::new(value.clone())
    }
    fn get_field_Address(
        any: &dyn core::any::Any,
        index: usize,
    ) -> Option<alloc::boxed::Box<dyn core::any::Any>> {
        let value = any.downcast_ref::<Address>()?;
        match index {
            0usize => Some(alloc::boxed::Box::new(value.street.clone())
                as alloc::boxed::Box<dyn core::any::Any>),
            1usize => {
                Some(alloc::boxed::Box::new(value.city.clone())
                    as alloc::boxed::Box<dyn core::any::Any>)
            }
            2usize => Some(alloc::boxed::Box::new(value.zip_code.clone())
                as alloc::boxed::Box<dyn core::any::Any>),
            _ => None,
        }
    }
    fn set_field_Address(
        any: &mut dyn core::any::Any,
        index: usize,
        field_value: alloc::boxed::Box<dyn core::any::Any>,
    ) -> bool {
        let Some(value) = any.downcast_mut::<Address>() else {
            return false;
        };
        match index {
            0usize => {
                if let Ok(field_val) = field_value.downcast::<Utf8String>() {
                    value.street = *field_val;
                    true
                } else {
                    false
                }
            }
            1usize => {
                if let Ok(field_val) = field_value.downcast::<Utf8String>() {
                    value.city = *field_val;
                    true
                } else {
                    false
                }
            }
            2usize => {
                if let Ok(field_val) = field_value.downcast::<Utf8String>() {
                    value.zip_code = *field_val;
                    true
                } else {
                    false
                }
            }
            _ => false,
        }
    }
    inventory::submit! { rasn :: types :: TypeMetadata { name : stringify ! (Address) , identifier : Some ("Address") , asn_type_name : "SEQUENCE" , optionality : rasn :: types :: FieldOptionality :: Required , is_extensible : false , constraints : & [] , fields : Some (ADDRESS_FIELDS) , is_recursive : false , is_extension : false , tag : None , enumerated_identifiers : None , enumerated_discriminants : None , decode_fn : Some (decode_Address) , encode_fn : Some (encode_Address) , clone_fn : Some (clone_Address) , get_field_fn : Some (get_field_Address) , set_field_fn : Some (set_field_Address) , choice_variant_index_fn : None , } }
    #[derive(AsnType, Metadata, Debug, Clone, Decode, Encode, PartialEq, Eq, Hash)]
    #[rasn(choice, automatic_tags)]
    pub enum ContactMethod {
        email(Utf8String),
        phone(Utf8String),
        address(Address),
    }
    fn decode_field_contactmethod_contactmethodemail(
        bytes: &[u8],
        codec: rasn::Codec,
    ) -> Result<alloc::boxed::Box<dyn core::any::Any>, rasn::error::DecodeError> {
        let value: rasn::types::Utf8String = codec.decode_from_binary(bytes)?;
        Ok(alloc::boxed::Box::new(value))
    }
    fn encode_field_contactmethod_contactmethodemail(
        any: &dyn core::any::Any,
        codec: rasn::Codec,
    ) -> Result<alloc::vec::Vec<u8>, rasn::error::EncodeError> {
        let value = any
            .downcast_ref::<rasn::types::Utf8String>()
            .ok_or_else(|| {
                rasn::error::EncodeError::from_kind(
                    rasn::error::EncodeErrorKind::Custom {
                        msg: alloc::format!(
                            "Type mismatch: expected {}",
                            stringify!(rasn::types::Utf8String)
                        ),
                    },
                    codec,
                )
            })?;
        codec.encode_to_binary(value)
    }
    fn decode_field_contactmethod_contactmethodphone(
        bytes: &[u8],
        codec: rasn::Codec,
    ) -> Result<alloc::boxed::Box<dyn core::any::Any>, rasn::error::DecodeError> {
        let value: rasn::types::Utf8String = codec.decode_from_binary(bytes)?;
        Ok(alloc::boxed::Box::new(value))
    }
    fn encode_field_contactmethod_contactmethodphone(
        any: &dyn core::any::Any,
        codec: rasn::Codec,
    ) -> Result<alloc::vec::Vec<u8>, rasn::error::EncodeError> {
        let value = any
            .downcast_ref::<rasn::types::Utf8String>()
            .ok_or_else(|| {
                rasn::error::EncodeError::from_kind(
                    rasn::error::EncodeErrorKind::Custom {
                        msg: alloc::format!(
                            "Type mismatch: expected {}",
                            stringify!(rasn::types::Utf8String)
                        ),
                    },
                    codec,
                )
            })?;
        codec.encode_to_binary(value)
    }
    fn decode_field_contactmethod_contactmethodaddress(
        bytes: &[u8],
        codec: rasn::Codec,
    ) -> Result<alloc::boxed::Box<dyn core::any::Any>, rasn::error::DecodeError> {
        let value: Address = codec.decode_from_binary(bytes)?;
        Ok(alloc::boxed::Box::new(value))
    }
    fn encode_field_contactmethod_contactmethodaddress(
        any: &dyn core::any::Any,
        codec: rasn::Codec,
    ) -> Result<alloc::vec::Vec<u8>, rasn::error::EncodeError> {
        let value = any.downcast_ref::<Address>().ok_or_else(|| {
            rasn::error::EncodeError::from_kind(
                rasn::error::EncodeErrorKind::Custom {
                    msg: alloc::format!("Type mismatch: expected {}", stringify!(Address)),
                },
                codec,
            )
        })?;
        codec.encode_to_binary(value)
    }
    const CONTACTMETHOD_FIELDS: &[rasn::types::TypeMetadata] = &[
        rasn::types::TypeMetadata {
            name: "email",
            identifier: Some("email"),
            asn_type_name: "UTF8String",
            optionality: rasn::types::FieldOptionality::Required,
            is_extensible: false,
            constraints: &[],
            fields: None,
            is_recursive: false,
            is_extension: false,
            tag: None,
            enumerated_identifiers: None,
            enumerated_discriminants: None,
            decode_fn: Some(decode_field_contactmethod_contactmethodemail),
            encode_fn: Some(encode_field_contactmethod_contactmethodemail),
            clone_fn: None,
            get_field_fn: None,
            set_field_fn: None,
            choice_variant_index_fn: None,
        },
        rasn::types::TypeMetadata {
            name: "phone",
            identifier: Some("phone"),
            asn_type_name: "UTF8String",
            optionality: rasn::types::FieldOptionality::Required,
            is_extensible: false,
            constraints: &[],
            fields: None,
            is_recursive: false,
            is_extension: false,
            tag: None,
            enumerated_identifiers: None,
            enumerated_discriminants: None,
            decode_fn: Some(decode_field_contactmethod_contactmethodphone),
            encode_fn: Some(encode_field_contactmethod_contactmethodphone),
            clone_fn: None,
            get_field_fn: None,
            set_field_fn: None,
            choice_variant_index_fn: None,
        },
        rasn::types::TypeMetadata {
            name: "address",
            identifier: Some("address"),
            asn_type_name: "Address",
            optionality: rasn::types::FieldOptionality::Required,
            is_extensible: false,
            constraints: &[],
            fields: None,
            is_recursive: false,
            is_extension: false,
            tag: None,
            enumerated_identifiers: None,
            enumerated_discriminants: None,
            decode_fn: Some(decode_field_contactmethod_contactmethodaddress),
            encode_fn: Some(encode_field_contactmethod_contactmethodaddress),
            clone_fn: None,
            get_field_fn: None,
            set_field_fn: None,
            choice_variant_index_fn: None,
        },
    ];
    fn decode_ContactMethod(
        bytes: &[u8],
        codec: rasn::Codec,
    ) -> Result<alloc::boxed::Box<dyn core::any::Any>, rasn::error::DecodeError> {
        let value: ContactMethod = codec.decode_from_binary(bytes)?;
        Ok(alloc::boxed::Box::new(value))
    }
    fn encode_ContactMethod(
        any: &dyn core::any::Any,
        codec: rasn::Codec,
    ) -> Result<alloc::vec::Vec<u8>, rasn::error::EncodeError> {
        let value = any.downcast_ref::<ContactMethod>().ok_or_else(|| {
            rasn::error::EncodeError::from_kind(
                rasn::error::EncodeErrorKind::Custom {
                    msg: alloc::format!("Type mismatch: expected {}", stringify!(ContactMethod)),
                },
                codec,
            )
        })?;
        codec.encode_to_binary(value)
    }
    fn clone_ContactMethod(any: &dyn core::any::Any) -> alloc::boxed::Box<dyn core::any::Any> {
        let value = any
            .downcast_ref::<ContactMethod>()
            .expect("Type mismatch in clone_fn");
        alloc::boxed::Box::new(value.clone())
    }
    fn get_field_ContactMethod(
        any: &dyn core::any::Any,
        _index: usize,
    ) -> Option<alloc::boxed::Box<dyn core::any::Any>> {
        let value = any.downcast_ref::<ContactMethod>()?;
        match value {
            ContactMethod::email(inner) => {
                Some(alloc::boxed::Box::new(inner.clone()) as alloc::boxed::Box<dyn core::any::Any>)
            }
            ContactMethod::phone(inner) => {
                Some(alloc::boxed::Box::new(inner.clone()) as alloc::boxed::Box<dyn core::any::Any>)
            }
            ContactMethod::address(inner) => {
                Some(alloc::boxed::Box::new(inner.clone()) as alloc::boxed::Box<dyn core::any::Any>)
            }
        }
    }
    fn choice_variant_ContactMethod(any: &dyn core::any::Any) -> Option<usize> {
        let value = any.downcast_ref::<ContactMethod>()?;
        Some(match value {
            ContactMethod::email(_) => 0usize,
            ContactMethod::phone(_) => 1usize,
            ContactMethod::address(_) => 2usize,
        })
    }
    inventory::submit! { rasn :: types :: TypeMetadata { name : stringify ! (ContactMethod) , identifier : Some ("ContactMethod") , asn_type_name : "CHOICE" , optionality : rasn :: types :: FieldOptionality :: Required , is_extensible : false , constraints : & [] , fields : Some (CONTACTMETHOD_FIELDS) , is_recursive : false , is_extension : false , tag : None , enumerated_identifiers : None , enumerated_discriminants : None , decode_fn : Some (decode_ContactMethod) , encode_fn : Some (encode_ContactMethod) , clone_fn : Some (clone_ContactMethod) , get_field_fn : Some (get_field_ContactMethod) , set_field_fn : None , choice_variant_index_fn : Some (choice_variant_ContactMethod) , } }
    #[derive(AsnType, Metadata, Debug, Clone, Decode, Encode, PartialEq, Eq, Hash)]
    #[rasn(delegate)]
    pub struct Email(pub Utf8String);
    const EMAIL_PATTERN_0: rasn::types::PatternConstraint = rasn::types::PatternConstraint {
        pattern: "[a-zA-Z0-9._%+-]+@[a-zA-Z0-9.-]+\\.[a-zA-Z]{2,}",
    };
    const EMAIL_CONSTRAINTS: &[rasn::types::Constraint] =
        &[rasn::types::Constraint::Pattern(&EMAIL_PATTERN_0)];
    fn decode_Email(
        bytes: &[u8],
        codec: rasn::Codec,
    ) -> Result<alloc::boxed::Box<dyn core::any::Any>, rasn::error::DecodeError> {
        let value: Email = codec.decode_from_binary(bytes)?;
        Ok(alloc::boxed::Box::new(value))
    }
    fn encode_Email(
        any: &dyn core::any::Any,
        codec: rasn::Codec,
    ) -> Result<alloc::vec::Vec<u8>, rasn::error::EncodeError> {
        let value = any.downcast_ref::<Email>().ok_or_else(|| {
            rasn::error::EncodeError::from_kind(
                rasn::error::EncodeErrorKind::Custom {
                    msg: alloc::format!("Type mismatch: expected {}", stringify!(Email)),
                },
                codec,
            )
        })?;
        codec.encode_to_binary(value)
    }
    fn clone_Email(any: &dyn core::any::Any) -> alloc::boxed::Box<dyn core::any::Any> {
        let value = any
            .downcast_ref::<Email>()
            .expect("Type mismatch in clone_fn");
        alloc::boxed::Box::new(value.clone())
    }
    inventory::submit! { rasn :: types :: TypeMetadata { name : stringify ! (Email) , identifier : Some ("Email") , asn_type_name : "UTF8String" , optionality : rasn :: types :: FieldOptionality :: Required , is_extensible : false , constraints : EMAIL_CONSTRAINTS , fields : None , is_recursive : false , is_extension : false , tag : None , enumerated_identifiers : None , enumerated_discriminants : None , decode_fn : Some (decode_Email) , encode_fn : Some (encode_Email) , clone_fn : Some (clone_Email) , get_field_fn : None , set_field_fn : None , choice_variant_index_fn : None , } }
    #[derive(AsnType, Metadata, Debug, Clone, Decode, Encode, PartialEq, Eq, Hash)]
    #[rasn(automatic_tags)]
    pub struct Employee {
        pub person: Person,
        pub address: Option<Address>,
        #[rasn(default = "employee_salary_default")]
        pub salary: Integer,
        pub department: Utf8String,
    }
    impl Employee {
        pub fn new(
            person: Person,
            address: Option<Address>,
            salary: Integer,
            department: Utf8String,
        ) -> Self {
            Self {
                person,
                address,
                salary,
                department,
            }
        }
    }
    fn employee_salary_default() -> Integer {
        Integer::from(50000i128)
    }
    fn decode_field_employee_employeeperson(
        bytes: &[u8],
        codec: rasn::Codec,
    ) -> Result<alloc::boxed::Box<dyn core::any::Any>, rasn::error::DecodeError> {
        let value: Person = codec.decode_from_binary(bytes)?;
        Ok(alloc::boxed::Box::new(value))
    }
    fn encode_field_employee_employeeperson(
        any: &dyn core::any::Any,
        codec: rasn::Codec,
    ) -> Result<alloc::vec::Vec<u8>, rasn::error::EncodeError> {
        let value = any.downcast_ref::<Person>().ok_or_else(|| {
            rasn::error::EncodeError::from_kind(
                rasn::error::EncodeErrorKind::Custom {
                    msg: alloc::format!("Type mismatch: expected {}", stringify!(Person)),
                },
                codec,
            )
        })?;
        codec.encode_to_binary(value)
    }
    fn decode_field_employee_employeeaddress(
        bytes: &[u8],
        codec: rasn::Codec,
    ) -> Result<alloc::boxed::Box<dyn core::any::Any>, rasn::error::DecodeError> {
        let value: Address = codec.decode_from_binary(bytes)?;
        Ok(alloc::boxed::Box::new(Some(value)))
    }
    fn encode_field_employee_employeeaddress(
        any: &dyn core::any::Any,
        codec: rasn::Codec,
    ) -> Result<alloc::vec::Vec<u8>, rasn::error::EncodeError> {
        let opt_value = any.downcast_ref::<Option<Address>>().ok_or_else(|| {
            rasn::error::EncodeError::from_kind(
                rasn::error::EncodeErrorKind::Custom {
                    msg: alloc::format!("Type mismatch: expected {}", stringify!(Option<Address>)),
                },
                codec,
            )
        })?;
        match opt_value {
            Some(value) => codec.encode_to_binary(value),
            None => Ok(alloc::vec::Vec::new()),
        }
    }
    const EMPLOYEESALARY_DEFAULT: rasn::types::DefaultValue =
        rasn::types::DefaultValue::Integer(50000i128);
    fn decode_field_employee_employeesalary(
        bytes: &[u8],
        codec: rasn::Codec,
    ) -> Result<alloc::boxed::Box<dyn core::any::Any>, rasn::error::DecodeError> {
        let value: rasn::types::Integer = codec.decode_from_binary(bytes)?;
        Ok(alloc::boxed::Box::new(value))
    }
    fn encode_field_employee_employeesalary(
        any: &dyn core::any::Any,
        codec: rasn::Codec,
    ) -> Result<alloc::vec::Vec<u8>, rasn::error::EncodeError> {
        let value = any.downcast_ref::<rasn::types::Integer>().ok_or_else(|| {
            rasn::error::EncodeError::from_kind(
                rasn::error::EncodeErrorKind::Custom {
                    msg: alloc::format!(
                        "Type mismatch: expected {}",
                        stringify!(rasn::types::Integer)
                    ),
                },
                codec,
            )
        })?;
        codec.encode_to_binary(value)
    }
    fn decode_field_employee_employeedepartment(
        bytes: &[u8],
        codec: rasn::Codec,
    ) -> Result<alloc::boxed::Box<dyn core::any::Any>, rasn::error::DecodeError> {
        let value: rasn::types::Utf8String = codec.decode_from_binary(bytes)?;
        Ok(alloc::boxed::Box::new(value))
    }
    fn encode_field_employee_employeedepartment(
        any: &dyn core::any::Any,
        codec: rasn::Codec,
    ) -> Result<alloc::vec::Vec<u8>, rasn::error::EncodeError> {
        let value = any
            .downcast_ref::<rasn::types::Utf8String>()
            .ok_or_else(|| {
                rasn::error::EncodeError::from_kind(
                    rasn::error::EncodeErrorKind::Custom {
                        msg: alloc::format!(
                            "Type mismatch: expected {}",
                            stringify!(rasn::types::Utf8String)
                        ),
                    },
                    codec,
                )
            })?;
        codec.encode_to_binary(value)
    }
    const EMPLOYEE_FIELDS: &[rasn::types::TypeMetadata] = &[
        rasn::types::TypeMetadata {
            name: "person",
            identifier: Some("person"),
            asn_type_name: "Person",
            optionality: rasn::types::FieldOptionality::Required,
            is_extensible: false,
            constraints: &[],
            fields: None,
            is_recursive: false,
            is_extension: false,
            tag: None,
            enumerated_identifiers: None,
            enumerated_discriminants: None,
            decode_fn: Some(decode_field_employee_employeeperson),
            encode_fn: Some(encode_field_employee_employeeperson),
            clone_fn: None,
            get_field_fn: None,
            set_field_fn: None,
            choice_variant_index_fn: None,
        },
        rasn::types::TypeMetadata {
            name: "address",
            identifier: Some("address"),
            asn_type_name: "Address",
            optionality: rasn::types::FieldOptionality::Optional,
            is_extensible: false,
            constraints: &[],
            fields: None,
            is_recursive: false,
            is_extension: false,
            tag: None,
            enumerated_identifiers: None,
            enumerated_discriminants: None,
            decode_fn: Some(decode_field_employee_employeeaddress),
            encode_fn: Some(encode_field_employee_employeeaddress),
            clone_fn: None,
            get_field_fn: None,
            set_field_fn: None,
            choice_variant_index_fn: None,
        },
        rasn::types::TypeMetadata {
            name: "salary",
            identifier: Some("salary"),
            asn_type_name: "INTEGER",
            optionality: rasn::types::FieldOptionality::Default(&EMPLOYEESALARY_DEFAULT),
            is_extensible: false,
            constraints: &[],
            fields: None,
            is_recursive: false,
            is_extension: false,
            tag: None,
            enumerated_identifiers: None,
            enumerated_discriminants: None,
            decode_fn: Some(decode_field_employee_employeesalary),
            encode_fn: Some(encode_field_employee_employeesalary),
            clone_fn: None,
            get_field_fn: None,
            set_field_fn: None,
            choice_variant_index_fn: None,
        },
        rasn::types::TypeMetadata {
            name: "department",
            identifier: Some("department"),
            asn_type_name: "UTF8String",
            optionality: rasn::types::FieldOptionality::Required,
            is_extensible: false,
            constraints: &[],
            fields: None,
            is_recursive: false,
            is_extension: false,
            tag: None,
            enumerated_identifiers: None,
            enumerated_discriminants: None,
            decode_fn: Some(decode_field_employee_employeedepartment),
            encode_fn: Some(encode_field_employee_employeedepartment),
            clone_fn: None,
            get_field_fn: None,
            set_field_fn: None,
            choice_variant_index_fn: None,
        },
    ];
    fn decode_Employee(
        bytes: &[u8],
        codec: rasn::Codec,
    ) -> Result<alloc::boxed::Box<dyn core::any::Any>, rasn::error::DecodeError> {
        let value: Employee = codec.decode_from_binary(bytes)?;
        Ok(alloc::boxed::Box::new(value))
    }
    fn encode_Employee(
        any: &dyn core::any::Any,
        codec: rasn::Codec,
    ) -> Result<alloc::vec::Vec<u8>, rasn::error::EncodeError> {
        let value = any.downcast_ref::<Employee>().ok_or_else(|| {
            rasn::error::EncodeError::from_kind(
                rasn::error::EncodeErrorKind::Custom {
                    msg: alloc::format!("Type mismatch: expected {}", stringify!(Employee)),
                },
                codec,
            )
        })?;
        codec.encode_to_binary(value)
    }
    fn clone_Employee(any: &dyn core::any::Any) -> alloc::boxed::Box<dyn core::any::Any> {
        let value = any
            .downcast_ref::<Employee>()
            .expect("Type mismatch in clone_fn");
        alloc::boxed::Box::new(value.clone())
    }
    fn get_field_Employee(
        any: &dyn core::any::Any,
        index: usize,
    ) -> Option<alloc::boxed::Box<dyn core::any::Any>> {
        let value = any.downcast_ref::<Employee>()?;
        match index {
            0usize => Some(alloc::boxed::Box::new(value.person.clone())
                as alloc::boxed::Box<dyn core::any::Any>),
            1usize => Some(alloc::boxed::Box::new(value.address.clone())
                as alloc::boxed::Box<dyn core::any::Any>),
            2usize => Some(alloc::boxed::Box::new(value.salary.clone())
                as alloc::boxed::Box<dyn core::any::Any>),
            3usize => Some(alloc::boxed::Box::new(value.department.clone())
                as alloc::boxed::Box<dyn core::any::Any>),
            _ => None,
        }
    }
    fn set_field_Employee(
        any: &mut dyn core::any::Any,
        index: usize,
        field_value: alloc::boxed::Box<dyn core::any::Any>,
    ) -> bool {
        let Some(value) = any.downcast_mut::<Employee>() else {
            return false;
        };
        match index {
            0usize => {
                if let Ok(field_val) = field_value.downcast::<Person>() {
                    value.person = *field_val;
                    true
                } else {
                    false
                }
            }
            1usize => {
                if let Ok(field_val) = field_value.downcast::<Option<Address>>() {
                    value.address = *field_val;
                    true
                } else {
                    false
                }
            }
            2usize => {
                if let Ok(field_val) = field_value.downcast::<Integer>() {
                    value.salary = *field_val;
                    true
                } else {
                    false
                }
            }
            3usize => {
                if let Ok(field_val) = field_value.downcast::<Utf8String>() {
                    value.department = *field_val;
                    true
                } else {
                    false
                }
            }
            _ => false,
        }
    }
    inventory::submit! { rasn :: types :: TypeMetadata { name : stringify ! (Employee) , identifier : Some ("Employee") , asn_type_name : "SEQUENCE" , optionality : rasn :: types :: FieldOptionality :: Required , is_extensible : false , constraints : & [] , fields : Some (EMPLOYEE_FIELDS) , is_recursive : false , is_extension : false , tag : None , enumerated_identifiers : None , enumerated_discriminants : None , decode_fn : Some (decode_Employee) , encode_fn : Some (encode_Employee) , clone_fn : Some (clone_Employee) , get_field_fn : Some (get_field_Employee) , set_field_fn : Some (set_field_Employee) , choice_variant_index_fn : None , } }
    #[derive(AsnType, Metadata, Debug, Clone, Decode, Encode, PartialEq, Eq, Hash)]
    #[rasn(delegate)]
    pub struct Encoded(pub OctetString);
    const ENCODED_CONTENT_0: rasn::types::ContainingConstraint =
        rasn::types::ContainingConstraint::Containing("Person");
    const ENCODED_CONSTRAINTS: &[rasn::types::Constraint] =
        &[rasn::types::Constraint::Containing(&ENCODED_CONTENT_0)];
    fn decode_Encoded(
        bytes: &[u8],
        codec: rasn::Codec,
    ) -> Result<alloc::boxed::Box<dyn core::any::Any>, rasn::error::DecodeError> {
        let value: Encoded = codec.decode_from_binary(bytes)?;
        Ok(alloc::boxed::Box::new(value))
    }
    fn encode_Encoded(
        any: &dyn core::any::Any,
        codec: rasn::Codec,
    ) -> Result<alloc::vec::Vec<u8>, rasn::error::EncodeError> {
        let value = any.downcast_ref::<Encoded>().ok_or_else(|| {
            rasn::error::EncodeError::from_kind(
                rasn::error::EncodeErrorKind::Custom {
                    msg: alloc::format!("Type mismatch: expected {}", stringify!(Encoded)),
                },
                codec,
            )
        })?;
        codec.encode_to_binary(value)
    }
    fn clone_Encoded(any: &dyn core::any::Any) -> alloc::boxed::Box<dyn core::any::Any> {
        let value = any
            .downcast_ref::<Encoded>()
            .expect("Type mismatch in clone_fn");
        alloc::boxed::Box::new(value.clone())
    }
    inventory::submit! { rasn :: types :: TypeMetadata { name : stringify ! (Encoded) , identifier : Some ("Encoded") , asn_type_name : "OCTET STRING" , optionality : rasn :: types :: FieldOptionality :: Required , is_extensible : false , constraints : ENCODED_CONSTRAINTS , fields : None , is_recursive : false , is_extension : false , tag : None , enumerated_identifiers : None , enumerated_discriminants : None , decode_fn : Some (decode_Encoded) , encode_fn : Some (encode_Encoded) , clone_fn : Some (clone_Encoded) , get_field_fn : None , set_field_fn : None , choice_variant_index_fn : None , } }
    #[derive(AsnType, Metadata, Debug, Clone, Decode, Encode, PartialEq, Eq, Hash)]
    #[rasn(delegate, value("0..=100", extensible))]
    pub struct ExtInt(pub Integer);
    const EXTINT_CONSTRAINTS: &[rasn::types::Constraint] = &[rasn::types::Constraint::Value(
        rasn::types::constraints::Extensible::new(rasn::types::constraints::Value::new(
            rasn::types::constraints::Bounded::Range {
                start: Some(0i128),
                end: Some(100i128),
            },
        ))
        .set_extensible(true),
    )];
    fn decode_ExtInt(
        bytes: &[u8],
        codec: rasn::Codec,
    ) -> Result<alloc::boxed::Box<dyn core::any::Any>, rasn::error::DecodeError> {
        let value: ExtInt = codec.decode_from_binary(bytes)?;
        Ok(alloc::boxed::Box::new(value))
    }
    fn encode_ExtInt(
        any: &dyn core::any::Any,
        codec: rasn::Codec,
    ) -> Result<alloc::vec::Vec<u8>, rasn::error::EncodeError> {
        let value = any.downcast_ref::<ExtInt>().ok_or_else(|| {
            rasn::error::EncodeError::from_kind(
                rasn::error::EncodeErrorKind::Custom {
                    msg: alloc::format!("Type mismatch: expected {}", stringify!(ExtInt)),
                },
                codec,
            )
        })?;
        codec.encode_to_binary(value)
    }
    fn clone_ExtInt(any: &dyn core::any::Any) -> alloc::boxed::Box<dyn core::any::Any> {
        let value = any
            .downcast_ref::<ExtInt>()
            .expect("Type mismatch in clone_fn");
        alloc::boxed::Box::new(value.clone())
    }
    inventory::submit! { rasn :: types :: TypeMetadata { name : stringify ! (ExtInt) , identifier : Some ("ExtInt") , asn_type_name : "INTEGER" , optionality : rasn :: types :: FieldOptionality :: Required , is_extensible : false , constraints : EXTINT_CONSTRAINTS , fields : None , is_recursive : false , is_extension : false , tag : None , enumerated_identifiers : None , enumerated_discriminants : None , decode_fn : Some (decode_ExtInt) , encode_fn : Some (encode_ExtInt) , clone_fn : Some (clone_ExtInt) , get_field_fn : None , set_field_fn : None , choice_variant_index_fn : None , } }
    #[derive(AsnType, Metadata, Debug, Clone, Decode, Encode, PartialEq, Eq, Hash)]
    #[rasn(delegate, size("10"))]
    pub struct FixedSize(pub Utf8String);
    const FIXEDSIZE_CONSTRAINTS: &[rasn::types::Constraint] = &[rasn::types::Constraint::Size(
        rasn::types::constraints::Extensible::new(rasn::types::constraints::Size::new(
            rasn::types::constraints::Bounded::Single(10usize),
        ))
        .set_extensible(false),
    )];
    fn decode_FixedSize(
        bytes: &[u8],
        codec: rasn::Codec,
    ) -> Result<alloc::boxed::Box<dyn core::any::Any>, rasn::error::DecodeError> {
        let value: FixedSize = codec.decode_from_binary(bytes)?;
        Ok(alloc::boxed::Box::new(value))
    }
    fn encode_FixedSize(
        any: &dyn core::any::Any,
        codec: rasn::Codec,
    ) -> Result<alloc::vec::Vec<u8>, rasn::error::EncodeError> {
        let value = any.downcast_ref::<FixedSize>().ok_or_else(|| {
            rasn::error::EncodeError::from_kind(
                rasn::error::EncodeErrorKind::Custom {
                    msg: alloc::format!("Type mismatch: expected {}", stringify!(FixedSize)),
                },
                codec,
            )
        })?;
        codec.encode_to_binary(value)
    }
    fn clone_FixedSize(any: &dyn core::any::Any) -> alloc::boxed::Box<dyn core::any::Any> {
        let value = any
            .downcast_ref::<FixedSize>()
            .expect("Type mismatch in clone_fn");
        alloc::boxed::Box::new(value.clone())
    }
    inventory::submit! { rasn :: types :: TypeMetadata { name : stringify ! (FixedSize) , identifier : Some ("FixedSize") , asn_type_name : "UTF8String" , optionality : rasn :: types :: FieldOptionality :: Required , is_extensible : false , constraints : FIXEDSIZE_CONSTRAINTS , fields : None , is_recursive : false , is_extension : false , tag : None , enumerated_identifiers : None , enumerated_discriminants : None , decode_fn : Some (decode_FixedSize) , encode_fn : Some (encode_FixedSize) , clone_fn : Some (clone_FixedSize) , get_field_fn : None , set_field_fn : None , choice_variant_index_fn : None , } }
    #[derive(AsnType, Metadata, Debug, Clone, Decode, Encode, PartialEq, Eq, Hash)]
    #[rasn(automatic_tags)]
    pub struct Person {
        pub name: Utf8String,
        #[rasn(value("0..=100"))]
        pub age: u8,
        pub email: Option<Utf8String>,
    }
    impl Person {
        pub fn new(name: Utf8String, age: u8, email: Option<Utf8String>) -> Self {
            Self { name, age, email }
        }
    }
    const PERSONNAME_CONSTRAINTS: &[rasn::types::Constraint] = &[rasn::types::Constraint::Size(
        rasn::types::constraints::Extensible::new(rasn::types::constraints::Size::new(
            rasn::types::constraints::Bounded::Range {
                start: Some(1usize),
                end: Some(10usize),
            },
        ))
        .set_extensible(false),
    )];
    fn decode_field_person_personname(
        bytes: &[u8],
        codec: rasn::Codec,
    ) -> Result<alloc::boxed::Box<dyn core::any::Any>, rasn::error::DecodeError> {
        let value: rasn::types::Utf8String = codec.decode_from_binary(bytes)?;
        Ok(alloc::boxed::Box::new(value))
    }
    fn encode_field_person_personname(
        any: &dyn core::any::Any,
        codec: rasn::Codec,
    ) -> Result<alloc::vec::Vec<u8>, rasn::error::EncodeError> {
        let value = any
            .downcast_ref::<rasn::types::Utf8String>()
            .ok_or_else(|| {
                rasn::error::EncodeError::from_kind(
                    rasn::error::EncodeErrorKind::Custom {
                        msg: alloc::format!(
                            "Type mismatch: expected {}",
                            stringify!(rasn::types::Utf8String)
                        ),
                    },
                    codec,
                )
            })?;
        codec.encode_to_binary(value)
    }
    const PERSONAGE_CONSTRAINTS: &[rasn::types::Constraint] = &[rasn::types::Constraint::Value(
        rasn::types::constraints::Extensible::new(rasn::types::constraints::Value::new(
            rasn::types::constraints::Bounded::Range {
                start: Some(0i128),
                end: Some(100i128),
            },
        ))
        .set_extensible(false),
    )];
    fn decode_field_person_personage(
        bytes: &[u8],
        codec: rasn::Codec,
    ) -> Result<alloc::boxed::Box<dyn core::any::Any>, rasn::error::DecodeError> {
        let value: u8 = codec.decode_from_binary(bytes)?;
        Ok(alloc::boxed::Box::new(value))
    }
    fn encode_field_person_personage(
        any: &dyn core::any::Any,
        codec: rasn::Codec,
    ) -> Result<alloc::vec::Vec<u8>, rasn::error::EncodeError> {
        let value = any.downcast_ref::<u8>().ok_or_else(|| {
            rasn::error::EncodeError::from_kind(
                rasn::error::EncodeErrorKind::Custom {
                    msg: alloc::format!("Type mismatch: expected {}", stringify!(u8)),
                },
                codec,
            )
        })?;
        codec.encode_to_binary(value)
    }
    fn decode_field_person_personemail(
        bytes: &[u8],
        codec: rasn::Codec,
    ) -> Result<alloc::boxed::Box<dyn core::any::Any>, rasn::error::DecodeError> {
        let value: rasn::types::Utf8String = codec.decode_from_binary(bytes)?;
        Ok(alloc::boxed::Box::new(Some(value)))
    }
    fn encode_field_person_personemail(
        any: &dyn core::any::Any,
        codec: rasn::Codec,
    ) -> Result<alloc::vec::Vec<u8>, rasn::error::EncodeError> {
        let opt_value = any
            .downcast_ref::<Option<rasn::types::Utf8String>>()
            .ok_or_else(|| {
                rasn::error::EncodeError::from_kind(
                    rasn::error::EncodeErrorKind::Custom {
                        msg: alloc::format!(
                            "Type mismatch: expected {}",
                            stringify!(Option<rasn::types::Utf8String>)
                        ),
                    },
                    codec,
                )
            })?;
        match opt_value {
            Some(value) => codec.encode_to_binary(value),
            None => Ok(alloc::vec::Vec::new()),
        }
    }
    const PERSON_FIELDS: &[rasn::types::TypeMetadata] = &[
        rasn::types::TypeMetadata {
            name: "name",
            identifier: Some("name"),
            asn_type_name: "UTF8String",
            optionality: rasn::types::FieldOptionality::Required,
            is_extensible: false,
            constraints: PERSONNAME_CONSTRAINTS,
            fields: None,
            is_recursive: false,
            is_extension: false,
            tag: None,
            enumerated_identifiers: None,
            enumerated_discriminants: None,
            decode_fn: Some(decode_field_person_personname),
            encode_fn: Some(encode_field_person_personname),
            clone_fn: None,
            get_field_fn: None,
            set_field_fn: None,
            choice_variant_index_fn: None,
        },
        rasn::types::TypeMetadata {
            name: "age",
            identifier: Some("age"),
            asn_type_name: "INTEGER",
            optionality: rasn::types::FieldOptionality::Required,
            is_extensible: false,
            constraints: PERSONAGE_CONSTRAINTS,
            fields: None,
            is_recursive: false,
            is_extension: false,
            tag: None,
            enumerated_identifiers: None,
            enumerated_discriminants: None,
            decode_fn: Some(decode_field_person_personage),
            encode_fn: Some(encode_field_person_personage),
            clone_fn: None,
            get_field_fn: None,
            set_field_fn: None,
            choice_variant_index_fn: None,
        },
        rasn::types::TypeMetadata {
            name: "email",
            identifier: Some("email"),
            asn_type_name: "UTF8String",
            optionality: rasn::types::FieldOptionality::Optional,
            is_extensible: false,
            constraints: &[],
            fields: None,
            is_recursive: false,
            is_extension: false,
            tag: None,
            enumerated_identifiers: None,
            enumerated_discriminants: None,
            decode_fn: Some(decode_field_person_personemail),
            encode_fn: Some(encode_field_person_personemail),
            clone_fn: None,
            get_field_fn: None,
            set_field_fn: None,
            choice_variant_index_fn: None,
        },
    ];
    fn decode_Person(
        bytes: &[u8],
        codec: rasn::Codec,
    ) -> Result<alloc::boxed::Box<dyn core::any::Any>, rasn::error::DecodeError> {
        let value: Person = codec.decode_from_binary(bytes)?;
        Ok(alloc::boxed::Box::new(value))
    }
    fn encode_Person(
        any: &dyn core::any::Any,
        codec: rasn::Codec,
    ) -> Result<alloc::vec::Vec<u8>, rasn::error::EncodeError> {
        let value = any.downcast_ref::<Person>().ok_or_else(|| {
            rasn::error::EncodeError::from_kind(
                rasn::error::EncodeErrorKind::Custom {
                    msg: alloc::format!("Type mismatch: expected {}", stringify!(Person)),
                },
                codec,
            )
        })?;
        codec.encode_to_binary(value)
    }
    fn clone_Person(any: &dyn core::any::Any) -> alloc::boxed::Box<dyn core::any::Any> {
        let value = any
            .downcast_ref::<Person>()
            .expect("Type mismatch in clone_fn");
        alloc::boxed::Box::new(value.clone())
    }
    fn get_field_Person(
        any: &dyn core::any::Any,
        index: usize,
    ) -> Option<alloc::boxed::Box<dyn core::any::Any>> {
        let value = any.downcast_ref::<Person>()?;
        match index {
            0usize => {
                Some(alloc::boxed::Box::new(value.name.clone())
                    as alloc::boxed::Box<dyn core::any::Any>)
            }
            1usize => {
                Some(alloc::boxed::Box::new(value.age.clone())
                    as alloc::boxed::Box<dyn core::any::Any>)
            }
            2usize => Some(alloc::boxed::Box::new(value.email.clone())
                as alloc::boxed::Box<dyn core::any::Any>),
            _ => None,
        }
    }
    fn set_field_Person(
        any: &mut dyn core::any::Any,
        index: usize,
        field_value: alloc::boxed::Box<dyn core::any::Any>,
    ) -> bool {
        let Some(value) = any.downcast_mut::<Person>() else {
            return false;
        };
        match index {
            0usize => {
                if let Ok(field_val) = field_value.downcast::<Utf8String>() {
                    value.name = *field_val;
                    true
                } else {
                    false
                }
            }
            1usize => {
                if let Ok(field_val) = field_value.downcast::<u8>() {
                    value.age = *field_val;
                    true
                } else {
                    false
                }
            }
            2usize => {
                if let Ok(field_val) = field_value.downcast::<Option<Utf8String>>() {
                    value.email = *field_val;
                    true
                } else {
                    false
                }
            }
            _ => false,
        }
    }
    inventory::submit! { rasn :: types :: TypeMetadata { name : stringify ! (Person) , identifier : Some ("Person") , asn_type_name : "SEQUENCE" , optionality : rasn :: types :: FieldOptionality :: Required , is_extensible : false , constraints : & [] , fields : Some (PERSON_FIELDS) , is_recursive : false , is_extension : false , tag : None , enumerated_identifiers : None , enumerated_discriminants : None , decode_fn : Some (decode_Person) , encode_fn : Some (encode_Person) , clone_fn : Some (clone_Person) , get_field_fn : Some (get_field_Person) , set_field_fn : Some (set_field_Person) , choice_variant_index_fn : None , } }
    #[derive(AsnType, Metadata, Debug, Clone, Decode, Encode, PartialEq, Eq, Hash)]
    #[rasn(automatic_tags)]
    pub struct PersonWithDefaults {
        #[rasn(value("0..=100"), default = "person_with_defaults_age_default")]
        pub age: u8,
        #[rasn(default = "person_with_defaults_active_default")]
        pub active: bool,
        #[rasn(default = "person_with_defaults_status_default")]
        pub status: Status,
    }
    impl PersonWithDefaults {
        pub fn new(age: u8, active: bool, status: Status) -> Self {
            Self {
                age,
                active,
                status,
            }
        }
    }
    impl std::default::Default for PersonWithDefaults {
        fn default() -> Self {
            Self {
                age: person_with_defaults_age_default(),
                active: person_with_defaults_active_default(),
                status: person_with_defaults_status_default(),
            }
        }
    }
    fn person_with_defaults_age_default() -> u8 {
        42u8
    }
    fn person_with_defaults_active_default() -> bool {
        true
    }
    fn person_with_defaults_status_default() -> Status {
        Status::active
    }
    const PERSONWITHDEFAULTSAGE_CONSTRAINTS: &[rasn::types::Constraint] =
        &[rasn::types::Constraint::Value(
            rasn::types::constraints::Extensible::new(rasn::types::constraints::Value::new(
                rasn::types::constraints::Bounded::Range {
                    start: Some(0i128),
                    end: Some(100i128),
                },
            ))
            .set_extensible(false),
        )];
    const PERSONWITHDEFAULTSAGE_DEFAULT: rasn::types::DefaultValue =
        rasn::types::DefaultValue::Integer(42i128);
    fn decode_field_personwithdefaults_personwithdefaultsage(
        bytes: &[u8],
        codec: rasn::Codec,
    ) -> Result<alloc::boxed::Box<dyn core::any::Any>, rasn::error::DecodeError> {
        let value: u8 = codec.decode_from_binary(bytes)?;
        Ok(alloc::boxed::Box::new(value))
    }
    fn encode_field_personwithdefaults_personwithdefaultsage(
        any: &dyn core::any::Any,
        codec: rasn::Codec,
    ) -> Result<alloc::vec::Vec<u8>, rasn::error::EncodeError> {
        let value = any.downcast_ref::<u8>().ok_or_else(|| {
            rasn::error::EncodeError::from_kind(
                rasn::error::EncodeErrorKind::Custom {
                    msg: alloc::format!("Type mismatch: expected {}", stringify!(u8)),
                },
                codec,
            )
        })?;
        codec.encode_to_binary(value)
    }
    const PERSONWITHDEFAULTSACTIVE_DEFAULT: rasn::types::DefaultValue =
        rasn::types::DefaultValue::Boolean(true);
    fn decode_field_personwithdefaults_personwithdefaultsactive(
        bytes: &[u8],
        codec: rasn::Codec,
    ) -> Result<alloc::boxed::Box<dyn core::any::Any>, rasn::error::DecodeError> {
        let value: bool = codec.decode_from_binary(bytes)?;
        Ok(alloc::boxed::Box::new(value))
    }
    fn encode_field_personwithdefaults_personwithdefaultsactive(
        any: &dyn core::any::Any,
        codec: rasn::Codec,
    ) -> Result<alloc::vec::Vec<u8>, rasn::error::EncodeError> {
        let value = any.downcast_ref::<bool>().ok_or_else(|| {
            rasn::error::EncodeError::from_kind(
                rasn::error::EncodeErrorKind::Custom {
                    msg: alloc::format!("Type mismatch: expected {}", stringify!(bool)),
                },
                codec,
            )
        })?;
        codec.encode_to_binary(value)
    }
    const PERSONWITHDEFAULTSSTATUS_DEFAULT: rasn::types::DefaultValue =
        rasn::types::DefaultValue::Enumerated("active");
    fn decode_field_personwithdefaults_personwithdefaultsstatus(
        bytes: &[u8],
        codec: rasn::Codec,
    ) -> Result<alloc::boxed::Box<dyn core::any::Any>, rasn::error::DecodeError> {
        let value: Status = codec.decode_from_binary(bytes)?;
        Ok(alloc::boxed::Box::new(value))
    }
    fn encode_field_personwithdefaults_personwithdefaultsstatus(
        any: &dyn core::any::Any,
        codec: rasn::Codec,
    ) -> Result<alloc::vec::Vec<u8>, rasn::error::EncodeError> {
        let value = any.downcast_ref::<Status>().ok_or_else(|| {
            rasn::error::EncodeError::from_kind(
                rasn::error::EncodeErrorKind::Custom {
                    msg: alloc::format!("Type mismatch: expected {}", stringify!(Status)),
                },
                codec,
            )
        })?;
        codec.encode_to_binary(value)
    }
    const PERSONWITHDEFAULTS_FIELDS: &[rasn::types::TypeMetadata] = &[
        rasn::types::TypeMetadata {
            name: "age",
            identifier: Some("age"),
            asn_type_name: "INTEGER",
            optionality: rasn::types::FieldOptionality::Default(&PERSONWITHDEFAULTSAGE_DEFAULT),
            is_extensible: false,
            constraints: PERSONWITHDEFAULTSAGE_CONSTRAINTS,
            fields: None,
            is_recursive: false,
            is_extension: false,
            tag: None,
            enumerated_identifiers: None,
            enumerated_discriminants: None,
            decode_fn: Some(decode_field_personwithdefaults_personwithdefaultsage),
            encode_fn: Some(encode_field_personwithdefaults_personwithdefaultsage),
            clone_fn: None,
            get_field_fn: None,
            set_field_fn: None,
            choice_variant_index_fn: None,
        },
        rasn::types::TypeMetadata {
            name: "active",
            identifier: Some("active"),
            asn_type_name: "BOOLEAN",
            optionality: rasn::types::FieldOptionality::Default(&PERSONWITHDEFAULTSACTIVE_DEFAULT),
            is_extensible: false,
            constraints: &[],
            fields: None,
            is_recursive: false,
            is_extension: false,
            tag: None,
            enumerated_identifiers: None,
            enumerated_discriminants: None,
            decode_fn: Some(decode_field_personwithdefaults_personwithdefaultsactive),
            encode_fn: Some(encode_field_personwithdefaults_personwithdefaultsactive),
            clone_fn: None,
            get_field_fn: None,
            set_field_fn: None,
            choice_variant_index_fn: None,
        },
        rasn::types::TypeMetadata {
            name: "status",
            identifier: Some("status"),
            asn_type_name: "Status",
            optionality: rasn::types::FieldOptionality::Default(&PERSONWITHDEFAULTSSTATUS_DEFAULT),
            is_extensible: false,
            constraints: &[],
            fields: None,
            is_recursive: false,
            is_extension: false,
            tag: None,
            enumerated_identifiers: None,
            enumerated_discriminants: None,
            decode_fn: Some(decode_field_personwithdefaults_personwithdefaultsstatus),
            encode_fn: Some(encode_field_personwithdefaults_personwithdefaultsstatus),
            clone_fn: None,
            get_field_fn: None,
            set_field_fn: None,
            choice_variant_index_fn: None,
        },
    ];
    fn decode_PersonWithDefaults(
        bytes: &[u8],
        codec: rasn::Codec,
    ) -> Result<alloc::boxed::Box<dyn core::any::Any>, rasn::error::DecodeError> {
        let value: PersonWithDefaults = codec.decode_from_binary(bytes)?;
        Ok(alloc::boxed::Box::new(value))
    }
    fn encode_PersonWithDefaults(
        any: &dyn core::any::Any,
        codec: rasn::Codec,
    ) -> Result<alloc::vec::Vec<u8>, rasn::error::EncodeError> {
        let value = any.downcast_ref::<PersonWithDefaults>().ok_or_else(|| {
            rasn::error::EncodeError::from_kind(
                rasn::error::EncodeErrorKind::Custom {
                    msg: alloc::format!(
                        "Type mismatch: expected {}",
                        stringify!(PersonWithDefaults)
                    ),
                },
                codec,
            )
        })?;
        codec.encode_to_binary(value)
    }
    fn clone_PersonWithDefaults(any: &dyn core::any::Any) -> alloc::boxed::Box<dyn core::any::Any> {
        let value = any
            .downcast_ref::<PersonWithDefaults>()
            .expect("Type mismatch in clone_fn");
        alloc::boxed::Box::new(value.clone())
    }
    fn get_field_PersonWithDefaults(
        any: &dyn core::any::Any,
        index: usize,
    ) -> Option<alloc::boxed::Box<dyn core::any::Any>> {
        let value = any.downcast_ref::<PersonWithDefaults>()?;
        match index {
            0usize => {
                Some(alloc::boxed::Box::new(value.age.clone())
                    as alloc::boxed::Box<dyn core::any::Any>)
            }
            1usize => Some(alloc::boxed::Box::new(value.active.clone())
                as alloc::boxed::Box<dyn core::any::Any>),
            2usize => Some(alloc::boxed::Box::new(value.status.clone())
                as alloc::boxed::Box<dyn core::any::Any>),
            _ => None,
        }
    }
    fn set_field_PersonWithDefaults(
        any: &mut dyn core::any::Any,
        index: usize,
        field_value: alloc::boxed::Box<dyn core::any::Any>,
    ) -> bool {
        let Some(value) = any.downcast_mut::<PersonWithDefaults>() else {
            return false;
        };
        match index {
            0usize => {
                if let Ok(field_val) = field_value.downcast::<u8>() {
                    value.age = *field_val;
                    true
                } else {
                    false
                }
            }
            1usize => {
                if let Ok(field_val) = field_value.downcast::<bool>() {
                    value.active = *field_val;
                    true
                } else {
                    false
                }
            }
            2usize => {
                if let Ok(field_val) = field_value.downcast::<Status>() {
                    value.status = *field_val;
                    true
                } else {
                    false
                }
            }
            _ => false,
        }
    }
    inventory::submit! { rasn :: types :: TypeMetadata { name : stringify ! (PersonWithDefaults) , identifier : Some ("PersonWithDefaults") , asn_type_name : "SEQUENCE" , optionality : rasn :: types :: FieldOptionality :: Required , is_extensible : false , constraints : & [] , fields : Some (PERSONWITHDEFAULTS_FIELDS) , is_recursive : false , is_extension : false , tag : None , enumerated_identifiers : None , enumerated_discriminants : None , decode_fn : Some (decode_PersonWithDefaults) , encode_fn : Some (encode_PersonWithDefaults) , clone_fn : Some (clone_PersonWithDefaults) , get_field_fn : Some (get_field_PersonWithDefaults) , set_field_fn : Some (set_field_PersonWithDefaults) , choice_variant_index_fn : None , } }
    #[derive(AsnType, Metadata, Debug, Clone, Decode, Encode, PartialEq, Eq, Hash)]
    #[rasn(delegate)]
    pub struct Prime(pub Integer);
    const PRIME_CONTAINS_0: rasn::types::ContainingConstraint =
        rasn::types::ContainingConstraint::Containing("PRIME");
    const PRIME_CONSTRAINTS: &[rasn::types::Constraint] =
        &[rasn::types::Constraint::Containing(&PRIME_CONTAINS_0)];
    fn decode_Prime(
        bytes: &[u8],
        codec: rasn::Codec,
    ) -> Result<alloc::boxed::Box<dyn core::any::Any>, rasn::error::DecodeError> {
        let value: Prime = codec.decode_from_binary(bytes)?;
        Ok(alloc::boxed::Box::new(value))
    }
    fn encode_Prime(
        any: &dyn core::any::Any,
        codec: rasn::Codec,
    ) -> Result<alloc::vec::Vec<u8>, rasn::error::EncodeError> {
        let value = any.downcast_ref::<Prime>().ok_or_else(|| {
            rasn::error::EncodeError::from_kind(
                rasn::error::EncodeErrorKind::Custom {
                    msg: alloc::format!("Type mismatch: expected {}", stringify!(Prime)),
                },
                codec,
            )
        })?;
        codec.encode_to_binary(value)
    }
    fn clone_Prime(any: &dyn core::any::Any) -> alloc::boxed::Box<dyn core::any::Any> {
        let value = any
            .downcast_ref::<Prime>()
            .expect("Type mismatch in clone_fn");
        alloc::boxed::Box::new(value.clone())
    }
    inventory::submit! { rasn :: types :: TypeMetadata { name : stringify ! (Prime) , identifier : Some ("Prime") , asn_type_name : "INTEGER" , optionality : rasn :: types :: FieldOptionality :: Required , is_extensible : false , constraints : PRIME_CONSTRAINTS , fields : None , is_recursive : false , is_extension : false , tag : None , enumerated_identifiers : None , enumerated_discriminants : None , decode_fn : Some (decode_Prime) , encode_fn : Some (encode_Prime) , clone_fn : Some (clone_Prime) , get_field_fn : None , set_field_fn : None , choice_variant_index_fn : None , } }
    #[derive(AsnType, Metadata, Debug, Clone, Decode, Encode, PartialEq, Eq, Hash)]
    #[rasn(delegate, value("0..=100"))]
    pub struct SimpleInt(pub u8);
    const SIMPLEINT_CONSTRAINTS: &[rasn::types::Constraint] = &[rasn::types::Constraint::Value(
        rasn::types::constraints::Extensible::new(rasn::types::constraints::Value::new(
            rasn::types::constraints::Bounded::Range {
                start: Some(0i128),
                end: Some(100i128),
            },
        ))
        .set_extensible(false),
    )];
    fn decode_SimpleInt(
        bytes: &[u8],
        codec: rasn::Codec,
    ) -> Result<alloc::boxed::Box<dyn core::any::Any>, rasn::error::DecodeError> {
        let value: SimpleInt = codec.decode_from_binary(bytes)?;
        Ok(alloc::boxed::Box::new(value))
    }
    fn encode_SimpleInt(
        any: &dyn core::any::Any,
        codec: rasn::Codec,
    ) -> Result<alloc::vec::Vec<u8>, rasn::error::EncodeError> {
        let value = any.downcast_ref::<SimpleInt>().ok_or_else(|| {
            rasn::error::EncodeError::from_kind(
                rasn::error::EncodeErrorKind::Custom {
                    msg: alloc::format!("Type mismatch: expected {}", stringify!(SimpleInt)),
                },
                codec,
            )
        })?;
        codec.encode_to_binary(value)
    }
    fn clone_SimpleInt(any: &dyn core::any::Any) -> alloc::boxed::Box<dyn core::any::Any> {
        let value = any
            .downcast_ref::<SimpleInt>()
            .expect("Type mismatch in clone_fn");
        alloc::boxed::Box::new(value.clone())
    }
    inventory::submit! { rasn :: types :: TypeMetadata { name : stringify ! (SimpleInt) , identifier : Some ("SimpleInt") , asn_type_name : "INTEGER" , optionality : rasn :: types :: FieldOptionality :: Required , is_extensible : false , constraints : SIMPLEINT_CONSTRAINTS , fields : None , is_recursive : false , is_extension : false , tag : None , enumerated_identifiers : None , enumerated_discriminants : None , decode_fn : Some (decode_SimpleInt) , encode_fn : Some (encode_SimpleInt) , clone_fn : Some (clone_SimpleInt) , get_field_fn : None , set_field_fn : None , choice_variant_index_fn : None , } }
    #[doc = " User-defined constraint"]
    #[derive(AsnType, Metadata, Debug, Clone, Decode, Encode, PartialEq, Eq, Hash, Copy)]
    #[rasn(enumerated)]
    #[non_exhaustive]
    pub enum Status {
        active = 0,
        inactive = 1,
        pending = 2,
    }
    const STATUS_ENUM_DISCRIMINANTS: &[isize] = &[0isize, 1isize, 2isize];
    fn decode_Status(
        bytes: &[u8],
        codec: rasn::Codec,
    ) -> Result<alloc::boxed::Box<dyn core::any::Any>, rasn::error::DecodeError> {
        let value: Status = codec.decode_from_binary(bytes)?;
        Ok(alloc::boxed::Box::new(value))
    }
    fn encode_Status(
        any: &dyn core::any::Any,
        codec: rasn::Codec,
    ) -> Result<alloc::vec::Vec<u8>, rasn::error::EncodeError> {
        let value = any.downcast_ref::<Status>().ok_or_else(|| {
            rasn::error::EncodeError::from_kind(
                rasn::error::EncodeErrorKind::Custom {
                    msg: alloc::format!("Type mismatch: expected {}", stringify!(Status)),
                },
                codec,
            )
        })?;
        codec.encode_to_binary(value)
    }
    fn clone_Status(any: &dyn core::any::Any) -> alloc::boxed::Box<dyn core::any::Any> {
        let value = any
            .downcast_ref::<Status>()
            .expect("Type mismatch in clone_fn");
        alloc::boxed::Box::new(value.clone())
    }
    inventory::submit! { rasn :: types :: TypeMetadata { name : stringify ! (Status) , identifier : Some ("Status") , asn_type_name : "ENUMERATED" , optionality : rasn :: types :: FieldOptionality :: Required , is_extensible : true , constraints : & [] , fields : None , is_recursive : false , is_extension : false , tag : None , enumerated_identifiers : Some (< Status as rasn :: types :: Enumerated > :: IDENTIFIERS) , enumerated_discriminants : Some (STATUS_ENUM_DISCRIMINANTS) , decode_fn : Some (decode_Status) , encode_fn : Some (encode_Status) , clone_fn : Some (clone_Status) , get_field_fn : None , set_field_fn : None , choice_variant_index_fn : None , } }
    #[derive(AsnType, Metadata, Debug, Clone, Decode, Encode, PartialEq, Eq, Hash)]
    #[rasn(automatic_tags)]
    pub struct Temperature {
        pub value: Integer,
        pub unit: Utf8String,
    }
    impl Temperature {
        pub fn new(value: Integer, unit: Utf8String) -> Self {
            Self { value, unit }
        }
    }
    fn decode_field_temperature_temperaturevalue(
        bytes: &[u8],
        codec: rasn::Codec,
    ) -> Result<alloc::boxed::Box<dyn core::any::Any>, rasn::error::DecodeError> {
        let value: rasn::types::Integer = codec.decode_from_binary(bytes)?;
        Ok(alloc::boxed::Box::new(value))
    }
    fn encode_field_temperature_temperaturevalue(
        any: &dyn core::any::Any,
        codec: rasn::Codec,
    ) -> Result<alloc::vec::Vec<u8>, rasn::error::EncodeError> {
        let value = any.downcast_ref::<rasn::types::Integer>().ok_or_else(|| {
            rasn::error::EncodeError::from_kind(
                rasn::error::EncodeErrorKind::Custom {
                    msg: alloc::format!(
                        "Type mismatch: expected {}",
                        stringify!(rasn::types::Integer)
                    ),
                },
                codec,
            )
        })?;
        codec.encode_to_binary(value)
    }
    const TEMPERATUREUNIT_CONSTRAINTS: &[rasn::types::Constraint] =
        &[rasn::types::Constraint::Size(
            rasn::types::constraints::Extensible::new(rasn::types::constraints::Size::new(
                rasn::types::constraints::Bounded::Range {
                    start: Some(1usize),
                    end: Some(10usize),
                },
            ))
            .set_extensible(false),
        )];
    fn decode_field_temperature_temperatureunit(
        bytes: &[u8],
        codec: rasn::Codec,
    ) -> Result<alloc::boxed::Box<dyn core::any::Any>, rasn::error::DecodeError> {
        let value: rasn::types::Utf8String = codec.decode_from_binary(bytes)?;
        Ok(alloc::boxed::Box::new(value))
    }
    fn encode_field_temperature_temperatureunit(
        any: &dyn core::any::Any,
        codec: rasn::Codec,
    ) -> Result<alloc::vec::Vec<u8>, rasn::error::EncodeError> {
        let value = any
            .downcast_ref::<rasn::types::Utf8String>()
            .ok_or_else(|| {
                rasn::error::EncodeError::from_kind(
                    rasn::error::EncodeErrorKind::Custom {
                        msg: alloc::format!(
                            "Type mismatch: expected {}",
                            stringify!(rasn::types::Utf8String)
                        ),
                    },
                    codec,
                )
            })?;
        codec.encode_to_binary(value)
    }
    const TEMPERATURE_FIELDS: &[rasn::types::TypeMetadata] = &[
        rasn::types::TypeMetadata {
            name: "value",
            identifier: Some("value"),
            asn_type_name: "INTEGER",
            optionality: rasn::types::FieldOptionality::Required,
            is_extensible: false,
            constraints: &[],
            fields: None,
            is_recursive: false,
            is_extension: false,
            tag: None,
            enumerated_identifiers: None,
            enumerated_discriminants: None,
            decode_fn: Some(decode_field_temperature_temperaturevalue),
            encode_fn: Some(encode_field_temperature_temperaturevalue),
            clone_fn: None,
            get_field_fn: None,
            set_field_fn: None,
            choice_variant_index_fn: None,
        },
        rasn::types::TypeMetadata {
            name: "unit",
            identifier: Some("unit"),
            asn_type_name: "UTF8String",
            optionality: rasn::types::FieldOptionality::Required,
            is_extensible: false,
            constraints: TEMPERATUREUNIT_CONSTRAINTS,
            fields: None,
            is_recursive: false,
            is_extension: false,
            tag: None,
            enumerated_identifiers: None,
            enumerated_discriminants: None,
            decode_fn: Some(decode_field_temperature_temperatureunit),
            encode_fn: Some(encode_field_temperature_temperatureunit),
            clone_fn: None,
            get_field_fn: None,
            set_field_fn: None,
            choice_variant_index_fn: None,
        },
    ];
    fn decode_Temperature(
        bytes: &[u8],
        codec: rasn::Codec,
    ) -> Result<alloc::boxed::Box<dyn core::any::Any>, rasn::error::DecodeError> {
        let value: Temperature = codec.decode_from_binary(bytes)?;
        Ok(alloc::boxed::Box::new(value))
    }
    fn encode_Temperature(
        any: &dyn core::any::Any,
        codec: rasn::Codec,
    ) -> Result<alloc::vec::Vec<u8>, rasn::error::EncodeError> {
        let value = any.downcast_ref::<Temperature>().ok_or_else(|| {
            rasn::error::EncodeError::from_kind(
                rasn::error::EncodeErrorKind::Custom {
                    msg: alloc::format!("Type mismatch: expected {}", stringify!(Temperature)),
                },
                codec,
            )
        })?;
        codec.encode_to_binary(value)
    }
    fn clone_Temperature(any: &dyn core::any::Any) -> alloc::boxed::Box<dyn core::any::Any> {
        let value = any
            .downcast_ref::<Temperature>()
            .expect("Type mismatch in clone_fn");
        alloc::boxed::Box::new(value.clone())
    }
    fn get_field_Temperature(
        any: &dyn core::any::Any,
        index: usize,
    ) -> Option<alloc::boxed::Box<dyn core::any::Any>> {
        let value = any.downcast_ref::<Temperature>()?;
        match index {
            0usize => Some(alloc::boxed::Box::new(value.value.clone())
                as alloc::boxed::Box<dyn core::any::Any>),
            1usize => {
                Some(alloc::boxed::Box::new(value.unit.clone())
                    as alloc::boxed::Box<dyn core::any::Any>)
            }
            _ => None,
        }
    }
    fn set_field_Temperature(
        any: &mut dyn core::any::Any,
        index: usize,
        field_value: alloc::boxed::Box<dyn core::any::Any>,
    ) -> bool {
        let Some(value) = any.downcast_mut::<Temperature>() else {
            return false;
        };
        match index {
            0usize => {
                if let Ok(field_val) = field_value.downcast::<Integer>() {
                    value.value = *field_val;
                    true
                } else {
                    false
                }
            }
            1usize => {
                if let Ok(field_val) = field_value.downcast::<Utf8String>() {
                    value.unit = *field_val;
                    true
                } else {
                    false
                }
            }
            _ => false,
        }
    }
    inventory::submit! { rasn :: types :: TypeMetadata { name : stringify ! (Temperature) , identifier : Some ("Temperature") , asn_type_name : "SEQUENCE" , optionality : rasn :: types :: FieldOptionality :: Required , is_extensible : false , constraints : & [] , fields : Some (TEMPERATURE_FIELDS) , is_recursive : false , is_extension : false , tag : None , enumerated_identifiers : None , enumerated_discriminants : None , decode_fn : Some (decode_Temperature) , encode_fn : Some (encode_Temperature) , clone_fn : Some (clone_Temperature) , get_field_fn : Some (get_field_Temperature) , set_field_fn : Some (set_field_Temperature) , choice_variant_index_fn : None , } }
}
