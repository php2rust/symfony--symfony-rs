//! Port of Symfony\Bridge\Twig\DataCollector\TwigDataCollector.php: the
//! profiler's `twig` collector, the Twig profile of the request (the
//! templates, blocks and macros rendered) and the paths of the templates.
//!
//! A Twig profile is bound to the thread of its environment: the
//! collector reads the profile of the thread it runs in through its
//! [`ProfileSource`], and keeps the profile it collected as PHP does, as
//! `serialize($profile)` in its data.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/twig-bridge DataCollector/TwigDataCollector.php

#![expect(
    clippy::disallowed_types,
    reason = "Twig profiles are shared (Rc), as PHP objects are"
)]

use std::any::Any;
use std::fmt;
use std::rc::Rc;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value};
use symfony_http_foundation::request::Request;
use symfony_http_foundation::response::Response;
use symfony_http_kernel::data_collector::{
    DataCollector, DataCollectorInterface, LateDataCollectorInterface,
};
use symfony_http_kernel::exception::Throwable;
use symfony_http_kernel::profiler::ProfiledCollector;
use symfony_http_kernel::template_getters;
use twig::markup::Markup;
use twig::profiler::Profile;
use twig::profiler::dumper::{BaseDumper, HtmlDumper};

use crate::service::EnvironmentObject;

/// What gives the collector the Twig profile of the current thread (the
/// `twig.profile` service's).
pub type ProfileSource = Arc<dyn Fn() -> Rc<Profile> + Send + Sync>;

/// `class TwigDataCollector extends DataCollector implements
/// LateDataCollectorInterface`.
#[derive(Clone)]
pub struct TwigDataCollector {
    base: DataCollector,
    /// `$profile`: `None` for a collector read back from a storage, whose
    /// profile is in its data.
    profile: Option<ProfileSource>,
    /// `$twig`: the `twig` service.
    twig: Option<Value>,
}

impl fmt::Debug for TwigDataCollector {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TwigDataCollector")
            .field("data", &self.base.data)
            .finish_non_exhaustive()
    }
}

/// The counts and templates of a profile (`computeData()`).
#[derive(Debug, Default)]
struct Computed {
    template_count: i64,
    block_count: i64,
    macro_count: i64,
    /// Each template's name and how many times it was rendered, in the
    /// order first seen.
    templates: Vec<(Vec<u8>, i64)>,
}

impl TwigDataCollector {
    /// `Symfony\Bridge\Twig\DataCollector\TwigDataCollector`.
    pub const CLASS: &str = "Symfony\\Bridge\\Twig\\DataCollector\\TwigDataCollector";

    /// `new TwigDataCollector($profile, $twig)`.
    #[must_use]
    pub fn new(profile: ProfileSource, twig: Option<Value>) -> Self {
        Self {
            base: DataCollector::new(),
            profile: Some(profile),
            twig,
        }
    }

    /// The collector read back from its `__serialize()` data.
    #[must_use]
    pub fn unserialized(data: &PhpArray) -> Self {
        let mut base = DataCollector::new();
        base.unserialize(data);
        Self {
            base,
            profile: None,
            twig: None,
        }
    }

    fn data(&self, key: &str) -> Value {
        match &self.base.data {
            Value::Array(data) => data.get(&Key::from(key)).cloned().unwrap_or_default(),
            _ => Value::Null,
        }
    }

    fn set_data(&mut self, key: &str, value: Value) {
        if !matches!(self.base.data, Value::Array(_)) {
            self.base.data = Value::Array(PhpArray::new());
        }
        if let Value::Array(data) = &mut self.base.data {
            data.insert(key, value);
        }
    }

    /// `getProfile()`: the thread's profile, or the one of the data.
    pub fn get_profile(&self) -> Rc<Profile> {
        if let Some(profile) = &self.profile {
            return profile();
        }
        let profile = match self.data("profile") {
            Value::String(data) => Profile::unserialize_object(data.as_bytes()),
            _ => None,
        };
        Rc::new(profile.unwrap_or_default())
    }

    /// `getTime()`: the profile's duration in milliseconds.
    pub fn get_time(&self) -> f64 {
        self.get_profile().duration() * 1000.0
    }

    /// `getTemplateCount()`.
    pub fn get_template_count(&self) -> i64 {
        self.computed().template_count
    }

    /// `getTemplatePaths()`.
    pub fn get_template_paths(&self) -> PhpArray {
        match self.data("template_paths") {
            Value::Array(paths) => paths,
            _ => PhpArray::new(),
        }
    }

    /// `getTemplates()`: each template's name and render count.
    pub fn get_templates(&self) -> PhpArray {
        let mut templates = PhpArray::new();
        for (name, count) in self.computed().templates {
            templates.insert(Key::from_bytes(&name), Value::Int(count));
        }
        templates
    }

    /// `getBlockCount()`.
    pub fn get_block_count(&self) -> i64 {
        self.computed().block_count
    }

    /// `getMacroCount()`.
    pub fn get_macro_count(&self) -> i64 {
        self.computed().macro_count
    }

