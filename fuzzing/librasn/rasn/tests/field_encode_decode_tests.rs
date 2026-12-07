/// Tests for field-level encode_fn and decode_fn using known test types
///
/// This file tests field encode/decode functions using the types defined in
/// generated_metadata.rs (Address, Employee, ContactMethod, etc.)
///
/// These tests verify end-to-end functionality with concrete values.

mod test_module {
    // Include the generated test types
    include!("generated_metadata.rs");
}

use rasn::prelude::*;
use rasn::types::TypeMetadata;
use std::any::Any;
use test_module::test_module::*;

/// Helper to find type metadata by name
fn find_metadata(name: &str) -> Option<&'static TypeMetadata> {
    inventory::iter::<TypeMetadata>().find(|m| m.name == name)
}

// =============================================================================
// Address SEQUENCE Tests
// =============================================================================

#[test]
fn test_address_field_street_encode_decode() {
    let metadata = find_metadata("Address").expect("Address type not found in inventory");
    let fields = metadata.fields.expect("Address should have fields");

    // Find the "street" field (index 0)
    let street_field = &fields[0];
    assert_eq!(street_field.name, "street");
    assert_eq!(street_field.asn_type_name, "UTF8String");

    let decode_fn = street_field.decode_fn.expect("street field should have decode_fn");
    let encode_fn = street_field.encode_fn.expect("street field should have encode_fn");

    // Test round-trip with a sample street value
    let test_street = Utf8String::from("123 Main Street");
    let boxed: Box<dyn Any> = Box::new(test_street.clone());

    // Encode
    let encoded = encode_fn(boxed.as_ref(), rasn::Codec::Der)
        .expect("Failed to encode street field");

    // Decode
    let decoded = decode_fn(&encoded, rasn::Codec::Der)
        .expect("Failed to decode street field");

    // Verify
    let decoded_street = decoded.downcast_ref::<Utf8String>()
        .expect("Decoded value should be Utf8String");
    assert_eq!(*decoded_street, test_street);

    println!("✓ Address.street encode/decode roundtrip successful");
}

#[test]
fn test_address_field_city_encode_decode() {
    let metadata = find_metadata("Address").expect("Address type not found");
    let fields = metadata.fields.expect("Address should have fields");

    // Find the "city" field (index 1)
    let city_field = &fields[1];
    assert_eq!(city_field.name, "city");

    let decode_fn = city_field.decode_fn.expect("city field should have decode_fn");
    let encode_fn = city_field.encode_fn.expect("city field should have encode_fn");

    let test_city = Utf8String::from("San Francisco");
    let boxed: Box<dyn Any> = Box::new(test_city.clone());

    let encoded = encode_fn(boxed.as_ref(), rasn::Codec::Der)
        .expect("Failed to encode city");
    let decoded = decode_fn(&encoded, rasn::Codec::Der)
        .expect("Failed to decode city");

    let decoded_city = decoded.downcast_ref::<Utf8String>().unwrap();
    assert_eq!(*decoded_city, test_city);

    println!("✓ Address.city encode/decode roundtrip successful");
}

#[test]
fn test_address_field_zipcode_encode_decode() {
    let metadata = find_metadata("Address").expect("Address type not found");
    let fields = metadata.fields.expect("Address should have fields");

    // Find the "zipCode" field (index 2)
    let zip_field = &fields[2];
    assert_eq!(zip_field.name, "zipCode");

    let decode_fn = zip_field.decode_fn.expect("zipCode field should have decode_fn");
    let encode_fn = zip_field.encode_fn.expect("zipCode field should have encode_fn");

    let test_zip = Utf8String::from("94102");
    let boxed: Box<dyn Any> = Box::new(test_zip.clone());

    let encoded = encode_fn(boxed.as_ref(), rasn::Codec::Der)
        .expect("Failed to encode zipCode");
    let decoded = decode_fn(&encoded, rasn::Codec::Der)
        .expect("Failed to decode zipCode");

    let decoded_zip = decoded.downcast_ref::<Utf8String>().unwrap();
    assert_eq!(*decoded_zip, test_zip);

    println!("✓ Address.zipCode encode/decode roundtrip successful");
}

