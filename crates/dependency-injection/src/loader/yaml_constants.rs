//! The class constants and enums that `!php/const` and `!php/enum` name
//! in a YAML file, from the classes of the container: PHP's autoloader
//! finds them.
//!
//! Upstream: none

use php2rs_compatibility_tools::value::PhpObject as _;
use php2rs_compatibility_tools::value::object::EnumCase;
use symfony_yaml::Environment;

use crate::class_metadata::{ClassKind, ClassRegistry};

/// The classes of `!php/const Foo::BAR` and `!php/enum Foo` in `yaml`, as
/// PHP reads the names (without the leading backslash).
fn tagged_classes(yaml: &str) -> impl Iterator<Item = String> {
    yaml.split("!php/").skip(1).filter_map(|text| {
        let name = text
            .strip_prefix("const")
            .or_else(|| text.strip_prefix("enum"))?
            .trim_start()
            .trim_start_matches(['"', '\'', '\\']);
        let end = name
            .find(|c: char| !(c.is_alphanumeric() || c == '_' || c == '\\'))
            .unwrap_or(name.len());
        // In double quotes, the backslashes are escaped.
        Some(name[..end].replace(r"\\", r"\"))
    })
}

/// `environment` with the constants of the classes that `yaml` names and
/// `classes` declares; `None` when there are none to add.
pub(super) fn with_class_constants(
    environment: &Environment,
    yaml: &str,
    classes: &ClassRegistry,
) -> Option<Environment> {
    let mut extended: Option<Environment> = None;
    for name in tagged_classes(yaml) {
        let Some(class) = classes.class(&name) else {
            continue;
        };
        let constants = &mut extended
            .get_or_insert_with(|| environment.clone())
            .constants;
        let declared = classes.constants(&class);
        if class.kind == ClassKind::Enum && !constants.enum_exists(&name) {
            let cases = declared
                .iter()
                .filter_map(|(constant, value)| {
                    let case = value.as_object()?.downcast_ref::<EnumCase>()?;
                    // Not a constant of the enum that holds a case.
                    (case.name() == constant && case.class() == class.name).then(|| case.clone())
                })
                .collect();
            constants.define_enum(&name, cases);
        }
        for (constant, value) in declared {
            let constant = format!("{name}::{constant}");
            // The constants of the environment win: the caller gave them.
            if constants.constant(&constant).is_none() {
                constants.define(constant, value);
            }
        }
    }
    extended
}

#[cfg(test)]
mod tests {
    use php2rs_compatibility_tools::value::Value;
    use rstest::rstest;
    use symfony_yaml::{Flags, Parser};

    use super::*;
    use crate::class_metadata::ClassMetadata;

    #[rstest]
    #[case::plain("a: !php/const App\\Shop::VERSION", Value::from("1.0"))]
    #[case::leading_backslash("a: !php/const \\App\\Shop::VERSION", Value::from("1.0"))]
    #[case::quoted("a: !php/const 'App\\Shop::VERSION'", Value::from("1.0"))]
    #[case::inherited("a: !php/const App\\BigShop::VERSION", Value::from("1.0"))]
    #[case::enum_backing_value("a: !php/enum App\\Size::Big->value", Value::from("big"))]
    fn a_tag_reads_the_classes_of_the_container(#[case] yaml: &str, #[case] expected: Value) {
        let mut classes = ClassRegistry::new();
        let shop = ClassMetadata::class("App\\Shop").with_constant("VERSION", Value::from("1.0"));
        classes.add_class(shop);
        classes.add_class(ClassMetadata::class("App\\BigShop").with_parent("App\\Shop"));
        let big = EnumCase::new("App\\Size", "Big", Some(Value::from("big")));
        let mut size =
            ClassMetadata::class("App\\Size").with_constant("Big", Value::Object(big.object()));
        size.kind = ClassKind::Enum;
        classes.add_class(size);

        let environment = with_class_constants(&Environment::new(), yaml, &classes).unwrap();
        let parsed = Parser::with_environment(environment.into())
            .parse(yaml.as_bytes(), Flags::PARSE_CONSTANT)
            .unwrap();

        assert_eq!(parsed.as_array().unwrap().get(&"a".into()), Some(&expected));
    }
}
