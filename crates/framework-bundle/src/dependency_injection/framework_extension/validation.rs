//! Port of Symfony\Bundle\FrameworkBundle\DependencyInjection\FrameworkExtension.php:
//! `registerValidationConfiguration()`, `registerValidatorMapping()`,
//! `registerMappingFilesFromDir()` and `registerMappingFilesFromConfig()`.
//!
//! Upstream: symfony/framework-bundle DependencyInjection/FrameworkExtension.php

use std::sync::Arc;

use php_value::{PhpArray, Value, php_array};
use symfony_config::resource::DirectoryResource;
use symfony_dependency_injection::container_builder::{
    AttributeConfiguratorReflector, TrackContents,
};
use symfony_dependency_injection::{ContainerBuilder, Error, ErrorKind, Reference, Result};
use symfony_finder::Finder;

use super::autoconfiguration::{configurator, property};
use super::php::{array, get, string, truthy};
use super::translator::finder_error;
use super::{Ctx, EXPRESSION_LANGUAGE, FORM, FrameworkExtension, VALIDATION};

const VALIDATE_QUESTION_INPUT_LISTENER: &str =
    "Symfony\\Component\\Console\\EventListener\\ValidateQuestionInputListener";
const CONSTRAINT: &str = "Symfony\\Component\\Validator\\Constraint";
const EXTENDS_VALIDATION_FOR: &str =
    "Symfony\\Component\\Validator\\Attribute\\ExtendsValidationFor";
const PROPERTY_INFO_LOADER: &str =
    "Symfony\\Component\\Validator\\Mapping\\Loader\\PropertyInfoLoader";
const EXPRESSION_LANGUAGE_PROVIDER: &str =
    "Symfony\\Component\\Validator\\Constraints\\ExpressionLanguageProvider";

/// `self::MAPPING_FILE_PATTERN`.
pub(super) const MAPPING_FILE_PATTERN: &str = "/\\.(xml|ya?ml)$/";

/// `$fileRecorder($extension, $path)`, given the container the path is
/// escaped with.
pub(super) type FileRecorder<'a> = dyn FnMut(&ContainerBuilder, &str, &str) + 'a;

/// The mapping files found, as `$files`: `['xml' => [...], 'yml' => [...]]`.
#[derive(Default)]
pub(super) struct MappingFiles {
    pub xml: Vec<Value>,
    pub yml: Vec<Value>,
}

impl MappingFiles {
    /// `$fileRecorder($extension, $path)`: the path escaped as the
    /// parameter bag escapes it.
    fn record(&mut self, container: &ContainerBuilder, extension: &str, path: &str) {
        let path = container
            .get_parameter_bag()
            .escape_value(&Value::from(path));
        match extension {
            "xml" => self.xml.push(path),
            // 'yaml' === $extension ? 'yml' : $extension
            _ => self.yml.push(path),
        }
    }
}

