//! Port of `HtmlSanitizerBundle.php`: the HTML sanitizer services
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/html-sanitizer HtmlSanitizerBundle.php

mod html_sanitizer_config;
pub mod services;

use php2rs_compatibility_tools::value::object::EnumCase;
use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use symfony_config::Error as ConfigError;
use symfony_config::definition::builder::ExprType;
use symfony_config::definition::{ConfigurableInterface, DefinitionConfigurator};
use symfony_dependency_injection::bundle_support::{BundleFiles, config, import, tree};
use symfony_dependency_injection::extension::ConfigurableExtensionInterface;
use symfony_dependency_injection::kernel::{
    AbstractBundle, AbstractBundleSubclass, RequiredBundle, SERVICES_BUNDLE,
};
use symfony_dependency_injection::loader::configurator::ContainerConfigurator;
use symfony_dependency_injection::loader::{PhpFile, SharedContainer, lock};
use symfony_dependency_injection::{Error, ErrorKind, Reference, Result};

use self::services::{HTML_SANITIZER, HTML_SANITIZER_CONFIG, HTML_SANITIZER_INTERFACE};

/// `HtmlSanitizerBundle::class`.
pub const HTML_SANITIZER_BUNDLE: &str = "Symfony\\Component\\HtmlSanitizer\\HtmlSanitizerBundle";
const HTML_SANITIZER_ACTION: &str = "Symfony\\Component\\HtmlSanitizer\\HtmlSanitizerAction";
const ACTIONS: &[(&str, &str)] = &[("Drop", "drop"), ("Block", "block"), ("Allow", "allow")];

/// The bundle's files.
const FILES: BundleFiles = BundleFiles {
    dir: "symfony/html-sanitizer",
    class_file: "HtmlSanitizerBundle.php",
    configs: &[(
        "Resources/config/html_sanitizer.php",
        html_sanitizer_config::configure,
    )],
};

/// `class HtmlSanitizerBundle extends AbstractBundle`: the subclass's methods;
/// [`HtmlSanitizerBundle::bundle`] is `new HtmlSanitizerBundle()`.
#[derive(Debug, Clone, Copy, Default)]
pub struct HtmlSanitizerBundle;

impl HtmlSanitizerBundle {
    /// `new HtmlSanitizerBundle()`.
    pub fn bundle() -> AbstractBundle<Self> {
        AbstractBundle::new(HTML_SANITIZER_BUNDLE, Self).with_path(FILES.embed())
    }

    /// The `#[RequiredBundle]` attributes.
    pub fn required_bundles() -> Vec<RequiredBundle> {
        vec![RequiredBundle::new(SERVICES_BUNDLE, false)]
    }
}