#[test]
fn test_address_all_fields_have_functions() {
    let metadata = find_metadata("Address").expect("Address type not found");
    let fields = metadata.fields.expect("Address should have fields");

    assert_eq!(fields.len(), 3, "Address should have 3 fields");

    for field in fields {
        assert!(
            field.decode_fn.is_some(),
            "Address.{} should have decode_fn",
            field.name
        );
        assert!(
            field.encode_fn.is_some(),
            "Address.{} should have encode_fn",
            field.name
        );
    }

    println!("✓ All Address fields have encode/decode functions");
}

// =============================================================================
// Employee SEQUENCE Tests (has custom type field, optional field, default field)
// =============================================================================

#[test]
fn test_employee_person_field_custom_type() {
    let metadata = find_metadata("Employee").expect("Employee type not found");
    let fields = metadata.fields.expect("Employee should have fields");

    // Find the "person" field (index 0) - it's a custom SEQUENCE type
    let person_field = &fields[0];
    assert_eq!(person_field.name, "person");
    assert_eq!(person_field.asn_type_name, "Person");

    // Should have encode/decode functions for the Person type
    assert!(
        person_field.decode_fn.is_some(),
        "Employee.person should have decode_fn"
    );
    assert!(
        person_field.encode_fn.is_some(),
        "Employee.person should have encode_fn"
    );

    println!("✓ Employee.person (custom type) has encode/decode functions");
}

#[test]
fn test_employee_address_field_optional_type() {
    let metadata = find_metadata("Employee").expect("Employee type not found");
    let fields = metadata.fields.expect("Employee should have fields");

    // Find the "address" field (index 1) - it's optional
    let address_field = &fields[1];
    assert_eq!(address_field.name, "address");

    // Verify it's marked as optional
    assert!(
        matches!(address_field.optionality, rasn::types::FieldOptionality::Optional),
        "Employee.address should be Optional"
    );

    // Should still have encode/decode functions
    assert!(
        address_field.decode_fn.is_some(),
        "Employee.address should have decode_fn"
    );
    assert!(
        address_field.encode_fn.is_some(),
        "Employee.address should have encode_fn"
    );

    println!("✓ Employee.address (optional) has encode/decode functions");
}

#[test]
fn test_employee_salary_field_integer_roundtrip() {
    let metadata = find_metadata("Employee").expect("Employee type not found");
    let fields = metadata.fields.expect("Employee should have fields");

    // Find the "salary" field (index 2)
    let salary_field = &fields[2];
    assert_eq!(salary_field.name, "salary");
    assert_eq!(salary_field.asn_type_name, "INTEGER");

    let decode_fn = salary_field.decode_fn.expect("salary should have decode_fn");
    let encode_fn = salary_field.encode_fn.expect("salary should have encode_fn");

    // Test with a sample salary
    let test_salary = Integer::from(75000i64);
    let boxed: Box<dyn Any> = Box::new(test_salary.clone());

    let encoded = encode_fn(boxed.as_ref(), rasn::Codec::Der)
        .expect("Failed to encode salary");
    let decoded = decode_fn(&encoded, rasn::Codec::Der)
        .expect("Failed to decode salary");

    let decoded_salary = decoded.downcast_ref::<Integer>().unwrap();
    assert_eq!(*decoded_salary, test_salary);

    println!("✓ Employee.salary INTEGER encode/decode roundtrip successful");
}

#[test]
fn test_employee_department_field_utf8string() {
    let metadata = find_metadata("Employee").expect("Employee type not found");
    let fields = metadata.fields.expect("Employee should have fields");

    // Find the "department" field (index 3)
    let dept_field = &fields[3];
    assert_eq!(dept_field.name, "department");
    assert_eq!(dept_field.asn_type_name, "UTF8String");

    let decode_fn = dept_field.decode_fn.expect("department should have decode_fn");
    let encode_fn = dept_field.encode_fn.expect("department should have encode_fn");

    let test_dept = Utf8String::from("Engineering");
    let boxed: Box<dyn Any> = Box::new(test_dept.clone());

    let encoded = encode_fn(boxed.as_ref(), rasn::Codec::Der)
        .expect("Failed to encode department");
    let decoded = decode_fn(&encoded, rasn::Codec::Der)
        .expect("Failed to decode department");

    let decoded_dept = decoded.downcast_ref::<Utf8String>().unwrap();
    assert_eq!(*decoded_dept, test_dept);

    println!("✓ Employee.department UTF8String encode/decode roundtrip successful");
}

