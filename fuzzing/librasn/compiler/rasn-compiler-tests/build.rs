use std::env;
use std::fs;
use std::path::{Path, PathBuf};

fn main() {
    let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap());

    // Generate various ASN.1 test modules that we'll include in tests
    generate_enumerated_test(&out_dir);
    generate_integer_constraints_test(&out_dir);
    generate_string_constraints_test(&out_dir);
    generate_choice_test(&out_dir);
    generate_sequence_test(&out_dir);
    generate_optionality_test(&out_dir);
    generate_defaults_test(&out_dir);
    generate_extensibility_test(&out_dir);
    generate_nested_test(&out_dir);
    generate_sequence_of_test(&out_dir);
    generate_comprehensive_test(&out_dir);

    println!("cargo:rerun-if-changed=build.rs");
}

fn compile_asn1_to_file(asn1: &str, output_path: &Path) {
    let generated = rasn_compiler::Compiler::<rasn_compiler::prelude::RasnBackend, _>::new()
        .add_asn_literal(asn1)
        .compile_to_string()
        .expect("Failed to compile ASN.1")
        .generated;

    fs::write(output_path, generated).expect("Failed to write generated code");
}

fn generate_enumerated_test(out_dir: &Path) {
    let asn1 = r#"
TestEnumerated DEFINITIONS AUTOMATIC TAGS ::= BEGIN

Status ::= ENUMERATED {
    active(0),
    inactive(1),
    pending(2),
    suspended(3),
    ...
}

Priority ::= ENUMERATED {
    low(0),
    medium(1),
    high(2)
}

Color ::= ENUMERATED {
    red(1),
    green(2),
    blue(3)
}

END
"#;
    compile_asn1_to_file(asn1, &out_dir.join("test_enumerated.rs"));
}

fn generate_integer_constraints_test(out_dir: &Path) {
    let asn1 = r#"
TestIntegerConstraints DEFINITIONS AUTOMATIC TAGS ::= BEGIN

Age ::= INTEGER (0..150)
Port ::= INTEGER (1..65535)
Percentage ::= INTEGER (0..100)
MagicNumber ::= INTEGER (42)
PositiveInt ::= INTEGER (1..MAX)
NegativeRange ::= INTEGER (MIN..0)

END
"#;
    compile_asn1_to_file(asn1, &out_dir.join("test_integer_constraints.rs"));
}

fn generate_string_constraints_test(out_dir: &Path) {
    let asn1 = r#"
TestStringConstraints DEFINITIONS AUTOMATIC TAGS ::= BEGIN

Username ::= UTF8String (SIZE(3..32))
Email ::= UTF8String (SIZE(5..255))
FixedCode ::= UTF8String (SIZE(8))
ShortString ::= UTF8String (SIZE(1..10))

END
"#;
    compile_asn1_to_file(asn1, &out_dir.join("test_string_constraints.rs"));
}

fn generate_choice_test(out_dir: &Path) {
    let asn1 = r#"
TestChoice DEFINITIONS AUTOMATIC TAGS ::= BEGIN

SimpleChoice ::= CHOICE {
    intValue INTEGER,
    stringValue UTF8String,
    boolValue BOOLEAN
}

InnerChoice ::= CHOICE {
    num INTEGER,
    text UTF8String
}

MiddleChoice ::= CHOICE {
    inner InnerChoice,
    flag BOOLEAN
}

OuterChoice ::= CHOICE {
    middle MiddleChoice,
    direct INTEGER
}

ConstrainedChoice ::= CHOICE {
    smallInt INTEGER (0..100),
    largeInt INTEGER (1001..10000),
    shortString UTF8String (SIZE(1..10)),
    longString UTF8String (SIZE(100..1000))
}

END
"#;
    compile_asn1_to_file(asn1, &out_dir.join("test_choice.rs"));
}

fn generate_sequence_test(out_dir: &Path) {
    let asn1 = r#"
TestSequence DEFINITIONS AUTOMATIC TAGS ::= BEGIN

Address ::= SEQUENCE {
    street UTF8String (SIZE(1..100)),
    city UTF8String (SIZE(1..50)),
    zipCode UTF8String (SIZE(5..10)),
    floor INTEGER (1..100)
}

SimpleRecord ::= SEQUENCE {
    id INTEGER,
    name UTF8String,
    active BOOLEAN
}

END
"#;
    compile_asn1_to_file(asn1, &out_dir.join("test_sequence.rs"));
}

fn generate_optionality_test(out_dir: &Path) {
    let asn1 = r#"
TestOptionality DEFINITIONS AUTOMATIC TAGS ::= BEGIN

Contact ::= SEQUENCE {
    email UTF8String OPTIONAL,
    phone UTF8String OPTIONAL,
    fax UTF8String OPTIONAL
}

PersonInfo ::= SEQUENCE {
    name UTF8String,
    age INTEGER,
    email UTF8String OPTIONAL,
    phone UTF8String OPTIONAL
}

MixedRecord ::= SEQUENCE {
    required1 UTF8String,
    optional1 UTF8String OPTIONAL,
    required2 INTEGER,
    optional2 INTEGER OPTIONAL,
    required3 BOOLEAN
}

END
"#;
    compile_asn1_to_file(asn1, &out_dir.join("test_optionality.rs"));
}

