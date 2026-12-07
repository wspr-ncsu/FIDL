use rasn::{Codec, Decode, Encode};

/// Configuration for ASN.1 structure-aware mutations
#[derive(Debug, Clone)]
pub struct Asn1Config {
    pub type_name: String,
    pub codec: Codec,
}

/// Error type for mutation operations
#[derive(Debug)]
pub enum MutationError {
    DecodeError,
    EncodeError,
    UnsupportedCodec,
    UnsupportedType,
    InvalidValue,
}

/// Decode bytes using specified codec to a generic type
pub fn decode_with_codec<T: Decode>(bytes: &[u8], codec: Codec) -> Result<T, MutationError> {
    match codec {
        Codec::Aper => rasn::aper::decode(bytes).map_err(|_| MutationError::DecodeError),
        Codec::Ber => rasn::ber::decode(bytes).map_err(|_| MutationError::DecodeError),
        Codec::Der => rasn::der::decode(bytes).map_err(|_| MutationError::DecodeError),
        Codec::Uper => rasn::uper::decode(bytes).map_err(|_| MutationError::DecodeError),
        Codec::Oer => rasn::oer::decode(bytes).map_err(|_| MutationError::DecodeError),
        Codec::Xer => rasn::xer::decode(bytes).map_err(|_| MutationError::DecodeError),
        Codec::Jer => {
            let json_str = std::str::from_utf8(bytes).map_err(|_| MutationError::DecodeError)?;
            rasn::jer::decode(json_str).map_err(|_| MutationError::DecodeError)
        }
        _ => Err(MutationError::UnsupportedCodec),
    }
}

/// Encode value using specified codec
pub fn encode_with_codec<T: Encode>(value: &T, codec: Codec) -> Result<Vec<u8>, MutationError> {
    match codec {
        Codec::Aper => rasn::aper::encode(value).map_err(|_| MutationError::EncodeError),
        Codec::Ber => rasn::ber::encode(value).map_err(|_| MutationError::EncodeError),
        Codec::Der => rasn::der::encode(value).map_err(|_| MutationError::EncodeError),
        Codec::Uper => rasn::uper::encode(value).map_err(|_| MutationError::EncodeError),
        Codec::Oer => rasn::oer::encode(value).map_err(|_| MutationError::EncodeError),
        Codec::Xer => rasn::xer::encode(value).map_err(|_| MutationError::EncodeError),
        Codec::Jer => rasn::jer::encode(value)
            .map(|s| s.into_bytes())
            .map_err(|_| MutationError::EncodeError),
        _ => Err(MutationError::UnsupportedCodec),
    }
}

/// Helper to parse codec from string (rasn::Codec doesn't implement FromStr)
pub fn parse_codec(s: &str) -> Result<Codec, String> {
    match s.to_lowercase().as_str() {
        "aper" => Ok(Codec::Aper),
        "ber" => Ok(Codec::Ber),
        "der" => Ok(Codec::Der),
        "uper" => Ok(Codec::Uper),
        "xer" => Ok(Codec::Xer),
        "oer" => Ok(Codec::Oer),
        "jer" => Ok(Codec::Jer),
        _ => Err(format!("Unsupported codec: {}.", s)),
    }
}

/// Validate that an ASN.1 type exists in the inventory
pub fn validate_asn1_type(type_name: &str) -> Result<(), String> {
    if !asn1_types::inventory::exists_by_identifier(type_name) {
        let available: Vec<_> = asn1_types::inventory::iter_all()
            .filter_map(|m| m.identifier)
            .take(10)
            .collect();

        Err(format!(
            "ASN.1 type '{}' not found in inventory.\nAvailable types (first 10): {:?}\nHint: Ensure generated types are compiled into the binary",
            type_name, available
        ))
    } else {
        Ok(())
    }
}
