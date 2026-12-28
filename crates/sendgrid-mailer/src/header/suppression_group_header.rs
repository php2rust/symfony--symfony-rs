//! Port of Symfony\Component\Mailer\Bridge\Sendgrid\Header\SuppressionGroupHeader.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/sendgrid-mailer Header/SuppressionGroupHeader.php

use php2rs_compatibility_tools::value::{PhpArray, Value, json, ops};
use symfony_mime::Result;
use symfony_mime::header::{Header, UnstructuredHeader};

/// `final class SuppressionGroupHeader extends UnstructuredHeader`: an
/// [`UnstructuredHeader`] marked with this class. Its group id and the
/// groups to display are read back from its JSON value, which holds them.
#[derive(Debug, Clone, Copy)]
pub struct SuppressionGroupHeader;

impl SuppressionGroupHeader {
    /// `SuppressionGroupHeader::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Mailer\\Bridge\\Sendgrid\\Header\\SuppressionGroupHeader";

    /// `new SuppressionGroupHeader($groupId, $groupsToDisplay)`.
    ///
    /// # Errors
    ///
    /// None in practice (`X-Sendgrid-SuppressionGroup` is a valid name).
    pub fn create(group_id: i64, groups_to_display: &[i64]) -> Result<UnstructuredHeader> {
        let mut value = PhpArray::new();
        value.insert("group_id", Value::from(group_id));
        value.insert(
            "groups_to_display",
            Value::Array(PhpArray::list(
                groups_to_display.iter().copied().map(Value::from),
            )),
        );
        // json_encode(..., \JSON_THROW_ON_ERROR): integers always encode
        let encoded = json::encode(&Value::Array(value), 0, 512)
            .ok()
            .and_then(|encoded| encoded.json)
            .unwrap_or_default();
        Ok(
            UnstructuredHeader::new("X-Sendgrid-SuppressionGroup", encoded)?
                .with_subclass(Self::CLASS),
        )
    }

    /// `$header instanceof SuppressionGroupHeader`.
    #[must_use]
    pub fn is(header: &Header) -> bool {
        header.subclass() == Some(Self::CLASS)
    }

    /// The JSON value of a suppression group header.
    fn decoded(header: &Header) -> PhpArray {
        match header {
            Header::Unstructured(h) if Self::is(header) => {
                match json::decode_assoc(h.get_value(), 512, false) {
                    Ok(Value::Array(value)) => value,
                    _ => PhpArray::new(),
                }
            }
            _ => PhpArray::new(),
        }
    }

    /// `getGroupId()`; `None` for another header.
    #[must_use]
    pub fn get_group_id(header: &Header) -> Option<i64> {
        Self::decoded(header)
            .get(&"group_id".into())
            .map(ops::to_int)
    }

    /// `getGroupsToDisplay()` (empty for another header).
    #[must_use]
    pub fn get_groups_to_display(header: &Header) -> PhpArray {
        match Self::decoded(header).get(&"groups_to_display".into()) {
            Some(Value::Array(groups)) => groups.clone(),
            _ => PhpArray::new(),
        }
    }
}