impl FrameworkExtension {
    /// `registerValidationConfiguration($config, $container, $loader, $propertyInfoEnabled)`.
    #[expect(
        clippy::too_many_lines,
        reason = "one upstream method, kept in its order"
    )]
    pub(super) fn register_validation_configuration(
        &self,
        config: &Value,
        ctx: &Ctx,
        property_info_enabled: bool,
    ) -> Result<()> {
        if !self.read_config_enabled("validation", ctx, config)? {
            let mut c = ctx.c();
            c.remove_definition("console.command.validator_debug");
            c.remove_definition(".console.validate_question_input_listener");

            return Ok(());
        }
        let config = config.as_array().cloned().unwrap_or_default();

        if !ctx.classes.class_exists(VALIDATION) {
            return Err(Error::logic(
                "Validation support cannot be enabled as the Validator component is not installed. Try running \"composer require symfony/validator\".",
            ));
        }

        if !ctx.classes.class_exists(VALIDATE_QUESTION_INPUT_LISTENER) {
            ctx.c()
                .remove_definition(".console.validate_question_input_listener");
        }

        ctx.load("validator.php")?;

        let mut c = ctx.c();
        let validator_builder = c.get_definition("validator.builder")?;

        c.set_parameter(
            "validator.translation_domain",
            get(&config, "translation_domain").clone(),
        )?;

        let mut files = MappingFiles::default();
        register_validator_mapping(&mut c, ctx, &config, &mut files)?;

        if !files.xml.is_empty() {
            validator_builder.add_method_call(
                "addXmlMappings",
                php_array![PhpArray::list(files.xml)],
                false,
            )?;
        }

        if !files.yml.is_empty() {
            validator_builder.add_method_call(
                "addYamlMappings",
                php_array![PhpArray::list(files.yml)],
                false,
            )?;
        }

        let definition = c.find_definition("validator.email")?;
        definition.replace_argument(0, get(&config, "email_validation_mode").clone())?;

        let debug = c.get_parameter("kernel.debug")?.is_truthy();
        // When attributes are disabled, it means from runtime-discovery only; autoconfiguration should still happen.
        // And when runtime-discovery of attributes is enabled, we can skip compile-time autoconfiguration in debug mode.
        if !truthy(&config, "enable_attributes") || !debug {
            // The $reflector argument hints at where the attribute could be used
            c.register_attribute_for_autoconfiguration_with_reflector(
                CONSTRAINT,
                configurator(|definition, _, _| {
                    definition.add_tag("validator.attribute_metadata", PhpArray::new());
                    Ok(())
                }),
                AttributeConfiguratorReflector::Typed(vec![
                    "ReflectionClass".to_owned(),
                    "ReflectionMethod".to_owned(),
                    "ReflectionProperty".to_owned(),
                ]),
            );
        }

        let registry = ctx.classes.clone();
        c.register_attribute_for_autoconfiguration(
            EXTENDS_VALIDATION_FOR,
            configurator(move |definition, attribute, _| {
                definition
                    .add_tag(
                        "validator.attribute_metadata",
                        php_array!["for" => property(&registry, attribute, "class")?],
                    )
                    .add_tag(
                        "container.excluded",
                        php_array!["source" => "because it's a validator constraint extension"],
                    );
                Ok(())
            }),
        );

        if truthy(&config, "enable_attributes") {
            validator_builder.add_method_call("enableAttributeMapping", PhpArray::new(), false)?;
        }

        if truthy(&config, "static_method") {
            for method_name in array(&config, "static_method").values() {
                validator_builder.add_method_call(
                    "addMethodMapping",
                    php_array![method_name.clone()],
                    false,
                )?;
            }
        }

        if !debug {
            validator_builder.add_method_call(
                "setMappingCache",
                php_array![Reference::new("validator.mapping.cache.adapter")],
                false,
            )?;
        }

        if truthy(&config, "disable_translation") {
            validator_builder.add_method_call("disableTranslation", PhpArray::new(), false)?;
        }

        if truthy(&config, "property_metadata_existence_check") {
            validator_builder.add_method_call(
                "enablePropertyMetadataExistenceCheck",
                PhpArray::new(),
                false,
            )?;
        }

        c.set_parameter(
            "validator.auto_mapping",
            get(&config, "auto_mapping").clone(),
        )?;
        if !property_info_enabled || !ctx.classes.class_exists(PROPERTY_INFO_LOADER) {
            c.remove_definition("validator.property_info_loader");
        }

        let not_compromised_password = array(&config, "not_compromised_password");
        c.get_definition("validator.not_compromised_password")?
            .set_argument(2, get(&not_compromised_password, "enabled").clone())
            .set_argument(3, get(&not_compromised_password, "endpoint").clone());

        if !ctx.classes.class_exists(EXPRESSION_LANGUAGE) {
            c.remove_definition("validator.expression_language");
            c.remove_definition("validator.expression_language_provider");
        } else if !ctx.classes.class_exists(EXPRESSION_LANGUAGE_PROVIDER) {
            c.remove_definition("validator.expression_language_provider");
        }
        Ok(())
    }
}

