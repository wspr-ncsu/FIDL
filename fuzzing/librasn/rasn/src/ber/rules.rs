/// Encoding rules for BER family codecs (BER, CER, DER).
///
/// These rules determine various encoding constraints such as whether
/// constructed strings are allowed, indefinite length encoding is permitted,
/// and maximum string segment lengths.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum EncodingRules {
    /// Basic Encoding Rules - the most flexible encoding.
    Ber,
    /// Canonical Encoding Rules - adds constraints for canonical representation.
    Cer,
    /// Distinguished Encoding Rules - strictest encoding for unique representation.
    Der,
}

impl EncodingRules {
    /// Returns true if using Basic Encoding Rules (BER).
    pub fn is_ber(self) -> bool {
        matches!(self, Self::Ber)
    }

    /// Returns true if using Canonical Encoding Rules (CER).
    pub fn is_cer(self) -> bool {
        matches!(self, Self::Cer)
    }

    /// Returns true if using Distinguished Encoding Rules (DER).
    pub fn is_der(self) -> bool {
        matches!(self, Self::Der)
    }

    /// Returns true if constructed (segmented) string encoding is allowed.
    ///
    /// BER and CER allow strings to be split into multiple segments,
    /// while DER requires primitive encoding only.
    pub fn allows_constructed_strings(self) -> bool {
        matches!(self, Self::Ber | Self::Cer)
    }

    /// Returns true if indefinite length encoding is allowed.
    ///
    /// BER and CER allow indefinite length encoding (terminated by end-of-contents),
    /// while DER requires definite length encoding.
    pub fn allows_indefinite(self) -> bool {
        matches!(self, Self::Ber | Self::Cer)
    }

    /// Returns the maximum length of a single string segment.
    ///
    /// CER limits segments to 1000 octets, while BER and DER have no limit.
    pub fn max_string_length(self) -> usize {
        match self {
            Self::Cer => 1000,
            _ => usize::MAX,
        }
    }
}
