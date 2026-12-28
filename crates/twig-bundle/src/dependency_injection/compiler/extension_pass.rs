//! Port of Symfony\Bundle\TwigBundle\DependencyInjection\Compiler\ExtensionPass.php:
//! enables the Twig extensions whose components and services the
//! application has, and adds the Twig bridge's email and form templates to
//! the loader.
//!
//! `class_exists()` looks the class up in the container's class registry, and `FormExtension`'s file is the
//! registry's.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/twig-bundle DependencyInjection/Compiler/ExtensionPass.php

use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value, php_array};
use symfony_dependency_injection::class_metadata::{ClassKind, ClassRegistry};
use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::{Alias, ContainerBuilder, Definition, Error, ErrorKind, Result};

use crate::routing::template_route_processor;

/// `FilesystemLoader::MAIN_NAMESPACE`.
const MAIN_NAMESPACE: &str = "__main__";
const FORM_EXTENSION: &str = "Symfony\\Bridge\\Twig\\Extension\\FormExtension";
const STOPWATCH: &str = "Symfony\\Component\\Stopwatch\\Stopwatch";

/// `class ExtensionPass implements CompilerPassInterface`.
#[derive(Debug, Clone, Default)]
pub struct ExtensionPass;

impl ExtensionPass {
    /// `ExtensionPass::class`.
    pub const CLASS: &'static str =
        "Symfony\\Bundle\\TwigBundle\\DependencyInjection\\Compiler\\ExtensionPass";

    /// `new ExtensionPass()`.
    pub const fn new() -> Self {
        Self
    }
}

/// `class_exists($class)`.
fn class_exists(registry: &ClassRegistry, class: &str) -> bool {
    registry
        .class(class)
        .is_some_and(|c| matches!(c.kind, ClassKind::Class | ClassKind::Enum))
}

/// `$container->getDefinition($id)->addTag($name)`.
fn tag(container: &ContainerBuilder, id: &str, name: &str) -> Result<()> {
    container.get_definition(id)?.add_tag(name, PhpArray::new());
    Ok(())
}

/// `$templatePaths[$path] = $namespace`: a `null` argument becomes an
/// array.
fn set_template_path(paths: &mut Value, path: &str, namespace: Value) {
    if paths.is_null() {
        *paths = Value::Array(PhpArray::new());
    }
    if let Value::Array(paths) = paths {
        paths.insert(Key::from(PhpString::from(path)), namespace);
    }
}

impl CompilerPassInterface for ExtensionPass {
    fn class(&self) -> &str {
        Self::CLASS
    }

    #[expect(
        clippy::too_many_lines,
        reason = "one upstream method, kept in its order"
    )]
    fn process(&mut self, container: &mut ContainerBuilder) -> Result<()> {
        let registry = container.class_registry();

        // \dirname((new \ReflectionClass(FormExtension::class))->getFileName(), 2).'/Resources/views'
        let form_extension = registry.class(FORM_EXTENSION).ok_or_else(|| {
            Error::new(
                ErrorKind::Other("ReflectionException".to_owned()),
                format!("Class \"{FORM_EXTENSION}\" does not exist"),
            )
        })?;
        let file = form_extension.file.clone().unwrap_or_default();
        let dir = php2rs_compatibility_tools::value::path::dirname(
            &php2rs_compatibility_tools::value::path::dirname(file.as_bytes()),
        );
        let view_dir = format!("{}/Resources/views", String::from_utf8_lossy(&dir));

        let template_iterator = container.get_definition("twig.template_iterator")?;
        let mut template_paths = template_iterator.argument(1)?;
        let loader = container.get_definition("twig.loader.native_filesystem")?;

        // these directories ship with the bridge, false tells the loader not to check them on each request
        if container.has("mailer") {
            let email_path = format!("{view_dir}/Email");
            loader.add_method_call(
                "addPath",
                php_array![email_path.as_str(), "email", false],
                false,
            )?;
            loader.add_method_call(
                "addPath",
                php_array![email_path.as_str(), "!email", false],
                false,
            )?;
            set_template_path(&mut template_paths, &email_path, Value::from("email"));
        }

        if container.has("form.extension") {
            tag(container, "twig.extension.form", "twig.extension")?;

            let core_theme_path = format!("{view_dir}/Form");
            loader.add_method_call(
                "addPath",
                php_array![core_theme_path.as_str(), MAIN_NAMESPACE, false],
                false,
            )?;
            set_template_path(&mut template_paths, &core_theme_path, Value::Null);
            template_iterator.replace_argument(4, Value::from(core_theme_path))?;
        }

        template_iterator.replace_argument(1, template_paths)?;

        if container.has("router") {
            tag(container, "twig.extension.routing", "twig.extension")?;
        }

        if container.has_definition("routing.loader") {
            let routing_loader = container.get_definition("routing.loader")?;
            let mut processors = routing_loader
                .argument(3)?
                .as_array()
                .cloned()
                .unwrap_or_default();
            processors
                .push(
                    Definition::new(Some(template_route_processor::CLASS), PhpArray::new())
                        .to_value(),
                )
                .map_err(|error| Error::logic(error.to_string()))?;
            routing_loader.replace_argument(3, Value::Array(processors))?;
        }

        if container.has("html_sanitizer") {
            tag(container, "twig.extension.htmlsanitizer", "twig.extension")?;
        }

        if container.has("fragment.handler") {
            tag(container, "twig.extension.httpkernel", "twig.extension")?;
            tag(container, "twig.runtime.httpkernel", "twig.runtime")?;

            if container.has_definition("fragment.renderer.hinclude") {
                container
                    .get_definition("fragment.renderer.hinclude")?
                    .add_tag(
                        "kernel.fragment_renderer",
                        php_array!["alias" => "hinclude"],
                    );
            }
        }

        if container.has("request_stack") {
            tag(container, "twig.extension.httpfoundation", "twig.extension")?;
        }

        if container.get_parameter("kernel.debug")?.is_truthy() {
            tag(container, "twig.extension.profiler", "twig.extension")?;

            // only register if the improved version from DebugBundle is *not* present
            if !container.has("twig.extension.dump") {
                tag(container, "twig.extension.debug", "twig.extension")?;
            }
        }

        if container.has("web_link.add_link_header_listener") {
            tag(container, "twig.extension.weblink", "twig.extension")?;
        }

        container.set_alias(
            "twig.loader.filesystem",
            Alias::new("twig.loader.native_filesystem", false),
        )?;

        if container.has("assets.packages") {
            tag(container, "twig.extension.assets", "twig.extension")?;
        }

        if container.has_definition("twig.extension.yaml") {
            tag(container, "twig.extension.yaml", "twig.extension")?;
        }

        if class_exists(&registry, STOPWATCH) {
            tag(
                container,
                "twig.extension.debug.stopwatch",
                "twig.extension",
            )?;
        }

        if container.has_definition("twig.extension.expression") {
            tag(container, "twig.extension.expression", "twig.extension")?;
        }

        if container.has_definition("twig.extension.emoji") {
            tag(container, "twig.extension.emoji", "twig.extension")?;
        }

        if container.has_definition("workflow.twig_extension") {
            tag(container, "workflow.twig_extension", "twig.extension")?;
        }

        if container.has("serializer") {
            tag(container, "twig.runtime.serializer", "twig.runtime")?;
            tag(container, "twig.extension.serializer", "twig.extension")?;
        }
        Ok(())
    }
}