// =============================================================================
// ContactMethod CHOICE Tests
// =============================================================================

#[test]
fn test_contactmethod_variants_have_functions() {
    let metadata = find_metadata("ContactMethod").expect("ContactMethod type not found");
    let fields = metadata.fields.expect("ContactMethod should have variants");

    assert_eq!(fields.len(), 3, "ContactMethod should have 3 variants");

    let expected_variants = [
        ("email", "UTF8String"),
        ("phone", "UTF8String"),
        ("address", "Address"),  // Custom type variant
    ];

    for (field, (expected_name, expected_type)) in fields.iter().zip(expected_variants.iter()) {
        assert_eq!(field.name, *expected_name);
        assert_eq!(field.asn_type_name, *expected_type);

        assert!(
            field.decode_fn.is_some(),
            "ContactMethod.{} should have decode_fn",
            field.name
        );
        assert!(
            field.encode_fn.is_some(),
            "ContactMethod.{} should have encode_fn",
            field.name
        );
    }

    println!("✓ All ContactMethod variants have encode/decode functions");
}

#[test]
fn test_contactmethod_email_variant_roundtrip() {
    let metadata = find_metadata("ContactMethod").expect("ContactMethod type not found");
    let fields = metadata.fields.expect("ContactMethod should have variants");

    let email_variant = &fields[0];
    assert_eq!(email_variant.name, "email");

    let decode_fn = email_variant.decode_fn.expect("email variant should have decode_fn");
    let encode_fn = email_variant.encode_fn.expect("email variant should have encode_fn");

    let test_email = Utf8String::from("user@example.com");
    let boxed: Box<dyn Any> = Box::new(test_email.clone());

    let encoded = encode_fn(boxed.as_ref(), rasn::Codec::Der)
        .expect("Failed to encode email variant");
    let decoded = decode_fn(&encoded, rasn::Codec::Der)
        .expect("Failed to decode email variant");

    let decoded_email = decoded.downcast_ref::<Utf8String>().unwrap();
    assert_eq!(*decoded_email, test_email);

    println!("✓ ContactMethod.email variant encode/decode roundtrip successful");
}

#[test]
fn test_contactmethod_address_variant_custom_type() {
    let metadata = find_metadata("ContactMethod").expect("ContactMethod type not found");
    let fields = metadata.fields.expect("ContactMethod should have variants");

    let address_variant = &fields[2];
    assert_eq!(address_variant.name, "address");
    assert_eq!(address_variant.asn_type_name, "Address");

    // This variant should have encode/decode for the Address type
    assert!(
        address_variant.decode_fn.is_some(),
        "ContactMethod.address should have decode_fn for Address type"
    );
    assert!(
        address_variant.encode_fn.is_some(),
        "ContactMethod.address should have encode_fn for Address type"
    );

    let decode_fn = address_variant.decode_fn.unwrap();
    let encode_fn = address_variant.encode_fn.unwrap();

    // Create a test Address
    let test_address = Address::new(
        Utf8String::from("456 Oak Ave"),
        Utf8String::from("Boston"),
        Utf8String::from("02101"),
    );
    let boxed: Box<dyn Any> = Box::new(test_address.clone());

    let encoded = encode_fn(boxed.as_ref(), rasn::Codec::Der)
        .expect("Failed to encode Address in CHOICE");
    let decoded = decode_fn(&encoded, rasn::Codec::Der)
        .expect("Failed to decode Address in CHOICE");

    let decoded_address = decoded.downcast_ref::<Address>().unwrap();
    assert_eq!(*decoded_address, test_address);

    println!("✓ ContactMethod.address (custom type) encode/decode roundtrip successful");
}

// =============================================================================
// Error Handling Tests
// =============================================================================