impl ConfigurableInterface for HtmlSanitizerBundle {
    #[expect(
        clippy::too_many_lines,
        reason = "one upstream method, kept in its order"
    )]
    fn configure(
        &self,
        definition: &DefinitionConfigurator,
    ) -> std::result::Result<(), ConfigError> {
        definition
        .root_node()
    .can_be_disabled(None)?
    .children()
    .array_node("sanitizers", Some("sanitizer"))?
    .normalize_keys(false)
    .use_attribute_as_key("name", true)
    .array_prototype()?
    .children()
    .enum_node("default_action")?
    .resolves_at_compile_time(true)
    .info("Defines how the sanitizer must behave by default.")
    .values(vec!["drop".into(), "block".into(), "allow".into()])?
    .end()
    .boolean_node("allow_safe_elements")?
    .resolves_at_compile_time(true)
    .info("Allows \"safe\" elements and attributes.")
    .default_false()?
    .end()
    .boolean_node("allow_static_elements")?
    .resolves_at_compile_time(true)
    .info("Allows all static elements and attributes from the W3C Sanitizer API standard.")
    .default_false()?
    .end()
    .array_node("allow_elements", Some("allow_element"))?
    .info("Configures the elements that the sanitizer should retain from the input. The element name is the key, the value is either a list of allowed attributes for this element or \"*\" to allow the default set of attributes (https://wicg.github.io/sanitizer-api/#default-configuration).")
    .example(php_array!["i" => "*", "a" => php_array!["title"], "span" => "class"])?
    .normalize_keys(false)
    .use_attribute_as_key("name", true)
    .variable_prototype()?
    .before_normalization()
    .if_array()
    .then(|n| Ok(tree::get(&n, "attribute").filter(|v| !v.is_null()).cloned().unwrap_or(n)))
    .end()?
    .validate()
    .if_true_with(|n| !matches!(n, Value::String(_) | Value::Array(_)))
    .then_invalid("The value must be either a string or an array of strings.")
    .end()?
    .end()
    .end()
    .array_node("block_elements", Some("block_element"))?
    .info("Configures elements as blocked. Blocked elements are elements the sanitizer should remove from the input, but retain their children.")
    .accept_and_wrap(&[ExprType::String], None)?
    .string_prototype()?
    .end()
    .end()
    .array_node("drop_elements", Some("drop_element"))?
    .info("Configures elements as dropped. Dropped elements are elements the sanitizer should remove from the input, including their children.")
    .accept_and_wrap(&[ExprType::String], None)?
    .string_prototype()?
    .end()
    .end()
    .array_node("allow_attributes", Some("allow_attribute"))?
    .info("Configures attributes as allowed. Allowed attributes are attributes the sanitizer should retain from the input.")
    .normalize_keys(false)
    .use_attribute_as_key("name", true)
    .variable_prototype()?
    .before_normalization()
    .if_array()
    .then(|n| Ok(tree::get(&n, "element").filter(|v| !v.is_null()).cloned().unwrap_or(n)))
    .end()?
    .end()
    .end()
    .array_node("drop_attributes", Some("drop_attribute"))?
    .info("Configures attributes as dropped. Dropped attributes are attributes the sanitizer should remove from the input.")
    .normalize_keys(false)
    .use_attribute_as_key("name", true)
    .variable_prototype()?
    .before_normalization()
    .if_array()
    .then(|n| Ok(tree::get(&n, "element").filter(|v| !v.is_null()).cloned().unwrap_or(n)))
    .end()?
    .end()
    .end()
    .array_node("force_attributes", Some("force_attribute"))?
    .info("Forcefully set the values of certain attributes on certain elements.")
    .normalize_keys(false)
    .use_attribute_as_key("name", true)
    .array_prototype()?
    .normalize_keys(false)
    .use_attribute_as_key("name", true)
    .string_prototype()?
    .end()
    .end()
    .end()
    .boolean_node("force_https_urls")?
    .info("Transforms URLs using the HTTP scheme to use the HTTPS scheme instead.")
    .default_false()?
    .end()
    .array_node("allowed_link_schemes", Some("allowed_link_scheme"))?
    .info("Allows only a given list of schemes to be used in links href attributes.")
    .accept_and_wrap(&[ExprType::String], None)?
    .string_prototype()?
    .end()
    .end()
    .array_node("allowed_link_hosts", Some("allowed_link_host"))?
    .info("Allows only a given list of hosts to be used in links href attributes.")
    .default_null()?
    .accept_and_wrap(&[ExprType::String], None)?
    .string_prototype()?
    .end()
    .end()
    .boolean_node("allow_relative_links")?
    .info("Allows relative URLs to be used in links href attributes.")
    .default_false()?
    .end()
    .array_node("allowed_media_schemes", Some("allowed_media_scheme"))?
    .info("Allows only a given list of schemes to be used in media source attributes (img, audio, video, ...).")
    .accept_and_wrap(&[ExprType::String], None)?
    .string_prototype()?
    .end()
    .end()
    .array_node("allowed_media_hosts", Some("allowed_media_host"))?
    .info("Allows only a given list of hosts to be used in media source attributes (img, audio, video, ...).")
    .default_null()?
    .accept_and_wrap(&[ExprType::String], None)?
    .string_prototype()?
    .end()
    .end()
    .boolean_node("allow_relative_medias")?
    .info("Allows relative URLs to be used in media source attributes (img, audio, video, ...).")
    .default_false()?
    .end()
    .array_node("with_attribute_sanitizers", Some("with_attribute_sanitizer"))?
    .resolves_at_compile_time(true)
    .info("Registers custom attribute sanitizers.")
    .accept_and_wrap(&[ExprType::String], None)?
    .string_prototype()?
    .end()
    .end()
    .array_node("without_attribute_sanitizers", Some("without_attribute_sanitizer"))?
    .resolves_at_compile_time(true)
    .info("Unregisters custom attribute sanitizers.")
    .accept_and_wrap(&[ExprType::String], None)?
    .string_prototype()?
    .end()
    .end()
    .integer_node("max_input_length")?
    .resolves_at_compile_time(true)
    .info("The maximum length allowed for the sanitized input.")
    .default_value(Value::Int(0))?
    .end()
    .end()
    .end()
    .end()
    .end();
        Ok(())
    }

    fn file_name(&self) -> Vec<u8> {
        FILES.file_name()
    }
}

impl ConfigurableExtensionInterface for HtmlSanitizerBundle {
    fn prepend_extension(
        &self,
        _configurator: &ContainerConfigurator,
        _container: &SharedContainer,
    ) -> Result<()> {
        Ok(())
    }

