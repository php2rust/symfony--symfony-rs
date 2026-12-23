//! Port of Symfony\Component\Form\Extension\Core\Type\BaseType.php: the
//! logic `FormType` and `ButtonType` share. It is not a type of its own,
//! so its methods are functions the two types call.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Extension/Core/Type/BaseType.php

use php_value::{Key, PhpArray, PhpString, Value};
use symfony_options_resolver::OptionsResolver;

use super::{array_option, option, resolver_error};
use crate::exception::{Class, Error};
use crate::form_builder_interface::FormBuilderInterface;
use crate::form_interface::FormRef;
use crate::form_view::{FormViewRef, own_view_object};
use crate::php;

/// `TranslatableInterface::class`.
pub(crate) const TRANSLATABLE_INTERFACE: &str =
    "Symfony\\Contracts\\Translation\\TranslatableInterface";

/// `AbstractRendererEngine::CACHE_KEY_VAR`.
pub const CACHE_KEY_VAR: &str = "cache_key";

/// `(string) $value` for the `sprintf('%s')` of a variable.
fn string(value: &Value) -> Result<String, Error> {
    Ok(php::string_cast(value)?.to_string_lossy().into_owned())
}

/// `BaseType::buildForm()`.
///
/// # Errors
///
/// What the builder's setters throw.
pub fn build_form(builder: &dyn FormBuilderInterface, options: &PhpArray) -> Result<(), Error> {
    builder.set_disabled(option(options, "disabled").is_truthy())?;
    builder.set_auto_initialize(option(options, "auto_initialize").is_truthy())?;
    Ok(())
}

/// `BaseType::buildView()`.
///
/// # Errors
///
/// `LogicException` for a `form_attr` root form without a name; what
/// reading the form throws.
#[expect(
    clippy::too_many_lines,
    reason = "one upstream method, kept in one piece"
)]
pub fn build_view(view: &FormViewRef, form: &FormRef, options: &PhpArray) -> Result<(), Error> {
    let name = form.get_name();
    let block_name_option = option(options, "block_name");
    let block_name = if block_name_option.is_truthy() {
        string(&block_name_option)?
    } else {
        name.clone()
    };
    let mut translation_domain = option(options, "translation_domain");
    let mut label_translation_parameters = array_option(options, "label_translation_parameters");
    let mut attr_translation_parameters = array_option(options, "attr_translation_parameters");
    let mut label_format = option(options, "label_format");
    let mut attr = array_option(options, "attr");

    let id;
    let full_name;
    let unique_block_prefix;
    if let Some(parent) = view.parent() {
        let parent_full_name = string(&parent.var("full_name"))?;
        if parent_full_name.is_empty() {
            id = name.clone();
            full_name = name.clone();
            unique_block_prefix = format!("_{block_name}");
        } else {
            id = format!("{}_{name}", string(&parent.var("id"))?);
            full_name = format!("{parent_full_name}[{name}]");
            unique_block_prefix = format!(
                "{}_{block_name}",
                string(&parent.var("unique_block_prefix"))?
            );
        }

        if matches!(translation_domain, Value::Null) {
            translation_domain = parent.var("translation_domain");
        }

        if !php::instance_of(&option(options, "label"), TRANSLATABLE_INTERFACE) {
            label_translation_parameters = php::array_merge(&[
                &array_of(&parent.var("label_translation_parameters")),
                &label_translation_parameters,
            ]);
        }

        attr_translation_parameters = php::array_merge(&[
            &array_of(&parent.var("attr_translation_parameters")),
            &attr_translation_parameters,
        ]);

        if !label_format.is_truthy() {
            label_format = parent.var("label_format");
        }

        let root = form.get_root();
        let root_form_attr_option = root.get_config().get_option("form_attr", Value::Null);
        if option(options, "form_attr").is_truthy() || root_form_attr_option.is_truthy() {
            let form_attr = if matches!(root_form_attr_option, Value::String(_)) {
                root_form_attr_option
            } else {
                Value::from(root.get_name())
            };
            if !form_attr.is_truthy() {
                return Err(Error::new(
                    Class::Logic,
                    "\"form_attr\" option must be a string identifier on root form when it has no id.",
                ));
            }
            attr.insert(Key::from("form"), form_attr);
        }
    } else {
        let form_attr = option(options, "form_attr");
        let raw_id = match &form_attr {
            Value::String(id) => id.to_string_lossy().into_owned(),
            _ => name.clone(),
        };
        full_name = name.clone();
        unique_block_prefix = format!("_{block_name}");

        // Strip leading underscores and digits. These are allowed in
        // form names, but not in HTML4 ID attributes.
        // https://www.w3.org/TR/html401/struct/global#adef-id
        id = raw_id
            .trim_start_matches(|c: char| c == '_' || c.is_ascii_digit())
            .to_owned();
    }

    let config = form.get_config();
    let type_ = config.get_type()?;
    let mut block_prefixes = Vec::new();
    let mut current = Some(type_.clone());
    while let Some(resolved) = current {
        block_prefixes.insert(0, Value::from(resolved.get_block_prefix()));
        current = resolved.get_parent();
    }
    let block_prefix = option(options, "block_prefix");
    if !matches!(block_prefix, Value::Null) {
        block_prefixes.push(block_prefix);
    }
    block_prefixes.push(Value::from(unique_block_prefix.as_str()));

    let mut vars = PhpArray::new();
    let mut set = |name: &str, value: Value| vars.insert(Key::from(name), value);
    set("form", own_view_object(view));
    set("id", Value::from(id));
    set("name", Value::from(name));
    set("full_name", Value::from(full_name));
    set("disabled", Value::Bool(form.is_disabled()));
    set("label", option(options, "label"));
    set("label_format", label_format);
    set("label_html", option(options, "label_html"));
    set("multipart", Value::Bool(false));
    set("attr", Value::Array(attr));
    set(
        "block_prefixes",
        Value::Array(PhpArray::list(block_prefixes)),
    );
    set(
        "unique_block_prefix",
        Value::from(unique_block_prefix.as_str()),
    );
    set("row_attr", option(options, "row_attr"));
    set("translation_domain", translation_domain);
    set(
        "label_translation_parameters",
        Value::Array(label_translation_parameters),
    );
    set(
        "attr_translation_parameters",
        Value::Array(attr_translation_parameters),
    );
    set("priority", option(options, "priority"));
    // Using the block name here speeds up performance in collection
    // forms, where each entry has the same full block name.
    // Including the type is important too, because if rows of a
    // collection form have different types (dynamically), they should
    // be rendered differently.
    // https://github.com/symfony/symfony/issues/5038
    set(
        CACHE_KEY_VAR,
        Value::from(PhpString::from(format!(
            "{unique_block_prefix}_{}",
            type_.get_block_prefix()
        ))),
    );
    view.with_vars(|current| *current = php::array_replace(current, &[&vars]));
    Ok(())
}