fn generate_defaults_test(out_dir: &Path) {
    let asn1 = r#"
TestDefaults DEFINITIONS AUTOMATIC TAGS ::= BEGIN

IntDefaults ::= SEQUENCE {
    port INTEGER DEFAULT 8080,
    timeout INTEGER DEFAULT 30,
    retries INTEGER DEFAULT 3
}

StringDefaults ::= SEQUENCE {
    hostname UTF8String DEFAULT "localhost",
    protocol UTF8String DEFAULT "https"
}

BoolDefaults ::= SEQUENCE {
    enabled BOOLEAN DEFAULT TRUE,
    verbose BOOLEAN DEFAULT FALSE
}

MixedDefaults ::= SEQUENCE {
    maxConnections INTEGER (1..1000) DEFAULT 100,
    bufferSize INTEGER (512..65536) DEFAULT 4096,
    name UTF8String (SIZE(1..50)) DEFAULT "default"
}

AllOptionalities ::= SEQUENCE {
    required UTF8String,
    optional UTF8String OPTIONAL,
    withDefault INTEGER DEFAULT 42
}

END
"#;
    compile_asn1_to_file(asn1, &out_dir.join("test_defaults.rs"));
}

fn generate_extensibility_test(out_dir: &Path) {
    let asn1 = r#"
TestExtensibility DEFINITIONS AUTOMATIC TAGS ::= BEGIN

ExtensibleRecord ::= SEQUENCE {
    id INTEGER,
    name UTF8String,
    ...,
    version INTEGER OPTIONAL,
    timestamp UTF8String OPTIONAL
}

NonExtensibleRecord ::= SEQUENCE {
    field1 INTEGER,
    field2 UTF8String
}

ExtensibleChoice ::= CHOICE {
    opt1 INTEGER,
    opt2 UTF8String,
    ...
}

END
"#;
    compile_asn1_to_file(asn1, &out_dir.join("test_extensibility.rs"));
}

fn generate_nested_test(out_dir: &Path) {
    let asn1 = r#"
TestNested DEFINITIONS AUTOMATIC TAGS ::= BEGIN

Level3 ::= SEQUENCE {
    value INTEGER
}

Level2 ::= SEQUENCE {
    level3 Level3,
    flag BOOLEAN
}

Level1 ::= SEQUENCE {
    level2 Level2,
    name UTF8String
}

TopLevel ::= SEQUENCE {
    level1 Level1,
    id INTEGER
}

DataChoice ::= CHOICE {
    intData INTEGER,
    stringData UTF8String
}

Container ::= SEQUENCE {
    id INTEGER,
    data DataChoice,
    description UTF8String OPTIONAL
}

END
"#;
    compile_asn1_to_file(asn1, &out_dir.join("test_nested.rs"));
}

fn generate_sequence_of_test(out_dir: &Path) {
    let asn1 = r#"
TestSequenceOf DEFINITIONS AUTOMATIC TAGS ::= BEGIN

IntegerList ::= SEQUENCE (SIZE(1..100)) OF INTEGER
StringList ::= SEQUENCE (SIZE(0..50)) OF UTF8String

Ages ::= SEQUENCE OF INTEGER (0..150)
Usernames ::= SEQUENCE OF UTF8String (SIZE(3..32))

END
"#;
    compile_asn1_to_file(asn1, &out_dir.join("test_sequence_of.rs"));
}

fn generate_comprehensive_test(out_dir: &Path) {
    let asn1 = r#"
TestComprehensive DEFINITIONS AUTOMATIC TAGS ::= BEGIN

Status ::= ENUMERATED {
    active(0),
    inactive(1),
    ...
}

ContactInfo ::= SEQUENCE {
    email UTF8String (SIZE(5..255)) OPTIONAL,
    phone UTF8String (SIZE(10..15)) OPTIONAL
}

FullAddress ::= SEQUENCE {
    street UTF8String (SIZE(1..100)),
    city UTF8String (SIZE(1..50)),
    country UTF8String DEFAULT "USA"
}

PersonRecord ::= SEQUENCE {
    name UTF8String (SIZE(1..100)),
    age INTEGER (0..150),
    status Status,
    address FullAddress OPTIONAL,
    contact ContactInfo OPTIONAL,
    ...,
    memberSince UTF8String OPTIONAL
}

DataChoice ::= CHOICE {
    personData PersonRecord,
    rawData OCTET STRING
}

MainContainer ::= SEQUENCE {
    id INTEGER (1..1000000),
    data DataChoice,
    timestamp UTF8String,
    enabled BOOLEAN DEFAULT TRUE
}

END
"#;
    compile_asn1_to_file(asn1, &out_dir.join("test_comprehensive.rs"));
}
