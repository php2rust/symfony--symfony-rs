//! Port of Symfony\Component\Notifier\Bridge\Lox24\VoiceLanguage.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/lox24-notifier VoiceLanguage.php

/// `enum VoiceLanguage: string`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VoiceLanguage {
    /// `DE`.
    German,
    /// `EN`.
    English,
    /// `ES`.
    Spanish,
    /// `FR`.
    French,
    /// `IT`.
    Italian,
    /// `auto`.
    Auto,
}

impl VoiceLanguage {
    /// `VoiceLanguage::cases()`.
    pub const CASES: [Self; 6] = [
        Self::German,
        Self::English,
        Self::Spanish,
        Self::French,
        Self::Italian,
        Self::Auto,
    ];

    /// `$language->value`.
    #[must_use]
    pub const fn value(self) -> &'static str {
        match self {
            Self::German => "DE",
            Self::English => "EN",
            Self::Spanish => "ES",
            Self::French => "FR",
            Self::Italian => "IT",
            Self::Auto => "auto",
        }
    }

    /// `VoiceLanguage::tryFrom($value)`.
    #[must_use]
    pub fn try_from(value: &str) -> Option<Self> {
        Self::CASES.into_iter().find(|case| case.value() == value)
    }
}