/// `registerValidatorMapping($container, $config, $files)`.
fn register_validator_mapping(
    c: &mut ContainerBuilder,
    ctx: &Ctx,
    config: &PhpArray,
    files: &mut MappingFiles,
) -> Result<()> {
    if !ctx.classes.will_be_available(
        "symfony/form",
        FORM,
        &["symfony/framework-bundle", "symfony/validator"],
    ) {
        c.remove_definition("validator.form.attribute_metadata");
    }

    let bundles = c.get_parameter("kernel.bundles_metadata")?;
    for bundle in bundles
        .as_array()
        .map(PhpArray::values)
        .into_iter()
        .flatten()
    {
        let bundle_path = string(
            &c.get_parameter_bag()
                .unescape_value(super::php::at(bundle, "path")),
        );
        let resources = format!("{bundle_path}/Resources/config");
        let config_dir = if is_dir(&resources) {
            resources
        } else {
            format!("{bundle_path}/config")
        };

        // validation.yaml, else validation.yml
        for name in ["validation.yaml", "validation.yml"] {
            let file = format!("{config_dir}/{name}");
            if c.file_exists(&file, &TrackContents::No)? {
                files.record(c, "yml", &file);
                break;
            }
        }

        let xml = format!("{config_dir}/validation.xml");
        if c.file_exists(&xml, &TrackContents::No)? {
            files.record(c, "xml", &xml);
        }

        let dir = format!("{config_dir}/validation");
        if c.file_exists(&dir, &TrackContents::Pattern("/^$/".to_owned()))? {
            register_mapping_files_from_dir(c, &dir, &mut |c, e, p| files.record(c, e, p))?;
        }
    }

    let project_dir = string(
        &c.get_parameter_bag()
            .unescape_value(&c.get_parameter("kernel.project_dir")?),
    );
    let dir = format!("{project_dir}/config/validator");
    if c.file_exists(&dir, &TrackContents::Pattern("/^$/".to_owned()))? {
        register_mapping_files_from_dir(c, &dir, &mut |c, e, p| files.record(c, e, p))?;
    }

    register_mapping_files_from_config(c, config, &mut |c, e, p| files.record(c, e, p), false)
}

/// `is_dir($path)`.
pub(super) fn is_dir(path: &str) -> bool {
    symfony_finder::fs::is_dir(path.as_bytes())
}

/// `registerMappingFilesFromDir($dir, $fileRecorder)`.
pub(super) fn register_mapping_files_from_dir(
    c: &ContainerBuilder,
    dir: &str,
    file_recorder: &mut FileRecorder<'_>,
) -> Result<()> {
    let mut finder = Finder::create();
    finder.follow_links().files();
    finder.r#in(dir).map_err(|e| finder_error(&e))?;
    finder.name(MAPPING_FILE_PATTERN).sort_by_name(false);
    for file in finder.get_iterator().map_err(|e| finder_error(&e))? {
        let file = file.map_err(|e| finder_error(&e))?;
        let extension = String::from_utf8_lossy(file.get_extension()).into_owned();
        let real_path = file
            .get_real_path()
            .map_or_else(String::new, |p| String::from_utf8_lossy(&p).into_owned());
        file_recorder(c, &extension, &real_path);
    }
    Ok(())
}

/// `registerMappingFilesFromConfig($container, $config, $fileRecorder, $trackContents)`.
pub(super) fn register_mapping_files_from_config(
    c: &mut ContainerBuilder,
    config: &PhpArray,
    file_recorder: &mut FileRecorder<'_>,
    track_contents: bool,
) -> Result<()> {
    let paths = c
        .get_parameter_bag()
        .unescape_value(get(&array(config, "mapping"), "paths"));
    let pattern = php_pcre::Pcre::new(MAPPING_FILE_PATTERN.as_bytes())
        .map_err(|e| Error::logic(e.to_string()))?;
    for path in paths.as_array().map(PhpArray::values).into_iter().flatten() {
        let path = string(path);
        if is_dir(&path) {
            register_mapping_files_from_dir(c, &path, file_recorder)?;
            let contents = if track_contents {
                MAPPING_FILE_PATTERN
            } else {
                "/^$/"
            };
            let resource = DirectoryResource::new(path.as_bytes(), Some(contents.as_bytes()))
                .map_err(|e| Error::invalid_argument(e.to_string()))?;
            c.add_resource(Arc::new(resource));
        } else if c.file_exists(
            &path,
            &if track_contents {
                TrackContents::Yes
            } else {
                TrackContents::No
            },
        )? {
            let groups = pattern
                .captures_from(path.as_bytes(), 0)
                .map_err(|e| Error::logic(e.to_string()))?;
            let Some(Some((start, end))) = groups.as_ref().and_then(|g| g.get(1)).copied() else {
                return Err(runtime(format!(
                    "Unsupported mapping type in \"{path}\", supported types are XML & Yaml."
                )));
            };
            let extension = path[start..end].to_owned();
            file_recorder(c, &extension, &path);
        } else {
            return Err(runtime(format!(
                "Could not open file or directory \"{path}\"."
            )));
        }
    }
    Ok(())
}

/// PHP's `\RuntimeException`.
fn runtime(message: String) -> Error {
    Error::new(ErrorKind::Other("RuntimeException".to_owned()), message)
}
