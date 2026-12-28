//! Port of Symfony\Bundle\WebProfilerBundle\Profiler\TemplateManager.php:
//! the profiler panel templates of a profile.
//!
//! `TemplateManager` reads two things of its collaborators: the profiler's
//! `has($name)` and the Twig loader's `exists($name)`. They are the traits
//! [`ProfilerCollectors`] and [`TemplateExists`], so that a test can give
//! stubs, as upstream's test gives a stubbed `Profiler`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/web-profiler-bundle Profiler/TemplateManager.php

use std::fmt;
use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value};
use symfony_http_kernel::exception::{HttpArgs, HttpException, PhpClass, PhpException, Throwable};
use symfony_http_kernel::profiler::{Profile, Profiler};
use symfony_twig_bridge::service::{self, EnvironmentObject};

/// `$profiler->has($name)`.
pub trait ProfilerCollectors: Send + Sync {
    /// `has($name)`.
    fn has(&self, name: &str) -> bool;
}

impl ProfilerCollectors for Mutex<Profiler> {
    fn has(&self, name: &str) -> bool {
        self.lock()
            .unwrap_or_else(PoisonError::into_inner)
            .has(name)
    }
}

/// `$twig->getLoader()->exists($name)`.
pub trait TemplateExists: Send + Sync {
    /// `exists($name)`.
    ///
    /// # Errors
    ///
    /// What building the Twig environment throws.
    fn exists(&self, name: &str) -> Result<bool, twig::Error>;
}

impl TemplateExists for EnvironmentObject {
    fn exists(&self, name: &str) -> Result<bool, twig::Error> {
        self.with_environment(|environment| {
            Ok(environment
                .loader()
                .is_some_and(|loader| loader.exists(name.as_bytes())))
        })
    }
}

/// `class TemplateManager`.
#[derive(Clone)]
pub struct TemplateManager {
    profiler: Arc<dyn ProfilerCollectors>,
    twig: Arc<dyn TemplateExists>,
    templates: PhpArray,
}

impl fmt::Debug for TemplateManager {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TemplateManager")
            .field("templates", &self.templates)
            .finish_non_exhaustive()
    }
}

impl TemplateManager {
    /// `TemplateManager::class`.
    pub const CLASS: &'static str = "Symfony\\Bundle\\WebProfilerBundle\\Profiler\\TemplateManager";

    /// `new TemplateManager($profiler, $twig, $templates)`: `templates`
    /// holds `null` or `[$name, $template]` pairs.
    #[must_use]
    pub fn new(
        profiler: Arc<dyn ProfilerCollectors>,
        twig: Arc<dyn TemplateExists>,
        templates: PhpArray,
    ) -> Self {
        Self {
            profiler,
            twig,
            templates,
        }
    }

    /// `getName($profile, $panel)`.
    ///
    /// # Errors
    ///
    /// A `NotFoundHttpException` for a panel that the profile does not
    /// have, and what [`Self::get_names`] throws.
    pub fn get_name(&self, profile: &Profile, panel: &str) -> Result<PhpString, Throwable> {
        let mut templates = self.get_names(profile)?;
        if let Some(index) = templates.iter().position(|(name, _)| name == panel) {
            return Ok(templates.swap_remove(index).1);
        }
        Err(Arc::new(HttpException::not_found(HttpArgs::message(
            format!(
                "Panel \"{panel}\" is not registered in profiler or is not present in viewed profile."
            ),
        ))))
    }

    /// `getNames($profile)`: the panel names and their templates, in the
    /// order of the profiler's templates.
    ///
    /// # Errors
    ///
    /// An `\UnexpectedValueException` for a template that the loader does
    /// not have, and a Twig error as the kernel's throwable.
    pub fn get_names(&self, profile: &Profile) -> Result<Vec<(String, PhpString)>, Throwable> {
        let mut templates: Vec<(String, PhpString)> = Vec::new();

        for arguments in self.templates.values() {
            if arguments.is_null() {
                continue;
            }
            let (name, template) = pair(arguments);

            if !self.profiler.has(&name) || !profile.has_collector(&name) {
                continue;
            }

            let mut template = template.as_bytes().to_vec();
            if template.ends_with(b".html.twig") {
                template.truncate(template.len() - 10);
            }
            let mut file = template.clone();
            file.extend_from_slice(b".html.twig");
            let file = PhpString::from(file);

            let exists = self
                .twig
                .exists(&file.to_string_lossy())
                .map_err(|error| -> Throwable { Arc::new(service::thrown(&error)) })?;
            if !exists {
                return Err(Arc::new(PhpException::new(
                    PhpClass::UnexpectedValueException,
                    format!(
                        "The profiler template \"{}.html.twig\" for data collector \"{name}\" does not exist.",
                        String::from_utf8_lossy(&template)
                    ),
                )));
            }

            // `$templates[$name] = ...`: a known name keeps its place.
            if let Some(slot) = templates.iter_mut().find(|(n, _)| *n == name) {
                slot.1 = file;
            } else {
                templates.push((name, file));
            }
        }

        Ok(templates)
    }
}

/// `[$name, $template] = $arguments`: missing entries are `null` (PHP
/// warns), and the values are used as strings.
fn pair(arguments: &Value) -> (String, PhpString) {
    let item = |index: i64| {
        arguments
            .as_array()
            .and_then(|array| array.get(&Key::Int(index)))
            .and_then(Value::to_php_string)
            .unwrap_or_default()
    };
    (item(0).to_string_lossy().into_owned(), item(1))
}
