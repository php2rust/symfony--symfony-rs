//! `Currencies`: the currencies, their names, symbols, digits and where
//! they are used.
//!
//! Upstream: symfony/intl Currencies.php

use php2rs_compatibility_tools::date::{DateTimeImmutable, DateTimeZone};
use php2rs_compatibility_tools::value::{Key, PhpArray, Value};

use crate::Error;
use crate::intl::Intl;
use crate::resource_bundle::{
    array_entry, asort, entry, int_entry, key, position, read_entry, read_name, read_names, string,
    strings,
};

/// `Currencies`.
#[derive(Debug)]
pub struct Currencies;

const INDEX_FRACTION_DIGITS: &str = "0";
const INDEX_ROUNDING_INCREMENT: &str = "1";
const INDEX_CASH_FRACTION_DIGITS: &str = "2";
const INDEX_CASH_ROUNDING_INCREMENT: &str = "3";

fn path() -> String {
    format!("{}/{}", Intl::get_data_directory(), Intl::CURRENCY_DIR)
}

/// The currency's meta value, else `DEFAULT`'s.
fn meta_int(currency: &str, index: &str) -> Result<i64, Error> {
    match int_entry(&path(), &["Meta", currency, index], Some("meta")) {
        Err(e) if e.is_missing_resource() => {
            int_entry(&path(), &["Meta", "DEFAULT", index], Some("meta"))
        }
        result => result,
    }
}

/// The filters of `forCountry()` and `isValidIn*()`: `None` is PHP's
/// `null` (either way), and `date` defaults to today in UTC.
#[derive(Debug, Clone)]
pub struct Validity<'a> {
    pub legal_tender: Option<bool>,
    pub active: Option<bool>,
    pub date: Option<&'a DateTimeImmutable>,
    pub include_undated: bool,
}

impl Default for Validity<'_> {
    /// `$legalTender = true, $active = true, $date = today,
    /// $includeUndated = true`.
    fn default() -> Self {
        Self {
            legal_tender: Some(true),
            active: Some(true),
            date: None,
            include_undated: true,
        }
    }
}

impl Validity<'_> {
    fn date(&self) -> Result<DateTimeImmutable, Error> {
        match self.date {
            Some(date) => Ok(date.clone()),
            None => Ok(DateTimeImmutable::new(
                "today",
                Some(&DateTimeZone::new("Etc/UTC")?),
            )?),
        }
    }

    /// Whether a currency's metadata passes the filters: `Some(true)`
    /// keeps it, `Some(false)` skips it, `None` keeps it without a date
    /// check.
    fn keeps(&self, metadata: &Value, date: &DateTimeImmutable) -> Result<bool, Error> {
        if let Some(legal_tender) = self.legal_tender
            && legal_tender != is_legal_tender(metadata)
        {
            return Ok(false);
        }
        let Some(active) = self.active else {
            return Ok(true);
        };
        Ok(is_date_active(metadata, date, self.include_undated)? == active)
    }
}

fn field<'a>(metadata: &'a Value, name: &str) -> Option<&'a Value> {
    match metadata {
        Value::Array(a) => a.get(&key(name)),
        _ => None,
    }
}

/// `isLegalTender($currencyMetadata)`.
fn is_legal_tender(metadata: &Value) -> bool {
    !matches!(field(metadata, "tender"), Some(Value::Bool(false)))
}

/// `isDateActive($currencyMetadata, $date, $includeUndated)`.
fn is_date_active(
    metadata: &Value,
    date: &DateTimeImmutable,
    include_undated: bool,
) -> Result<bool, Error> {
    let (from, to) = (field(metadata, "from"), field(metadata, "to"));
    if from.is_none() && to.is_none() {
        // Note: currencies that are not legal tender don't have often
        // validity dates.
        return Ok(include_undated);
    }
    let utc = DateTimeZone::new("Etc/UTC")?;
    let parse = |value: Option<&Value>| -> Result<Option<DateTimeImmutable>, Error> {
        value
            .map(|v| {
                let text = crate::resource_bundle::text(v);
                DateTimeImmutable::create_from_format("Y-m-d\\TH:i:s", &text, Some(&utc))
                    .map_err(|e| Error::Runtime(format!("{e:?}")))
            })
            .transpose()
    };
    let (from, to) = (parse(from)?, parse(to)?);
    Ok(from.is_none_or(|from| from <= *date) && to.is_none_or(|to| to >= *date))
}

impl Currencies {
    /// `getCurrencyCodes()`.
    ///
    /// # Errors
    ///
    /// What reading the data throws.
    pub fn get_currency_codes() -> Result<Vec<String>, Error> {
        array_entry(&path(), &["Currencies"], Some("meta")).map(|a| strings(&a))
    }

    /// `exists($currency)`.
    ///
    /// # Errors
    ///
    /// What reading the data throws, but a missing resource.
    pub fn exists(currency: &str) -> Result<bool, Error> {
        match read_name(&path(), currency, None, true) {
            Ok(_) => Ok(true),
            Err(e) if e.is_missing_resource() => Ok(false),
            Err(e) => Err(e),
        }
    }

    /// `getName($currency, $displayLocale)`.
    ///
    /// # Errors
    ///
    /// `MissingResourceException` for an unknown currency.
    pub fn get_name(currency: &str, display_locale: Option<&str>) -> Result<String, Error> {
        read_name(&path(), currency, display_locale, true)
    }