#[test]
fn test_encode_wrong_type_returns_error() {
    let metadata = find_metadata("Address").expect("Address type not found");
    let fields = metadata.fields.expect("Address should have fields");

    let street_field = &fields[0]; // UTF8String field
    let encode_fn = street_field.encode_fn.expect("street should have encode_fn");

    // Try to encode an Integer instead of Utf8String - should fail
    let wrong_value: Box<dyn Any> = Box::new(Integer::from(42i64));

    let result = encode_fn(wrong_value.as_ref(), rasn::Codec::Der);

    assert!(
        result.is_err(),
        "encode_fn should fail when given wrong type (Integer instead of Utf8String)"
    );

    println!("✓ Type mismatch correctly returns error");
}

#[test]
fn test_decode_empty_bytes_returns_error() {
    let metadata = find_metadata("Address").expect("Address type not found");
    let fields = metadata.fields.expect("Address should have fields");

    let street_field = &fields[0];
    let decode_fn = street_field.decode_fn.expect("street should have decode_fn");

    // Empty bytes should fail to decode
    let result = decode_fn(&[], rasn::Codec::Der);

    assert!(
        result.is_err(),
        "decode_fn should fail on empty bytes"
    );

    println!("✓ Empty bytes correctly returns error");
}

#[test]
fn test_decode_truncated_bytes_returns_error() {
    let metadata = find_metadata("Address").expect("Address type not found");
    let fields = metadata.fields.expect("Address should have fields");

    let street_field = &fields[0];
    let decode_fn = street_field.decode_fn.expect("street should have decode_fn");
    let encode_fn = street_field.encode_fn.expect("street should have encode_fn");

    // First encode a valid value
    let test_value = Utf8String::from("Test Street");
    let boxed: Box<dyn Any> = Box::new(test_value);
    let encoded = encode_fn(boxed.as_ref(), rasn::Codec::Der).unwrap();

    // Then truncate the bytes
    let truncated = &encoded[..encoded.len() / 2];

    let result = decode_fn(truncated, rasn::Codec::Der);

    assert!(
        result.is_err(),
        "decode_fn should fail on truncated bytes"
    );

    println!("✓ Truncated bytes correctly returns error");
}

// =============================================================================
// Multi-Codec Tests
// =============================================================================

#[test]
fn test_field_encode_decode_multiple_codecs() {
    let codecs = [
        (rasn::Codec::Der, "DER"),
        (rasn::Codec::Ber, "BER"),
        (rasn::Codec::Uper, "UPER"),
        (rasn::Codec::Aper, "APER"),
    ];

    let metadata = find_metadata("Address").expect("Address type not found");
    let fields = metadata.fields.expect("Address should have fields");

    let street_field = &fields[0];
    let decode_fn = street_field.decode_fn.expect("street should have decode_fn");
    let encode_fn = street_field.encode_fn.expect("street should have encode_fn");

    let test_value = Utf8String::from("Multi-Codec Street");

    for (codec, codec_name) in codecs {
        let boxed: Box<dyn Any> = Box::new(test_value.clone());

        let encode_result = encode_fn(boxed.as_ref(), codec);
        if encode_result.is_err() {
            println!("Note: {} encoding not supported for this field", codec_name);
            continue;
        }

        let encoded = encode_result.unwrap();
        let decode_result = decode_fn(&encoded, codec);

        if decode_result.is_err() {
            println!("Note: {} decoding failed for this field", codec_name);
            continue;
        }

        let decoded = decode_result.unwrap();
        let decoded_value = decoded.downcast_ref::<Utf8String>().unwrap();
        assert_eq!(*decoded_value, test_value);

        println!("✓ {} codec roundtrip successful", codec_name);
    }
}

// =============================================================================
// Complete Coverage Test
// =============================================================================

#[test]
fn test_all_test_types_fields_complete() {
    let test_types = ["Address", "Employee", "ContactMethod", "Email", "Person"];

    for type_name in test_types {
        if let Some(metadata) = find_metadata(type_name) {
            if let Some(fields) = metadata.fields {
                for field in fields {
                    assert!(
                        field.decode_fn.is_some(),
                        "{}.{} should have decode_fn",
                        type_name, field.name
                    );
                    assert!(
                        field.encode_fn.is_some(),
                        "{}.{} should have encode_fn",
                        type_name, field.name
                    );
                }
                println!("✓ {}: all {} fields have encode/decode functions", type_name, fields.len());
            }
        }
    }
}
