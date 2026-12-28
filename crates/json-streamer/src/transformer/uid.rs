//! What the UUID and the ULID transformers share: the `uid_format`
//! option, and symfony/uid's classes in the class table (PHP autoloads
//! them), so that a property typed with a subclass (`UuidV7`) finds its
//! parent's transformer.
//!
//! Upstream: none

use php2rs_compatibility_tools::value::reflection::ClassInfo;
use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_type_info::class_table;
use symfony_uid::AbstractUid;

use super::option;
use crate::{Error, Result};

/// `FORMAT_KEY`.
pub(super) const FORMAT_KEY: &str = "uid_format";

/// The uid in the format the options name.
pub(super) fn format(uid: &dyn AbstractUid, options: &PhpArray) -> Result<Value> {
    let format = option(options, FORMAT_KEY).map_or_else(
        || "canonical".to_owned(),
        |format| {
            format
                .to_php_string()
                .map_or_else(String::new, |format| format.to_string_lossy().into_owned())
        },
    );
    Ok(Value::from(match format.as_str() {
        "canonical" => uid.to_string(),
        "base58" => uid.to_base58(),
        "base32" => uid.to_base32(),
        "rfc4122" => uid.to_rfc4122(),
        _ => {
            return Err(Error::invalid_argument(format!(
                "The \"{format}\" format is not valid."
            )));
        }
    }))
}

/// Declares symfony/uid's classes, unless the program did.
pub(crate) fn declare_classes() {
    const ABSTRACT_UID: &str = "AbstractUid";
    const TIME_BASED: &str = "TimeBasedUidInterface";
    const TIME_ORDERED: &str = "TimeOrderedUidInterface";
    let name = |class: &str| format!("Symfony\\Component\\Uid\\{class}");
    if class_table::exists(&name("Uuid")) {
        return;
    }
    let time_based: &[&str] = &[TIME_BASED];
    let time_ordered: &[&str] = &[TIME_ORDERED, TIME_BASED];
    let uuid: &[&str] = &["Uuid", ABSTRACT_UID];
    for (class, parents, interfaces) in [
        (ABSTRACT_UID, &[][..], &[][..]),
        ("Uuid", &[ABSTRACT_UID], &[]),
        ("Ulid", &[ABSTRACT_UID], time_based),
        ("NilUuid", uuid, &[]),
        ("MaxUuid", uuid, &[]),
        ("UuidV1", uuid, time_based),
        ("UuidV3", uuid, &[]),
        ("UuidV4", uuid, &[]),
        ("UuidV5", uuid, &[]),
        ("UuidV6", uuid, time_ordered),
        ("UuidV7", uuid, time_ordered),
        ("UuidV8", uuid, &[]),
    ] {
        let mut info = ClassInfo::new(&name(class));
        info.parents = parents.iter().map(|parent| name(parent)).collect();
        info.interfaces = ["JsonSerializable".to_owned(), "Stringable".to_owned()]
            .into_iter()
            .chain([name("HashableInterface")])
            .chain(interfaces.iter().map(|interface| name(interface)))
            .collect();
        class_table::declare_class(info);
    }
}
