//! Port of Symfony\Component\Mime\Crypto\DkimOptions.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mime Crypto/DkimOptions.php

/// `DkimOptions`: the options of [`super::DkimSigner::sign`]; an option
/// that is not set takes the signer's default (PHP's `$options +=
/// $this->defaultOptions`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DkimOptions {
    pub algorithm: Option<String>,
    pub signature_expiration_delay: Option<i64>,
    pub body_max_length: Option<i64>,
    pub body_show_length: Option<bool>,
    pub header_canon: Option<String>,
    pub body_canon: Option<String>,
    pub headers_to_ignore: Option<Vec<String>>,
}

impl DkimOptions {
    pub const CLASS: &'static str = "Symfony\\Component\\Mime\\Crypto\\DkimOptions";

    pub fn new() -> Self {
        Self::default()
    }

    /// `toArray()`: the options that are set.
    #[must_use]
    pub fn to_array(&self) -> Self {
        self.clone()
    }

    /// `algorithm()`.
    pub fn algorithm(&mut self, algo: &str) -> &mut Self {
        self.algorithm = Some(algo.to_owned());
        self
    }

    /// `signatureExpirationDelay()`.
    pub fn signature_expiration_delay(&mut self, show: i64) -> &mut Self {
        self.signature_expiration_delay = Some(show);
        self
    }

    /// `bodyMaxLength()`.
    pub fn body_max_length(&mut self, max: i64) -> &mut Self {
        self.body_max_length = Some(max);
        self
    }

    /// `bodyShowLength()`.
    pub fn body_show_length(&mut self, show: bool) -> &mut Self {
        self.body_show_length = Some(show);
        self
    }

    /// `headerCanon()`.
    pub fn header_canon(&mut self, canon: &str) -> &mut Self {
        self.header_canon = Some(canon.to_owned());
        self
    }

    /// `bodyCanon()`.
    pub fn body_canon(&mut self, canon: &str) -> &mut Self {
        self.body_canon = Some(canon.to_owned());
        self
    }

    /// `headersToIgnore()`.
    pub fn headers_to_ignore<S: AsRef<str>>(
        &mut self,
        headers: impl IntoIterator<Item = S>,
    ) -> &mut Self {
        self.headers_to_ignore = Some(headers.into_iter().map(|h| h.as_ref().to_owned()).collect());
        self
    }

    /// `$options += $defaults`: each option not set here is taken from
    /// `defaults`.
    #[must_use]
    pub fn or(&self, defaults: &Self) -> Self {
        Self {
            algorithm: self
                .algorithm
                .clone()
                .or_else(|| defaults.algorithm.clone()),
            signature_expiration_delay: self
                .signature_expiration_delay
                .or(defaults.signature_expiration_delay),
            body_max_length: self.body_max_length.or(defaults.body_max_length),
            body_show_length: self.body_show_length.or(defaults.body_show_length),
            header_canon: self
                .header_canon
                .clone()
                .or_else(|| defaults.header_canon.clone()),
            body_canon: self
                .body_canon
                .clone()
                .or_else(|| defaults.body_canon.clone()),
            headers_to_ignore: self
                .headers_to_ignore
                .clone()
                .or_else(|| defaults.headers_to_ignore.clone()),
        }
    }
}
