//! Tests for ASN.1 Protocol Layer mutations

use differential_harness::encodings::asn1::protocol::mutate_protocol;
use differential_harness::encodings::asn1::structural::tlv::Tlv;
use differential_harness::encodings::asn1::ProtocolStrategy;
use libafl_bolts::rands::StdRand;
use rasn::Codec;

fn test_rand() -> StdRand {
    StdRand::with_seed(42)
}

#[test]
fn test_violate_minimal_length() {
    let input = vec![0x02, 0x05, 0x01, 0x02, 0x03, 0x04, 0x05];
    let mut rand = test_rand();
    let mutated = mutate_protocol(
        &input,
        Codec::Der,
        &mut rand,
        ProtocolStrategy::DerRequireMinimalLength,
    )
    .unwrap();

    assert_ne!(mutated[1] & 0x80, 0);
    let tlv = Tlv::parse(&mutated).unwrap();
    assert_eq!(tlv.value, vec![0x01, 0x02, 0x03, 0x04, 0x05]);
}

#[test]
fn test_use_indefinite_in_der() {
    let input = vec![0x02, 0x03, 0x01, 0x02, 0x03];
    let mut rand = test_rand();
    let mutated = mutate_protocol(
        &input,
        Codec::Der,
        &mut rand,
        ProtocolStrategy::DerRequireDefiniteLength,
    )
    .unwrap();

    assert_eq!(mutated[1], 0x80); // Indefinite
    assert_eq!(&mutated[mutated.len() - 2..], &[0x00, 0x00]); // EOC
}

#[test]
fn test_non_minimal_integer() {
    let input = vec![0x02, 0x01, 0x7F];
    let mut rand = test_rand();
    let mutated = mutate_protocol(
        &input,
        Codec::Der,
        &mut rand,
        ProtocolStrategy::DerRequireMinimalInteger,
    )
    .unwrap();

    assert!(mutated.len() > input.len());
    assert_eq!(mutated[0], 0x02);
}

#[test]
fn test_non_canonical_boolean() {
    let input = vec![0x01, 0x01, 0xFF];
    let mut rand = test_rand();
    let mutated = mutate_protocol(
        &input,
        Codec::Der,
        &mut rand,
        ProtocolStrategy::DerRequireCanonicalBoolean,
    )
    .unwrap();

    assert_ne!(mutated[2], 0xFF);
    assert_ne!(mutated[2], 0x00);
}

#[test]
fn test_non_minimal_oid() {
    let input = vec![0x06, 0x03, 0x2A, 0x03, 0x04];
    let mut rand = test_rand();
    let mutated = mutate_protocol(
        &input,
        Codec::Der,
        &mut rand,
        ProtocolStrategy::DerRequireShortestOid,
    )
    .unwrap();

    assert!(mutated.len() > input.len());
}
