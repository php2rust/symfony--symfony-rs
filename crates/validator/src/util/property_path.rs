//! Port of Symfony\Component\Validator\Util\PropertyPath.php: joins
//! property paths.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/validator Util/PropertyPath.php

/// `PropertyPath::append($basePath, $subPath)`: `sub_path` after
/// `base_path`, with a dot unless it starts with `[`.
pub fn append(base_path: &str, sub_path: &str) -> String {
    if sub_path.is_empty() {
        return base_path.to_owned();
    }
    if sub_path.starts_with('[') || base_path.is_empty() {
        return format!("{base_path}{sub_path}");
    }
    format!("{base_path}.{sub_path}")
}
