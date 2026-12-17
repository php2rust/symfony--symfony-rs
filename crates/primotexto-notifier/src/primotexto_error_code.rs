//! Port of Symfony\Component\Notifier\Bridge\Primotexto\PrimotextoErrorCode.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/primotexto-notifier PrimotextoErrorCode.php

/// Declares the backed enum, its `tryFrom()` and its case names.
macro_rules! error_codes {
    ($($case:ident = $value:literal => $name:literal,)*) => {
        /// `enum PrimotextoErrorCode: int`.
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        pub enum PrimotextoErrorCode {
            $(
                #[doc = concat!("`PrimotextoErrorCode::", $name, "`.")]
                $case = $value,
            )*
        }

        impl PrimotextoErrorCode {
            /// `PrimotextoErrorCode::tryFrom($value)`.
            #[must_use]
            pub fn try_from(value: i64) -> Option<Self> {
                match value {
                    $($value => Some(Self::$case),)*
                    _ => None,
                }
            }

            /// The case's `name`.
            #[must_use]
            pub fn name(self) -> &'static str {
                match self {
                    $(Self::$case => $name,)*
                }
            }
        }
    };
}

error_codes! {
    NoPhoneNumberProvided = 10 => "NO_PHONE_NUMBER_PROVIDED",
    InvalidPhoneNumberSyntax = 11 => "INVALID_PHONE_NUMBER_SYNTAX",
    NumberBlacklistedUnsubscribed = 12 => "NUMBER_BLACKLISTED_UNSUBSCRIBED",
    NumberBlacklistedUserBounce = 13 => "NUMBER_BLACKLISTED_USER_BOUNCE",
    NumberBlacklistedGlobalBounce = 14 => "NUMBER_BLACKLISTED_GLOBAL_BOUNCE",
    NumberAlreadyExists = 15 => "NUMBER_ALREADY_EXISTS",
    NoMessageForThisQuery = 16 => "NO_MESSAGE_FOR_THIS_QUERY",
    TooManyFieldsSelected = 17 => "TOO_MANY_FIELDS_SELECTED",
    FileTooLarge = 18 => "FILE_TOO_LARGE",
    PhoneNumberIsFixedLine = 19 => "PHONE_NUMBER_IS_FIXED_LINE",
    InvalidCharactersInSender = 20 => "INVALID_CHARACTERS_IN_SENDER",
    SenderTooShort = 21 => "SENDER_TOO_SHORT",
    SenderTooLong = 22 => "SENDER_TOO_LONG",
    FullNumericSenderNotAllowed = 23 => "FULL_NUMERIC_SENDER_NOT_ALLOWED",
    NoMessageContentProvided = 30 => "NO_MESSAGE_CONTENT_PROVIDED",
    InvalidCharactersInMessage = 31 => "INVALID_CHARACTERS_IN_MESSAGE",
    MessageContentTooLong = 32 => "MESSAGE_CONTENT_TOO_LONG",
    InvalidCampaignName = 40 => "INVALID_CAMPAIGN_NAME",
    InvalidCampaignProgrammingTime = 41 => "INVALID_CAMPAIGN_PROGRAMMING_TIME",
    CampaignCannotBeDeleted = 42 => "CAMPAIGN_CANNOT_BE_DELETED",
    CampaignCannotBeCancelled = 43 => "CAMPAIGN_CANNOT_BE_CANCELLED",
    FreeModeCampaignLimitReached = 44 => "FREE_MODE_CAMPAIGN_LIMIT_REACHED",
    InvalidCampaignTag = 45 => "INVALID_CAMPAIGN_TAG",
    TagAlreadyExists = 46 => "TAG_ALREADY_EXISTS",
    CampaignNotFound = 47 => "CAMPAIGN_NOT_FOUND",
    InvalidCampaignSendList = 48 => "INVALID_CAMPAIGN_SEND_LIST",
    ListNotFound = 60 => "LIST_NOT_FOUND",
    InvalidDateFormat = 61 => "INVALID_DATE_FORMAT",
    InvalidScheduledDate = 62 => "INVALID_SCHEDULED_DATE",
    ApiAccessDisabled = 70 => "API_ACCESS_DISABLED",
    InsufficientCredits = 71 => "INSUFFICIENT_CREDITS",
    AuthenticationFailed = 72 => "AUTHENTICATION_FAILED",
    InvalidJson = 73 => "INVALID_JSON",
    ContactsPostLimitReached = 74 => "CONTACTS_POST_LIMIT_REACHED",
    IdentifiersColumnNotFound = 75 => "IDENTIFIERS_COLUMN_NOT_FOUND",
    QuotaExceeded = 76 => "QUOTA_EXCEEDED",
    CountryNotSupported = 90 => "COUNTRY_NOT_SUPPORTED",
    InternationalModeNeeded = 91 => "INTERNATIONAL_MODE_NEEDED",
    BlockedAccount = 92 => "BLOCKED_ACCOUNT",
    UserNotFound = 93 => "USER_NOT_FOUND",
    UserInfoNotRetrievable = 94 => "USER_INFO_NOT_RETRIEVABLE",
    UnableToCreateAccount = 95 => "UNABLE_TO_CREATE_ACCOUNT",
    AutoInvalidCampaign = 120 => "AUTO_INVALID_CAMPAIGN",
    AutoInvalidContact = 121 => "AUTO_INVALID_CONTACT",
    UnknownError = 1000 => "UNKNOWN_ERROR",
}
