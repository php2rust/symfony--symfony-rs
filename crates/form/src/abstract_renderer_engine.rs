//! Port of Symfony\Component\Form\AbstractRendererEngine.php.
//!
//! The abstract class is a struct that an engine holds, with its caches
//! behind a lock that no call keeps while the engine loads resources;
//! `loadResourceForBlockName()` is the [`ResourceLoader`] an engine
//! passes to the methods that may load.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form AbstractRendererEngine.php

use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard, PoisonError};

use php2rs_compatibility_tools::value::Value;

use crate::exception::{Class, Error};
use crate::form_view::FormViewRef;
use crate::php;

/// `AbstractRendererEngine::CACHE_KEY_VAR`: the variable in a form view
/// used as cache key.
pub const CACHE_KEY_VAR: &str = "cache_key";

/// `loadResourceForBlockName($cacheKey, $view, $blockName)`: loads the
/// cache with the resource for a block name ([`AbstractRendererEngine::set_resource`]).
pub trait ResourceLoader<R> {
    /// What loading throws (see [`FormRendererEngineInterface::Error`]).
    type Error: From<Error>;

    /// Whether a resource was found (and cached).
    ///
    /// # Errors
    ///
    /// What loading the resources throws.
    fn load_resource_for_block_name(
        &self,
        engine: &AbstractRendererEngine<R>,
        cache_key: &str,
        view: &FormViewRef,
        block_name: &str,
    ) -> Result<bool, Self::Error>;
}

/// The caches of an engine.
#[derive(Debug)]
struct State<R> {
    themes: HashMap<String, Vec<Value>>,
    use_default_themes: HashMap<String, bool>,
    resources: HashMap<String, HashMap<String, Option<R>>>,
    resource_hierarchy_levels: HashMap<String, HashMap<String, Option<usize>>>,
    /// The block name hierarchies by cache key and root block name.
    resource_hierarchies: HashMap<String, HashMap<String, Vec<String>>>,
    resource_inheritability: HashMap<String, HashMap<String, bool>>,
}

impl<R> Default for State<R> {
    fn default() -> Self {
        Self {
            themes: HashMap::new(),
            use_default_themes: HashMap::new(),
            resources: HashMap::new(),
            resource_hierarchy_levels: HashMap::new(),
            resource_hierarchies: HashMap::new(),
            resource_inheritability: HashMap::new(),
        }
    }
}

impl<R> State<R> {
    /// Unsets what is cached for a cache key.
    fn forget_resources(&mut self, cache_key: &str) {
        self.resources.remove(cache_key);
        self.resource_hierarchy_levels.remove(cache_key);
        self.resource_hierarchies.remove(cache_key);
        self.resource_inheritability.remove(cache_key);
    }
}

/// `AbstractRendererEngine`: the themes and the resource caches of a
/// renderer engine.
#[derive(Debug)]
pub struct AbstractRendererEngine<R> {
    default_themes: Vec<Value>,
    state: Mutex<State<R>>,
}

/// `$view->vars[self::CACHE_KEY_VAR]` as a string.
///
/// # Errors
///
/// A view without the variable (PHP's undefined key, then a `TypeError`).
pub fn cache_key(view: &FormViewRef) -> Result<String, Error> {
    let key = view.var(CACHE_KEY_VAR);
    if matches!(key, Value::Null) {
        return Err(Error::new(
            Class::Logic,
            format!("The form view has no \"{CACHE_KEY_VAR}\" variable."),
        ));
    }
    Ok(php::string_cast(&key)?.to_string_lossy().into_owned())
}

/// `$blockNameHierarchy[$hierarchyLevel]`.
fn block_at(block_name_hierarchy: &[String], hierarchy_level: usize) -> Result<&String, Error> {
    block_name_hierarchy.get(hierarchy_level).ok_or_else(|| {
        Error::new(
            Class::OutOfBounds,
            format!("Undefined array key {hierarchy_level}"),
        )
    })
}

impl<R: Clone> AbstractRendererEngine<R> {
    /// `new AbstractRendererEngine($defaultThemes)`.
    pub fn new(default_themes: Vec<Value>) -> Self {
        Self {
            default_themes,
            state: Mutex::new(State::default()),
        }
    }

    fn state(&self) -> MutexGuard<'_, State<R>> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// `$this->defaultThemes`.
    pub fn default_themes(&self) -> &[Value] {
        &self.default_themes
    }

    /// `$this->themes[$cacheKey]`, if set.
    pub fn themes(&self, cache_key: &str) -> Option<Vec<Value>> {
        self.state().themes.get(cache_key).cloned()
    }

    /// `$this->useDefaultThemes[$cacheKey]`, if set.
    pub fn use_default_themes(&self, cache_key: &str) -> Option<bool> {
        self.state().use_default_themes.get(cache_key).copied()
    }

    /// `isset($this->resources[$cacheKey])`.
    pub fn has_resources(&self, cache_key: &str) -> bool {
        self.state().resources.contains_key(cache_key)
    }