    /// `getNames($displayLocale)`: code to name, sorted by name.
    ///
    /// # Errors
    ///
    /// What reading the data and the collator throw.
    pub fn get_names(display_locale: Option<&str>) -> Result<PhpArray, Error> {
        asort(&read_names(&path(), display_locale, true)?, display_locale)
    }

    /// `getSymbol($currency, $displayLocale)`.
    ///
    /// # Errors
    ///
    /// `MissingResourceException` for an unknown currency.
    pub fn get_symbol(currency: &str, display_locale: Option<&str>) -> Result<String, Error> {
        let indices = [key("Symbols"), position(&path(), currency)?];
        let symbol = string(read_entry(&path(), &indices, display_locale, true)?)?;
        // An empty symbol means that the symbol is the currency code
        Ok(if symbol.is_empty() {
            currency.to_owned()
        } else {
            symbol
        })
    }

    /// `getFractionDigits($currency)`.
    ///
    /// # Errors
    ///
    /// What reading the data throws.
    pub fn get_fraction_digits(currency: &str) -> Result<i64, Error> {
        meta_int(currency, INDEX_FRACTION_DIGITS)
    }

    /// `getRoundingIncrement($currency)`.
    ///
    /// # Errors
    ///
    /// What reading the data throws.
    pub fn get_rounding_increment(currency: &str) -> Result<i64, Error> {
        meta_int(currency, INDEX_ROUNDING_INCREMENT)
    }

    /// `getCashFractionDigits($currency)`.
    ///
    /// # Errors
    ///
    /// What reading the data throws.
    pub fn get_cash_fraction_digits(currency: &str) -> Result<i64, Error> {
        meta_int(currency, INDEX_CASH_FRACTION_DIGITS)
    }

    /// `getCashRoundingIncrement($currency)`.
    ///
    /// # Errors
    ///
    /// What reading the data throws.
    pub fn get_cash_rounding_increment(currency: &str) -> Result<i64, Error> {
        meta_int(currency, INDEX_CASH_ROUNDING_INCREMENT)
    }

    /// `getNumericCode($currency)`.
    ///
    /// # Errors
    ///
    /// `MissingResourceException` for a currency without one.
    pub fn get_numeric_code(currency: &str) -> Result<i64, Error> {
        int_entry(&path(), &["Alpha3ToNumeric", currency], Some("meta"))
    }

    /// `forNumericCode($numericCode)`: the codes of a numeric code.
    ///
    /// # Errors
    ///
    /// `MissingResourceException` for an unknown numeric code.
    pub fn for_numeric_code(numeric_code: i64) -> Result<Vec<String>, Error> {
        array_entry(
            &path(),
            &["NumericToAlpha3", &numeric_code.to_string()],
            Some("meta"),
        )
        .map(|a| strings(&a))
    }

    /// `forCountry($country, $legalTender, $active, $date,
    /// $includeUndated)`: the currencies of a country.
    ///
    /// # Errors
    ///
    /// `MissingResourceException` for an unknown country.
    pub fn for_country(country: &str, validity: &Validity<'_>) -> Result<Vec<String>, Error> {
        let date = validity.date()?;
        let mut currencies = Vec::new();
        for (currency, metadata) in array_entry(&path(), &["Map", country], Some("meta"))?.iter() {
            if validity.keeps(metadata, &date)? {
                currencies.push(String::from_utf8_lossy(&currency.bytes()).into_owned());
            }
        }
        Ok(currencies)
    }

    /// `isValidInCountry($country, $currency, ...)`.
    ///
    /// # Errors
    ///
    /// `\InvalidArgumentException` for an unknown currency.
    pub fn is_valid_in_country(
        country: &str,
        currency: &str,
        validity: &Validity<'_>,
    ) -> Result<bool, Error> {
        let date = validity.date()?;
        if !Self::exists(currency)? {
            return Err(Error::PhpInvalidArgument(format!(
                "The currency {currency} does not exist."
            )));
        }
        let metadata = match entry(&path(), &["Map", country, currency], Some("meta")) {
            Ok(metadata) => metadata,
            Err(e) if e.is_missing_resource() => return Ok(false),
            Err(e) => return Err(e),
        };
        validity.keeps(&metadata, &date)
    }

    /// `isValidInAnyCountry($currency, ...)`.
    ///
    /// # Errors
    ///
    /// `\InvalidArgumentException` for an unknown currency.
    pub fn is_valid_in_any_country(currency: &str, validity: &Validity<'_>) -> Result<bool, Error> {
        let date = validity.date()?;
        if !Self::exists(currency)? {
            return Err(Error::PhpInvalidArgument(format!(
                "The currency {currency} does not exist."
            )));
        }
        let wanted = Key::from_bytes(currency.as_bytes());
        for (_, country) in array_entry(&path(), &["Map"], Some("meta"))?.iter() {
            let Value::Array(country) = country else {
                continue;
            };
            for (code, metadata) in country.iter() {
                if *code != wanted {
                    continue;
                }
                if validity.keeps(metadata, &date)? {
                    return Ok(true);
                }
            }
        }
        Ok(false)
    }
}