    #[expect(
        clippy::too_many_lines,
        reason = "one upstream method, kept in its order"
    )]
    fn load_extension(
        &self,
        config: &PhpArray,
        configurator: &ContainerConfigurator,
        container: &SharedContainer,
    ) -> Result<()> {
        if !config::truthy(config, "enabled") {
            return Ok(());
        }

        import(configurator, "Resources/config/html_sanitizer.php")?;

        let mut c = lock(container);
        for (sanitizer_name, sanitizer_config) in config::array(config, "sanitizers").iter() {
            let sanitizer_name = config::key(sanitizer_name);
            let sanitizer_config = sanitizer_config.as_array().cloned().unwrap_or_default();
            let config_id = format!("html_sanitizer.config.{sanitizer_name}");
            let def = c.register(&config_id, Some(HTML_SANITIZER_CONFIG))?;
            let call = |method: &str, arguments: PhpArray| -> Result<()> {
                def.add_method_call(method, arguments, true)?;
                Ok(())
            };

            // Base
            if config::truthy(&sanitizer_config, "default_action") {
                call(
                    "defaultAction",
                    php_array![action_from(config::get(
                        &sanitizer_config,
                        "default_action"
                    ))?],
                )?;
            }

            if config::truthy(&sanitizer_config, "allow_safe_elements") {
                call("allowSafeElements", PhpArray::new())?;
            }

            if config::truthy(&sanitizer_config, "allow_static_elements") {
                call("allowStaticElements", PhpArray::new())?;
            }

            // Configures elements
            for (element, attributes) in config::array(&sanitizer_config, "allow_elements").iter() {
                call(
                    "allowElement",
                    php_array![element.to_value(), attributes.clone()],
                )?;
            }

            for element in config::array(&sanitizer_config, "block_elements").values() {
                call("blockElement", php_array![element.clone()])?;
            }

            for element in config::array(&sanitizer_config, "drop_elements").values() {
                call("dropElement", php_array![element.clone()])?;
            }

            // Configures attributes
            for (attribute, elements) in config::array(&sanitizer_config, "allow_attributes").iter()
            {
                call(
                    "allowAttribute",
                    php_array![attribute.to_value(), elements.clone()],
                )?;
            }

            for (attribute, elements) in config::array(&sanitizer_config, "drop_attributes").iter()
            {
                call(
                    "dropAttribute",
                    php_array![attribute.to_value(), elements.clone()],
                )?;
            }

            // Force attributes
            for (element, attributes) in config::array(&sanitizer_config, "force_attributes").iter()
            {
                let attributes = attributes.as_array().cloned().unwrap_or_default();
                for (attr_name, attr_value) in attributes.iter() {
                    call(
                        "forceAttribute",
                        php_array![element.to_value(), attr_name.to_value(), attr_value.clone()],
                    )?;
                }
            }

            // Settings
            call(
                "forceHttpsUrls",
                php_array![config::get(&sanitizer_config, "force_https_urls").clone()],
            )?;
            if config::truthy(&sanitizer_config, "allowed_link_schemes") {
                call(
                    "allowLinkSchemes",
                    php_array![config::get(&sanitizer_config, "allowed_link_schemes").clone()],
                )?;
            }
            call(
                "allowLinkHosts",
                php_array![config::get(&sanitizer_config, "allowed_link_hosts").clone()],
            )?;
            call(
                "allowRelativeLinks",
                php_array![config::get(&sanitizer_config, "allow_relative_links").clone()],
            )?;
            if config::truthy(&sanitizer_config, "allowed_media_schemes") {
                call(
                    "allowMediaSchemes",
                    php_array![config::get(&sanitizer_config, "allowed_media_schemes").clone()],
                )?;
            }
            call(
                "allowMediaHosts",
                php_array![config::get(&sanitizer_config, "allowed_media_hosts").clone()],
            )?;
            call(
                "allowRelativeMedias",
                php_array![config::get(&sanitizer_config, "allow_relative_medias").clone()],
            )?;

            // Custom attribute sanitizers
            for service_name in
                config::array(&sanitizer_config, "with_attribute_sanitizers").values()
            {
                call(
                    "withAttributeSanitizer",
                    php_array![Reference::new(config::string(service_name))],
                )?;
            }

            for service_name in
                config::array(&sanitizer_config, "without_attribute_sanitizers").values()
            {
                call(
                    "withoutAttributeSanitizer",
                    php_array![Reference::new(config::string(service_name))],
                )?;
            }

            if config::truthy(&sanitizer_config, "max_input_length") {
                call(
                    "withMaxInputLength",
                    php_array![config::get(&sanitizer_config, "max_input_length").clone()],
                )?;
            }

            // Create the sanitizer and link its config
            let sanitizer_id = format!("html_sanitizer.sanitizer.{sanitizer_name}");
            c.register(&sanitizer_id, Some(HTML_SANITIZER))?
                .add_tag(
                    "html_sanitizer",
                    php_array!["sanitizer" => sanitizer_name.as_str()],
                )
                .add_argument(Reference::new(config_id.as_str()));

            if sanitizer_name != "default" {
                c.register_alias_for_argument(
                    &sanitizer_id,
                    HTML_SANITIZER_INTERFACE,
                    Some(&sanitizer_name),
                    None,
                )?;
            }
        }
        Ok(())
    }

    fn php_files(&self) -> Vec<(String, PhpFile)> {
        FILES.php_files()
    }
}

impl AbstractBundleSubclass for HtmlSanitizerBundle {}

/// `HtmlSanitizerAction::from($value)`.
fn action_from(value: &Value) -> Result<Value> {
    let text = config::string(value);
    let Some((name, backing)) = ACTIONS.iter().find(|(_, v)| *v == text) else {
        return Err(Error::new(
            ErrorKind::Other("ValueError".to_owned()),
            format!("\"{text}\" is not a valid backing value for enum {HTML_SANITIZER_ACTION}"),
        ));
    };
    Ok(Value::Object(
        EnumCase::new(HTML_SANITIZER_ACTION, *name, Some(Value::from(*backing))).object(),
    ))
}