    /// `$this->resources[$cacheKey][$blockName]`, if set (`Some(None)` for
    /// a cached `false`).
    #[expect(
        clippy::option_option,
        reason = "PHP: unset, a cached false, or a resource"
    )]
    pub fn resource(&self, cache_key: &str, block_name: &str) -> Option<Option<R>> {
        self.state()
            .resources
            .get(cache_key)
            .and_then(|resources| resources.get(block_name).cloned())
    }

    /// `$this->resources[$cacheKey][$blockName] = $resource`.
    pub fn set_resource(&self, cache_key: &str, block_name: &str, resource: Option<R>) {
        self.state()
            .resources
            .entry(cache_key.to_owned())
            .or_default()
            .insert(block_name.to_owned(), resource);
    }

    /// `$this->resources[$cacheKey] = []` when not set: the cache key is
    /// known, with no resource yet.
    pub fn init_resources(&self, cache_key: &str) {
        self.state()
            .resources
            .entry(cache_key.to_owned())
            .or_default();
    }

    /// `setTheme($view, $themes, $useDefaultThemes)`.
    ///
    /// # Errors
    ///
    /// A view without the `cache_key` variable.
    pub fn set_theme(
        &self,
        view: &FormViewRef,
        themes: Value,
        use_default_themes: bool,
    ) -> Result<(), Error> {
        let cache_key = cache_key(view)?;

        // Do not cast, as casting turns objects into arrays of properties
        let themes = match themes {
            Value::Array(themes) => themes.values().cloned().collect(),
            theme => vec![theme],
        };
        let mut state = self.state();
        state.themes.insert(cache_key.clone(), themes);
        state
            .use_default_themes
            .insert(cache_key.clone(), use_default_themes);

        // Unset instead of resetting to an empty array, in order to allow
        // implementations (like TwigRendererEngine) to check whether $cacheKey
        // is set at all.
        state.forget_resources(&cache_key);
        Ok(())
    }

    /// `setResourceInheritability($cacheKey, $blockName, $inheritable)`.
    pub fn set_resource_inheritability(
        &self,
        cache_key: &str,
        block_name: &str,
        inheritable: bool,
    ) {
        self.state()
            .resource_inheritability
            .entry(cache_key.to_owned())
            .or_default()
            .insert(block_name.to_owned(), inheritable);
    }

    /// `isResourceInheritable($cacheKey, $blockName)`.
    pub fn is_resource_inheritable(&self, cache_key: &str, block_name: &str) -> bool {
        self.state()
            .resource_inheritability
            .get(cache_key)
            .and_then(|blocks| blocks.get(block_name))
            .copied()
            .unwrap_or(false)
    }

    fn set_level(&self, cache_key: &str, block_name: &str, level: Option<usize>) {
        self.state()
            .resource_hierarchy_levels
            .entry(cache_key.to_owned())
            .or_default()
            .insert(block_name.to_owned(), level);
    }

    #[expect(
        clippy::option_option,
        reason = "PHP: unset, a cached false, or a level"
    )]
    fn level(&self, cache_key: &str, block_name: &str) -> Option<Option<usize>> {
        self.state()
            .resource_hierarchy_levels
            .get(cache_key)
            .and_then(|levels| levels.get(block_name).copied())
    }

    /// `getResourceForBlockName($view, $blockName)`.
    ///
    /// # Errors
    ///
    /// A view without the `cache_key` variable, and what loading throws.
    pub fn get_resource_for_block_name<L: ResourceLoader<R>>(
        &self,
        loader: &L,
        view: &FormViewRef,
        block_name: &str,
    ) -> Result<Option<R>, L::Error> {
        let cache_key = cache_key(view)?;

        if self.resource(&cache_key, block_name).is_none() {
            loader.load_resource_for_block_name(self, &cache_key, view, block_name)?;
        }

        Ok(self.resource(&cache_key, block_name).flatten())
    }

    /// `getResourceForBlockNameHierarchy($view, $blockNameHierarchy,
    /// $hierarchyLevel)`.
    ///
    /// # Errors
    ///
    /// A view without the `cache_key` variable, and what loading throws.
    pub fn get_resource_for_block_name_hierarchy<L: ResourceLoader<R>>(
        &self,
        loader: &L,
        view: &FormViewRef,
        block_name_hierarchy: &[String],
        hierarchy_level: usize,
    ) -> Result<Option<R>, L::Error> {
        let cache_key = cache_key(view)?;
        self.prepare_cache_for_block_hierarchy(&cache_key, block_name_hierarchy);
        let block_name = block_at(block_name_hierarchy, hierarchy_level)?;

        if self.resource(&cache_key, block_name).is_none() {
            self.load_resource_for_block_name_hierarchy(
                loader,
                &cache_key,
                view,
                block_name_hierarchy,
                hierarchy_level,
            )?;
        }

        Ok(self.resource(&cache_key, block_name).flatten())
    }

    /// `getResourceHierarchyLevel($view, $blockNameHierarchy,
    /// $hierarchyLevel)`.
    ///
    /// # Errors
    ///
    /// A view without the `cache_key` variable, and what loading throws.
    pub fn get_resource_hierarchy_level<L: ResourceLoader<R>>(
        &self,
        loader: &L,
        view: &FormViewRef,
        block_name_hierarchy: &[String],
        hierarchy_level: usize,
    ) -> Result<Option<usize>, L::Error> {
        let cache_key = cache_key(view)?;
        self.prepare_cache_for_block_hierarchy(&cache_key, block_name_hierarchy);
        let block_name = block_at(block_name_hierarchy, hierarchy_level)?;

        if self.resource(&cache_key, block_name).is_none() {
            self.load_resource_for_block_name_hierarchy(
                loader,
                &cache_key,
                view,
                block_name_hierarchy,
                hierarchy_level,
            )?;
        }

        // If $block was previously rendered loaded with loadTemplateForBlock(), the template
        // is cached but the hierarchy level is not. In this case, we know that the  block
        // exists at this very hierarchy level, so we can just set it.
        if self.level(&cache_key, block_name).is_none() {
            self.set_level(&cache_key, block_name, Some(hierarchy_level));
        }

        Ok(self.level(&cache_key, block_name).flatten())
    }

    /// `loadResourceForBlockNameHierarchy($cacheKey, $view,
    /// $blockNameHierarchy, $hierarchyLevel)`.
    fn load_resource_for_block_name_hierarchy<L: ResourceLoader<R>>(
        &self,
        loader: &L,
        cache_key: &str,
        view: &FormViewRef,
        block_name_hierarchy: &[String],
        hierarchy_level: usize,
    ) -> Result<bool, L::Error> {
        let block_name = block_at(block_name_hierarchy, hierarchy_level)?;

        // Try to find a template for that block
        if loader.load_resource_for_block_name(self, cache_key, view, block_name)? {
            // If loadTemplateForBlock() returns true, it was able to populate the
            // cache. The only missing thing is to set the hierarchy level at which
            // the template was found.
            self.set_level(cache_key, block_name, Some(hierarchy_level));
            self.set_resource_inheritability(cache_key, block_name, true);

            return Ok(true);
        }

        if hierarchy_level > 0 {
            let parent_level = hierarchy_level - 1;
            let parent_block_name = &block_name_hierarchy[parent_level];

            // The next two if statements contain slightly duplicated code. This is by intention
            // and tries to avoid execution of unnecessary checks in order to increase performance.

            if let Some(parent_resource) = self.resource(cache_key, parent_block_name) {
                // It may happen that the parent block is already loaded, but its level is not.
                // In this case, the parent block must have been loaded by loadResourceForBlock(),
                // which does not check the hierarchy of the block. Subsequently the block must have
                // been found directly on the parent level.
                if self.level(cache_key, parent_block_name).is_none() {
                    self.set_level(cache_key, parent_block_name, Some(parent_level));
                }

                // Cache the shortcuts for further accesses
                self.set_resource(cache_key, block_name, parent_resource);
                let parent_level = self.level(cache_key, parent_block_name).flatten();
                self.set_level(cache_key, block_name, parent_level);
                self.set_resource_inheritability(cache_key, block_name, false);

                return Ok(true);
            }

            if self.load_resource_for_block_name_hierarchy(
                loader,
                cache_key,
                view,
                block_name_hierarchy,
                parent_level,
            )? {
                // Cache the shortcuts for further accesses
                let parent_resource = self.resource(cache_key, parent_block_name).flatten();
                self.set_resource(cache_key, block_name, parent_resource);
                let parent_level = self.level(cache_key, parent_block_name).flatten();
                self.set_level(cache_key, block_name, parent_level);
                self.set_resource_inheritability(cache_key, block_name, false);

                return Ok(true);
            }
        }

        // Cache the result for further accesses
        self.set_resource(cache_key, block_name, None);
        self.set_level(cache_key, block_name, None);
        self.set_resource_inheritability(cache_key, block_name, true);

        Ok(false)
    }

    /// `prepareCacheForBlockHierarchy($cacheKey, $blockNameHierarchy)`:
    /// drops the cached resources when the root block had another
    /// hierarchy.
    fn prepare_cache_for_block_hierarchy(&self, cache_key: &str, hierarchy: &[String]) {
        let Some(root_block_name) = hierarchy.first() else {
            return;
        };
        let mut state = self.state();
        let known = state
            .resource_hierarchies
            .get(cache_key)
            .and_then(|hierarchies| hierarchies.get(root_block_name));
        match known {
            Some(known) if known == hierarchy => return,
            Some(_) => state.forget_resources(cache_key),
            None => {}
        }
        state
            .resource_hierarchies
            .entry(cache_key.to_owned())
            .or_default()
            .insert(root_block_name.clone(), hierarchy.to_vec());
    }

    /// `reset()`.
    pub fn reset(&self) {
        *self.state() = State::default();
    }
}
