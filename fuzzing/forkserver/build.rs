use prost::Message;
use prost_types::{
    field_descriptor_proto::{Label, Type},
    DescriptorProto, FieldDescriptorProto, FileDescriptorProto, FileDescriptorSet,
};
use std::fs;
use std::path::Path;
use std::process::exit;

fn main() {
    if cfg!(windows) {
        println!("cargo:warning=No support for windows yet.");
        exit(0);
    }

    // No longer compiling coordinator.c - all functionality is now in Rust
    // The secondary processes should be compiled separately with afl-clang-fast

    // Generate test Protobuf descriptors for testing
    generate_test_descriptors();

    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=src/");
}

fn generate_test_descriptors() {
    let fixtures_dir = Path::new("tests/fixtures");
    fs::create_dir_all(fixtures_dir).expect("Failed to create fixtures directory");

    create_simple_test_descriptor(fixtures_dir);
    create_proto2_test_descriptor(fixtures_dir);
}

fn create_simple_test_descriptor(fixtures_dir: &Path) {
    // Create a simple Proto3 message:
    // syntax = "proto3";
    // package test;
    // message SimpleMessage {
    //   int32 id = 1;
    //   string name = 2;
    //   bool active = 3;
    // }

    let message_type = DescriptorProto {
        name: Some("SimpleMessage".to_string()),
        field: vec![
            FieldDescriptorProto {
                name: Some("id".to_string()),
                number: Some(1),
                label: Some(Label::Optional as i32),
                r#type: Some(Type::Int32 as i32),
                ..Default::default()
            },
            FieldDescriptorProto {
                name: Some("name".to_string()),
                number: Some(2),
                label: Some(Label::Optional as i32),
                r#type: Some(Type::String as i32),
                ..Default::default()
            },
            FieldDescriptorProto {
                name: Some("active".to_string()),
                number: Some(3),
                label: Some(Label::Optional as i32),
                r#type: Some(Type::Bool as i32),
                ..Default::default()
            },
        ],
        ..Default::default()
    };

    let file = FileDescriptorProto {
        name: Some("test/simple.proto".to_string()),
        package: Some("test".to_string()),
        message_type: vec![message_type],
        syntax: Some("proto3".to_string()),
        ..Default::default()
    };

    let descriptor_set = FileDescriptorSet { file: vec![file] };

    let mut buf = Vec::new();
    descriptor_set
        .encode(&mut buf)
        .expect("Failed to encode descriptor");

    let output_path = fixtures_dir.join("simple_message.desc");
    fs::write(&output_path, buf).expect("Failed to write descriptor file");
}

fn create_proto2_test_descriptor(fixtures_dir: &Path) {
    // Create a Proto2 message with required/optional fields:
    // syntax = "proto2";
    // package test;
    // message Proto2Message {
    //   required int32 id = 1;
    //   optional string name = 2;
    // }

    let message_type = DescriptorProto {
        name: Some("Proto2Message".to_string()),
        field: vec![
            FieldDescriptorProto {
                name: Some("id".to_string()),
                number: Some(1),
                label: Some(Label::Required as i32),
                r#type: Some(Type::Int32 as i32),
                ..Default::default()
            },
            FieldDescriptorProto {
                name: Some("name".to_string()),
                number: Some(2),
                label: Some(Label::Optional as i32),
                r#type: Some(Type::String as i32),
                ..Default::default()
            },
        ],
        ..Default::default()
    };

    let file = FileDescriptorProto {
        name: Some("test/proto2.proto".to_string()),
        package: Some("test".to_string()),
        message_type: vec![message_type],
        syntax: Some("proto2".to_string()),
        ..Default::default()
    };

    let descriptor_set = FileDescriptorSet { file: vec![file] };

    let mut buf = Vec::new();
    descriptor_set
        .encode(&mut buf)
        .expect("Failed to encode descriptor");

    let output_path = fixtures_dir.join("proto2_message.desc");
    fs::write(&output_path, buf).expect("Failed to write descriptor file");
}
