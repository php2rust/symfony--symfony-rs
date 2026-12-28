//! Port of Symfony\Bundle\TwigBundle\TemplateIterator.php: the names of
//! all templates, from the bundles' `Resources/views` (or `templates`)
//! directories, the default path and the configured Twig paths.
//!
//! `$kernel` is the PHP value the container gives (the `kernel`
//! service): its `getBundles()`, and each bundle's `getName()` and
//! `getPath()`, are method calls on it.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/twig-bundle TemplateIterator.php

use std::collections::HashSet;
use std::sync::OnceLock;

use php2rs_compatibility_tools::value::value::{PhpObject, Thrown};
use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_finder::Finder;

/// `Symfony\Bundle\TwigBundle\TemplateIterator`.
pub const TEMPLATE_ITERATOR: &str = "Symfony\\Bundle\\TwigBundle\\TemplateIterator";

/// Template names, with the path of each file.
type Templates = Vec<(Vec<u8>, String)>;

/// `str_contains($haystack, $needle)`.
fn contains(haystack: &[u8], needle: &[u8]) -> bool {
    needle.is_empty()
        || haystack
            .windows(needle.len())
            .any(|window| window == needle)
}

/// `TemplateIterator`.
#[derive(Debug)]
pub struct TemplateIterator {
    kernel: Value,
    /// Additional Twig paths to warm: directory => namespace.
    paths: PhpArray,
    /// The directory where global templates can be stored.
    default_path: Option<String>,
    /// Patterns of file names.
    name_patterns: Vec<String>,
    /// A directory of form themes to warm only when they are default ones
    /// or when a warmed template names them.
    form_themes_path: Option<String>,
    /// The default form themes.
    form_themes: Vec<String>,
    templates: OnceLock<Vec<String>>,
}

/// `$object->$method()`, or PHP's error for an undefined method.
fn call(target: &Value, method: &str) -> Result<Value, Thrown> {
    let Value::Object(object) = target else {
        return Err(Thrown::new(
            "Error",
            format!(
                "Call to a member function {method}() on {}",
                target.debug_type()
            ),
            0,
        ));
    };
    object.call_method(method, &[]).unwrap_or_else(|| {
        Err(Thrown::new(
            "Error",
            format!("Call to undefined method {}::{method}()", object.class()),
            0,
        ))
    })
}

fn text(value: &Value) -> String {
    value
        .to_php_string()
        .map_or_else(String::new, |s| s.to_string_lossy().into_owned())
}

fn finder_error(error: &symfony_finder::Error) -> Thrown {
    Thrown::new(error.class(), error.message(), 0)
}

impl TemplateIterator {
    /// `new TemplateIterator($kernel, $paths, $defaultPath, $namePatterns,
    /// $formThemesPath, $formThemes)`.
    pub fn new(
        kernel: Value,
        paths: PhpArray,
        default_path: Option<String>,
        name_patterns: Vec<String>,
        form_themes_path: Option<String>,
        form_themes: Vec<String>,
    ) -> Self {
        Self {
            kernel,
            paths,
            default_path,
            name_patterns,
            form_themes_path,
            form_themes,
            templates: OnceLock::new(),
        }
    }