    /// `getHtmlCallGraph()`: the profile as HTML, with the profiler's CSS
    /// classes in place of the dumper's styles.
    pub fn get_html_call_graph(&self) -> Markup {
        let dump = HtmlDumper.dump(&self.get_profile());
        // needed to remove the hardcoded CSS styles
        let dump = [
            ("background-color: #ffd", "status-warning"),
            ("color: #d44", "status-error"),
            ("background-color: #dfd", "status-success"),
            ("background-color: #ddf", "status-info"),
        ]
        .into_iter()
        .fold(dump, |dump, (style, class)| {
            replace(
                &dump,
                format!("<span style=\"{style}\">").as_bytes(),
                format!("<span class=\"{class}\">").as_bytes(),
            )
        });
        Markup::new(PhpString::from(dump), "UTF-8")
    }

    /// `getComputedData()`: computed from the profile at each call.
    fn computed(&self) -> Computed {
        compute_data(&self.get_profile())
    }
}

/// `str_replace($search, $replace, $subject)`.
fn replace(subject: &[u8], search: &[u8], replace: &[u8]) -> Vec<u8> {
    let mut replaced = Vec::with_capacity(subject.len());
    let mut rest = subject;
    while let Some(at) = rest.windows(search.len()).position(|w| w == search) {
        replaced.extend_from_slice(&rest[..at]);
        replaced.extend_from_slice(replace);
        rest = &rest[at + search.len()..];
    }
    replaced.extend_from_slice(rest);
    replaced
}

/// `$templateFinder`: the paths of the templates of `profile` and its
/// children.
fn find_templates(profile: &Profile, environment: &EnvironmentObject, paths: &mut PhpArray) {
    if profile.is_template() {
        let name = profile.name();
        // A template the loader does not find (`LoaderError`) has
        // no path.
        let path = environment
            .environment()
            .and_then(|environment| environment.load_template(name, None))
            .ok()
            .map(|template| template.source().path().to_vec());
        if let Some(path) = path.filter(|path| !path.is_empty()) {
            paths.insert(Key::from_bytes(name), Value::String(PhpString::from(path)));
        }
    }
    for child in profile.profiles() {
        find_templates(&child, environment, paths);
    }
}

/// `computeData($profile)`.
fn compute_data(profile: &Profile) -> Computed {
    let mut data = Computed::default();
    let add = |templates: &mut Vec<(Vec<u8>, i64)>, name: &[u8], count: i64| match templates
        .iter_mut()
        .find(|(n, _)| n == name)
    {
        Some(entry) => entry.1 += count,
        None => templates.push((name.to_vec(), count)),
    };
    for child in profile.profiles() {
        let d = compute_data(&child);
        data.template_count += i64::from(child.is_template()) + d.template_count;
        data.block_count += i64::from(child.is_block()) + d.block_count;
        data.macro_count += i64::from(child.is_macro()) + d.macro_count;
        if child.is_template() {
            add(&mut data.templates, child.template(), 1);
        }
        for (template, count) in d.templates {
            add(&mut data.templates, &template, count);
        }
    }
    data
}

impl DataCollectorInterface for TwigDataCollector {
    /// `collect()`: nothing, the profile is read late.
    fn collect(
        &mut self,
        _request: &Request,
        _response: &Response,
        _exception: Option<&Throwable>,
    ) {
    }

    fn get_name(&self) -> String {
        "twig".to_owned()
    }

    /// `reset()`: the profile is reset, the data emptied.
    fn reset(&mut self) {
        if let Some(profile) = &self.profile {
            profile().reset();
        }
        self.base.reset();
    }
}

impl LateDataCollectorInterface for TwigDataCollector {
    /// `lateCollect()`: the serialized profile, and the paths of its
    /// templates.
    fn late_collect(&mut self) {
        let profile = self.get_profile();
        self.set_data("profile", Value::String(profile.serialize_object()));
        self.set_data("template_paths", Value::Array(PhpArray::new()));

        let Some(environment) = self.twig.as_ref().and_then(EnvironmentObject::of) else {
            return;
        };
        let mut paths = PhpArray::new();
        find_templates(&profile, &environment, &mut paths);
        self.set_data("template_paths", Value::Array(paths));
    }
}

impl ProfiledCollector for TwigDataCollector {
    fn class(&self) -> &str {
        Self::CLASS
    }

    template_getters! { self, _arguments;
        "getTime" => Value::Float(self.get_time()),
        "getTemplateCount" => Value::Int(self.get_template_count()),
        "getTemplatePaths" => Value::Array(self.get_template_paths()),
        "getTemplates" => Value::Array(self.get_templates()),
        "getBlockCount" => Value::Int(self.get_block_count()),
        "getMacroCount" => Value::Int(self.get_macro_count()),
        "getHtmlCallGraph" => Value::new_object(self.get_html_call_graph()),
    }

    fn serialize(&self) -> PhpArray {
        self.base.serialize()
    }

    fn clone_collector(&self) -> Box<dyn ProfiledCollector> {
        Box::new(self.clone())
    }

    fn late_collect(&mut self) -> bool {
        LateDataCollectorInterface::late_collect(self);
        true
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}
