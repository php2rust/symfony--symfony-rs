//! Port of Symfony\Component\Routing\Requirement\Requirement.php: a
//! collection of universal regular-expression constants to use as route
//! parameter requirements.
//!
//! Upstream declares them on an enum without cases; here they are the
//! associated constants of an enum without variants, so it cannot be
//! made either.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/routing Requirement/Requirement.php

/// `Requirement`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Requirement {}

impl Requirement {
    /// symfony/string `AsciiSlugger` default implementation.
    pub const ASCII_SLUG: &'static str = "[A-Za-z0-9]+(?:-[A-Za-z0-9]+)*";
    pub const CATCH_ALL: &'static str = ".+";
    /// YYYY-MM-DD.
    pub const DATE_YMD: &'static str =
        "[0-9]{4}-(?:0[1-9]|1[012])-(?:0[1-9]|[12][0-9]|(?<!02-)3[01])";
    pub const DIGITS: &'static str = "[0-9]+";
    pub const MONGODB_ID: &'static str = "[0-9a-f]{24}";
    pub const POSITIVE_INT: &'static str = "[1-9][0-9]*";
    pub const UID_BASE32: &'static str = "[0-9A-HJKMNP-TV-Z]{26}";
    pub const UID_BASE58: &'static str = "[1-9A-HJ-NP-Za-km-z]{22}";
    pub const UID_RFC4122: &'static str = "[0-9a-f]{8}(?:-[0-9a-f]{4}){3}-[0-9a-f]{12}";
    pub const UID_RFC9562: &'static str = Self::UID_RFC4122;
    pub const ULID: &'static str = "[0-7][0-9A-HJKMNP-TV-Z]{25}";
    pub const UUID: &'static str =
        "[0-9a-f]{8}-[0-9a-f]{4}-[13-8][0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}";
    pub const UUID_V1: &'static str =
        "[0-9a-f]{8}-[0-9a-f]{4}-1[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}";
    pub const UUID_V3: &'static str =
        "[0-9a-f]{8}-[0-9a-f]{4}-3[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}";
    pub const UUID_V4: &'static str =
        "[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}";
    pub const UUID_V5: &'static str =
        "[0-9a-f]{8}-[0-9a-f]{4}-5[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}";
    pub const UUID_V6: &'static str =
        "[0-9a-f]{8}-[0-9a-f]{4}-6[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}";
    pub const UUID_V7: &'static str =
        "[0-9a-f]{8}-[0-9a-f]{4}-7[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}";
    pub const UUID_V8: &'static str =
        "[0-9a-f]{8}-[0-9a-f]{4}-8[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}";
}