    /// `getIterator()`: the template names, computed once.
    pub fn get_iterator(&self) -> Result<Vec<String>, Thrown> {
        if let Some(templates) = self.templates.get() {
            return Ok(templates.clone());
        }

        let mut templates: Vec<Templates> = match &self.default_path {
            Some(default_path) => {
                vec![self.find_templates_in_directory(default_path, None, &["bundles"])?]
            }
            None => Vec::new(),
        };

        let bundles = match call(&self.kernel, "getBundles")? {
            Value::Array(bundles) => bundles,
            other => {
                return Err(Thrown::new(
                    "TypeError",
                    format!(
                        "foreach() argument must be of type array|object, {} given",
                        other.debug_type()
                    ),
                    0,
                ));
            }
        };
        for (_, bundle) in &bundles {
            let bundle_name = text(&call(bundle, "getName")?);
            let name = bundle_name.strip_suffix("Bundle").unwrap_or(&bundle_name);

            let path = text(&call(bundle, "getPath")?);
            let views = format!("{path}/Resources/views");
            let bundle_templates_dir = if symfony_finder::fs::is_dir(views.as_bytes()) {
                views
            } else {
                format!("{path}/templates")
            };

            let bundle_templates =
                self.find_templates_in_directory(&bundle_templates_dir, Some(name), &[])?;
            // '@!'.substr($template, 1)
            let own_templates = bundle_templates
                .iter()
                .map(|(file, template)| (file.clone(), format!("@!{}", &template[1..])))
                .collect();
            templates.push(bundle_templates);
            if let Some(default_path) = &self.default_path {
                templates.push(self.find_templates_in_directory(
                    &format!("{default_path}/bundles/{bundle_name}"),
                    Some(name),
                    &[],
                )?);
            }

            // The bundle's own templates are also registered with the "!"
            // prefix namespace - this matches TwigExtension::load().
            templates.push(own_templates);
        }

        for (dir, namespace) in &self.paths {
            let dir = match dir {
                Key::Int(i) => i.to_string(),
                Key::Str(s) => s.to_string_lossy().into_owned(),
            };
            if self.form_themes_path.as_deref() == Some(dir.as_str()) {
                continue;
            }
            let namespace = (!namespace.is_null()).then(|| text(namespace));
            templates.push(self.find_templates_in_directory(&dir, namespace.as_deref(), &[])?);
        }

        if let Some(form_themes_path) = &self.form_themes_path {
            let mut files: Vec<Vec<u8>> = Vec::new();
            let mut seen = HashSet::new();
            for (file, _) in templates.iter().flatten() {
                if seen.insert(file) {
                    files.push(file.clone());
                }
            }
            templates.push(self.find_reachable_form_themes(form_themes_path, files)?);
        }

        // array_unique(array_merge([], ...array_map(array_values(...), $templates)))
        let mut unique: Vec<String> = Vec::new();
        let mut seen = HashSet::new();
        for (_, template) in templates.into_iter().flatten() {
            if seen.insert(template.clone()) {
                unique.push(template);
            }
        }
        Ok(self.templates.get_or_init(|| unique).clone())
    }

    /// `findReachableFormThemes($files)`: the form themes that are default
    /// ones or that the given templates name, and the ones these form
    /// themes name in turn.
    fn find_reachable_form_themes(
        &self,
        form_themes_path: &str,
        mut files: Vec<Vec<u8>>,
    ) -> Result<Templates, Thrown> {
        let (mut reached, mut form_themes): (Templates, Templates) = self
            .find_templates_in_directory(form_themes_path, None, &[])?
            .into_iter()
            .partition(|(_, name)| self.form_themes.contains(name));
        files.extend(reached.iter().map(|(file, _)| file.clone()));

        while !form_themes.is_empty() {
            let Some(file) = files.pop() else {
                break;
            };
            let code = symfony_finder::fs::read(&file).unwrap_or_default();

            let (found, others): (Templates, Templates) = form_themes
                .into_iter()
                .partition(|(_, name)| contains(&code, name.as_bytes()));
            files.extend(found.iter().map(|(file, _)| file.clone()));
            reached.extend(found);
            form_themes = others;
        }

        Ok(reached)
    }

    /// `findTemplatesInDirectory($dir, $namespace, $excludeDirs)`: the
    /// template names, with their files.
    fn find_templates_in_directory(
        &self,
        dir: &str,
        namespace: Option<&str>,
        exclude_dirs: &[&str],
    ) -> Result<Templates, Thrown> {
        if !symfony_finder::fs::is_dir(dir.as_bytes()) {
            return Ok(Vec::new());
        }

        let mut finder = Finder::create();
        finder
            .files()
            .follow_links()
            .r#in(dir)
            .map_err(|e| finder_error(&e))?
            .exclude(exclude_dirs)
            .name(self.name_patterns.clone())
            .sort_by_name(false);
        let prefix = namespace.map_or_else(String::new, |n| format!("@{n}/"));
        finder
            .get_iterator()
            .map_err(|e| finder_error(&e))?
            .map(|file| {
                let file = file.map_err(|e| finder_error(&e))?;
                let relative =
                    String::from_utf8_lossy(file.get_relative_pathname()).replace('\\', "/");
                Ok((file.get_pathname().to_vec(), format!("{prefix}{relative}")))
            })
            .collect()
    }
}

impl PhpObject for TemplateIterator {
    fn class(&self) -> &str {
        TEMPLATE_ITERATOR
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        [TEMPLATE_ITERATOR, "IteratorAggregate", "Traversable"]
            .iter()
            .any(|c| c.eq_ignore_ascii_case(class.trim_start_matches('\\')))
    }

    fn methods(&self) -> Vec<String> {
        ["__construct", "getIterator"].map(str::to_owned).to_vec()
    }

    fn call_method(&self, name: &str, _arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        name.eq_ignore_ascii_case("getIterator").then(|| {
            self.get_iterator().map(|templates| {
                Value::Array(PhpArray::list(templates.into_iter().map(Value::from)))
            })
        })
    }
}
