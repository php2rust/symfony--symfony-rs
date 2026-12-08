//! Port of Symfony\Bundle\TwigBundle\DependencyInjection\Compiler\ExtensionPass.php:
//! enables the Twig extensions whose components and services the
//! application has, removes the others, and adds the Twig bridge's email
//! and form templates to the loader.
//!
//! `class_exists()` and `interface_exists()` look the class up in the
//! container's class registry, and `FormExtension`'s file is the
//! registry's.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/twig-bundle DependencyInjection/Compiler/ExtensionPass.php

use php_value::{Key, PhpArray, PhpString, Value, php_array};
use symfony_dependency_injection::class_metadata::{ClassKind, ClassRegistry};
use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::{Alias, ContainerBuilder, Error, ErrorKind, Result};

const PACKAGES: &str = "Symfony\\Component\\Asset\\Packages";
const TRANSLITERATOR: &str = "Transliterator";
const EMOJI_TRANSLITERATOR: &str = "Symfony\\Component\\Emoji\\EmojiTransliterator";
const EXPRESSION: &str = "Symfony\\Component\\ExpressionLanguage\\Expression";
const URL_GENERATOR_INTERFACE: &str =
    "Symfony\\Component\\Routing\\Generator\\UrlGeneratorInterface";
const YAML: &str = "Symfony\\Component\\Yaml\\Yaml";
const FORM_EXTENSION: &str = "Symfony\\Bridge\\Twig\\Extension\\FormExtension";
const STOPWATCH: &str = "Symfony\\Component\\Stopwatch\\Stopwatch";
const WORKFLOW: &str = "Symfony\\Component\\Workflow\\Workflow";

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

/// `interface_exists($interface)`.
fn interface_exists(registry: &ClassRegistry, interface: &str) -> bool {
    registry
        .class(interface)
        .is_some_and(|c| c.kind == ClassKind::Interface)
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

        if !class_exists(&registry, PACKAGES) {
            container.remove_definition("twig.extension.assets");
        }

        if !class_exists(&registry, TRANSLITERATOR)
            || !class_exists(&registry, EMOJI_TRANSLITERATOR)
        {
            container.remove_definition("twig.extension.emoji");
        }

        if !class_exists(&registry, EXPRESSION) {
            container.remove_definition("twig.extension.expression");
        }

        if !interface_exists(&registry, URL_GENERATOR_INTERFACE) {
            container.remove_definition("twig.extension.routing");
        }

        if !class_exists(&registry, YAML) {
            container.remove_definition("twig.extension.yaml");
        }

        if !container.has("asset_mapper") {
            // edge case where AssetMapper is installed, but not enabled
            container.remove_definition("twig.extension.importmap");
            container.remove_definition("twig.runtime.importmap");
        }

        // \dirname((new \ReflectionClass(FormExtension::class))->getFileName(), 2).'/Resources/views'
        let form_extension = registry.class(FORM_EXTENSION).ok_or_else(|| {
            Error::new(
                ErrorKind::Other("ReflectionException".to_owned()),
                format!("Class \"{FORM_EXTENSION}\" does not exist"),
            )
        })?;
        let file = form_extension.file.clone().unwrap_or_default();
        let dir = php_value::path::dirname(&php_value::path::dirname(file.as_bytes()));
        let view_dir = format!("{}/Resources/views", String::from_utf8_lossy(&dir));

        let template_iterator = container.get_definition("twig.template_iterator")?;
        let mut template_paths = template_iterator.argument(1)?;
        let loader = container.get_definition("twig.loader.native_filesystem")?;

        if container.has("mailer") {
            let email_path = format!("{view_dir}/Email");
            loader.add_method_call("addPath", php_array![email_path.as_str(), "email"], false)?;
            loader.add_method_call("addPath", php_array![email_path.as_str(), "!email"], false)?;
            set_template_path(&mut template_paths, &email_path, Value::from("email"));
        }

        if container.has("form.extension") {
            tag(container, "twig.extension.form", "twig.extension")?;

            let core_theme_path = format!("{view_dir}/Form");
            loader.add_method_call("addPath", php_array![core_theme_path.as_str()], false)?;
            set_template_path(&mut template_paths, &core_theme_path, Value::Null);
        }

        template_iterator.replace_argument(1, template_paths)?;

        if container.has("router") {
            tag(container, "twig.extension.routing", "twig.extension")?;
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

        if !class_exists(&registry, WORKFLOW) || !container.has("workflow.registry") {
            container.remove_definition("workflow.twig_extension");
        } else {
            tag(container, "workflow.twig_extension", "twig.extension")?;
        }

        if container.has("serializer") {
            tag(container, "twig.runtime.serializer", "twig.runtime")?;
            tag(container, "twig.extension.serializer", "twig.extension")?;
        }
        Ok(())
    }
}
