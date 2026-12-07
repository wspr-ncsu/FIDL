use differential_harness::encodings::protobuf::{ProtobufConfig, ProtobufMutationError};
use std::path::PathBuf;

#[test]
fn test_protobuf_mutator_error_handling() {
    // Test that ProtobufMutator returns proper error when descriptor file doesn't exist
    let config = ProtobufConfig {
        message_name: "TestMessage".to_string(),
        descriptor_path: PathBuf::from("/nonexistent/file.desc"),
    };

    let result = differential_harness::encodings::protobuf::ProtobufMutator::new(config);
    assert!(result.is_err());

    match result {
        Err(ProtobufMutationError::DescriptorLoadFailed(_)) => {
            // Expected error type
        }
        _ => panic!("Expected DescriptorLoadFailed error"),
    }
}

#[test]
fn test_protobuf_config_validation() {
    // Test that a valid-looking config can be created
    let config = ProtobufConfig {
        message_name: "test.TestMessage".to_string(),
        descriptor_path: PathBuf::from("test.desc"),
    };

    assert_eq!(config.message_name, "test.TestMessage");
    assert_eq!(config.descriptor_path, PathBuf::from("test.desc"));
}

#[test]
fn test_protobuf_error_display() {
    // Test that error types have proper Display implementations
    let error = ProtobufMutationError::TypeNotFound("TestMessage".to_string());
    let error_string = format!("{}", error);
    assert!(error_string.contains("TestMessage"));
    assert!(error_string.contains("Type not found"));
}

#[test]
fn test_protobuf_decode_error_display() {
    let error = ProtobufMutationError::DecodeError;
    let error_string = format!("{}", error);
    assert!(error_string.contains("Failed to decode"));
}

#[test]
fn test_protobuf_encode_error_display() {
    let error = ProtobufMutationError::EncodeError;
    let error_string = format!("{}", error);
    assert!(error_string.contains("Failed to encode"));
}

#[test]
fn test_protobuf_unsupported_proto_file() {
    // Test that loading .proto files directly returns appropriate error
    let config = ProtobufConfig {
        message_name: "TestMessage".to_string(),
        descriptor_path: PathBuf::from("tests/protobuf_test_data/test_message.proto"),
    };

    // Create the .proto file if it doesn't exist (but don't compile it)
    let result = differential_harness::encodings::protobuf::ProtobufMutator::new(config);

    // Should fail because .proto files aren't supported yet
    assert!(result.is_err());

    if let Err(ProtobufMutationError::DescriptorLoadFailed(msg)) = result {
        assert!(msg.contains(".proto files directly is not yet supported"));
        assert!(msg.contains("protoc"));
    } else {
        panic!("Expected DescriptorLoadFailed with .proto message");
    }
}