/// An array variable, or `[]`.
fn array_of(value: &Value) -> PhpArray {
    match value {
        Value::Array(array) => array.clone(),
        _ => PhpArray::new(),
    }
}

/// `BaseType::configureOptions()`.
///
/// # Errors
///
/// What the resolver throws.
pub fn configure_options(resolver: &OptionsResolver) -> Result<(), Error> {
    (|| {
        resolver.set_defaults([
            ("block_name", Value::Null),
            ("block_prefix", Value::Null),
            ("disabled", Value::Bool(false)),
            ("label", Value::Null),
            ("label_format", Value::Null),
            ("row_attr", Value::Array(PhpArray::new())),
            ("label_html", Value::Bool(false)),
            (
                "label_translation_parameters",
                Value::Array(PhpArray::new()),
            ),
            ("attr_translation_parameters", Value::Array(PhpArray::new())),
            ("attr", Value::Array(PhpArray::new())),
            ("translation_domain", Value::Null),
            ("auto_initialize", Value::Bool(true)),
            ("priority", Value::Int(0)),
            ("form_attr", Value::Bool(false)),
        ])?;

        resolver.set_allowed_types("block_prefix", ["null", "string"])?;
        resolver.set_allowed_types("attr", "array")?;
        resolver.set_allowed_types("row_attr", "array")?;
        resolver.set_allowed_types("label_html", "bool")?;
        resolver.set_allowed_types("priority", "int")?;
        resolver.set_allowed_types("form_attr", ["bool", "string"])?;

        resolver.set_info(
            "priority",
            "The form rendering priority (higher priorities will be rendered first)",
        )?;
        Ok(())
    })()
    .map_err(|e| resolver_error(&e))
}
