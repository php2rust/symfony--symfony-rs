//! Port of Symfony\Bridge\Twig\Form\TwigRendererEngine.php.
//!
//! A view's resource is the chain of its themes, its parent's themes and
//! the default themes (Twig's `BlockChain`). The lookups of a block
//! hierarchy walk the chain. A child class that loads resources its own way
//! (upstream's `loadResourceForBlockName()`) is another
//! [`ResourceLoader`] on an [`AbstractRendererEngine`], whose lookups are
//! the cached ones of the parent class.
//!
//! The engine holds its environment weakly: the environment holds the
//! renderer as a runtime, and the renderer holds the engine. A call
//! after the environment is gone is a `LogicException`.
//!
//! Errors are [`EngineError`]: a Twig error passes through the form
//! renderer unchanged, as PHP's exceptions do; the form component's
//! exceptions become Twig errors of their class.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/twig-bridge Form/TwigRendererEngine.php

#![expect(
    clippy::disallowed_types,
    reason = "twig's environment, templates and block chains are shared (Rc), as PHP shares them"
)]

use std::cell::RefCell;
use std::collections::HashMap;
use std::fmt;
use std::rc::{Rc, Weak};

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_form::abstract_renderer_engine::{AbstractRendererEngine, ResourceLoader, cache_key};
use symfony_form::exception::Error as FormError;
use symfony_form::form_renderer_engine_interface::FormRendererEngineInterface;
use symfony_form::form_view::FormViewRef;
use twig::Environment;
use twig::block_chain::{BlockChain, ChainTemplate};
use twig::template::{Context, TemplateWrapper};

/// An error of the engine: a Twig error, or one of the form component's
/// exceptions as a Twig error of the same class.
#[derive(Debug)]
pub struct EngineError(pub twig::Error);

impl From<twig::Error> for EngineError {
    fn from(error: twig::Error) -> Self {
        Self(error)
    }
}

impl From<FormError> for EngineError {
    fn from(error: FormError) -> Self {
        Self(twig::Error::exception(
            error.class.name(),
            error.message.into_bytes(),
        ))
    }
}

impl From<EngineError> for twig::Error {
    fn from(error: EngineError) -> Self {
        error.0
    }
}

impl fmt::Display for EngineError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

/// `TwigRendererEngine`.
pub struct TwigRendererEngine {
    engine: AbstractRendererEngine<Rc<BlockChain>>,
    environment: Weak<Environment>,
    /// `$chains`: `None` is a view without a chain (`null`).
    chains: RefCell<HashMap<String, Option<Rc<BlockChain>>>>,
    default_chain: RefCell<Option<Rc<BlockChain>>>,
}

impl fmt::Debug for TwigRendererEngine {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TwigRendererEngine")
            .field("default_themes", &self.engine.default_themes())
            .finish_non_exhaustive()
    }
}

/// A theme as a member of a block chain: a template name, a loaded
/// template, or a value the chain refuses.
fn chain_template(theme: &Value) -> ChainTemplate {
    match theme {
        Value::String(name) => ChainTemplate::Name(name.as_bytes().to_vec()),
        Value::Object(object) => object.downcast_ref::<TemplateWrapper>().map_or_else(
            || ChainTemplate::Other(theme.clone()),
            |wrapper| ChainTemplate::Wrapper(wrapper.clone()),
        ),
        other => ChainTemplate::Other(other.clone()),
    }
}

impl TwigRendererEngine {
    /// `TwigRendererEngine::class`.
    pub const CLASS: &str = "Symfony\\Bridge\\Twig\\Form\\TwigRendererEngine";

    /// `new TwigRendererEngine($defaultThemes, $environment)`.
    #[must_use]
    pub fn new(default_themes: Vec<Value>, environment: &Rc<Environment>) -> Self {
        Self {
            engine: AbstractRendererEngine::new(default_themes),
            environment: Rc::downgrade(environment),
            chains: RefCell::new(HashMap::new()),
            default_chain: RefCell::new(None),
        }
    }

    /// The environment.
    ///
    /// # Errors
    ///
    /// A `LogicException` once the environment is gone.
    pub fn environment(&self) -> Result<Rc<Environment>, twig::Error> {
        self.environment.upgrade().ok_or_else(|| {
            twig::Error::logic("The Twig environment of the form renderer engine is gone.")
        })
    }

    /// `reset()`.
    pub fn reset(&self) {
        self.chains.borrow_mut().clear();

        self.engine.reset();
    }

    /// `getChain($cacheKey, $view)`: the chain composing the blocks of
    /// every theme that applies to a view.
    ///
    /// Composing the whole theme stack into a single chain is what allows
    /// a block to call a block defined by another theme of the stack.
    fn get_chain(
        &self,
        env: &Environment,
        cache_key: &str,
        view: &FormViewRef,
    ) -> Result<Option<Rc<BlockChain>>, EngineError> {
        if let Some(chain) = self.chains.borrow().get(cache_key) {
            return Ok(chain.clone());
        }

        // The themes of the parent view apply to this one, and the default themes
        // apply once the root view is reached.
        let inherited = if let Some(parent) = view.parent() {
            let parent_cache_key = symfony_form::abstract_renderer_engine::cache_key(&parent)?;
            self.get_chain(env, &parent_cache_key, &parent)?
        } else if self.engine.use_default_themes(cache_key) != Some(false)
            && !self.engine.default_themes().is_empty()
        {
            let existing = self.default_chain.borrow().clone();
            if let Some(chain) = existing {
                Some(chain)
            } else {
                let chain = Rc::new(BlockChain::new(
                    env,
                    self.engine
                        .default_themes()
                        .iter()
                        .rev()
                        .map(chain_template),
                    Context::new(),
                )?);
                *self.default_chain.borrow_mut() = Some(Rc::clone(&chain));
                Some(chain)
            }
        } else {
            None
        };

        // A view without themes of its own applies exactly the chain it inherits, so
        // the whole form usually shares the chain built for the default themes.
        let themes = self.engine.themes(cache_key).unwrap_or_default();
        if themes.is_empty() {
            self.chains
                .borrow_mut()
                .insert(cache_key.to_owned(), inherited.clone());
            return Ok(inherited);
        }

        let mut members: Vec<ChainTemplate> = themes.iter().rev().map(chain_template).collect();
        if let Some(inherited) = inherited {
            members.push(ChainTemplate::Chain(inherited));
        }

        let chain = Rc::new(BlockChain::new(env, members, Context::new())?);
        self.chains
            .borrow_mut()
            .insert(cache_key.to_owned(), Some(Rc::clone(&chain)));
        Ok(Some(chain))
    }

    /// `findHierarchyLevel($chain, $blockNameHierarchy, $hierarchyLevel)`:
    /// the closest level of a block hierarchy that the chain of the view
    /// defines a block for, with the chain.
    fn find_hierarchy_level(
        &self,
        view: &FormViewRef,
        block_name_hierarchy: &[String],
        hierarchy_level: usize,
    ) -> Result<Option<(Rc<BlockChain>, usize)>, EngineError> {
        let env = self.environment()?;
        let Some(chain) = self.get_chain(&env, &cache_key(view)?, view)? else {
            return Ok(None);
        };
        for (level, block_name) in block_name_hierarchy
            .iter()
            .enumerate()
            .take(hierarchy_level.saturating_add(1))
            .rev()
        {
            if chain.has_block(&env, block_name.as_bytes(), Context::new())? {
                return Ok(Some((chain, level)));
            }
        }
        Ok(None)
    }
}

impl ResourceLoader<Rc<BlockChain>> for TwigRendererEngine {
    type Error = EngineError;

    /// `loadResourceForBlockName($cacheKey, $view, $blockName)`.
    fn load_resource_for_block_name(
        &self,
        engine: &AbstractRendererEngine<Rc<BlockChain>>,
        cache_key: &str,
        view: &FormViewRef,
        block_name: &str,
    ) -> Result<bool, EngineError> {
        let env = self.environment()?;
        let chain = self.get_chain(&env, cache_key, view)?;

        let resource = match chain {
            Some(chain) if chain.has_block(&env, block_name.as_bytes(), Context::new())? => {
                Some(chain)
            }
            _ => None,
        };
        let found = resource.is_some();
        engine.set_resource(cache_key, block_name, resource);
        engine.set_resource_inheritability(cache_key, block_name, true);

        Ok(found)
    }
}

impl FormRendererEngineInterface for TwigRendererEngine {
    type Resource = Rc<BlockChain>;
    type Error = EngineError;

    fn set_theme(
        &self,
        view: &FormViewRef,
        themes: Value,
        use_default_themes: bool,
    ) -> Result<(), EngineError> {
        self.chains.borrow_mut().remove(&cache_key(view)?);

        Ok(self.engine.set_theme(view, themes, use_default_themes)?)
    }

    fn get_resource_for_block_name(
        &self,
        view: &FormViewRef,
        block_name: &str,
    ) -> Result<Option<Rc<BlockChain>>, EngineError> {
        self.engine
            .get_resource_for_block_name(self, view, block_name)
    }

    fn get_resource_for_block_name_hierarchy(
        &self,
        view: &FormViewRef,
        block_name_hierarchy: &[String],
        hierarchy_level: usize,
    ) -> Result<Option<Rc<BlockChain>>, EngineError> {
        Ok(self
            .find_hierarchy_level(view, block_name_hierarchy, hierarchy_level)?
            .map(|(chain, _)| chain))
    }

    fn get_resource_hierarchy_level(
        &self,
        view: &FormViewRef,
        block_name_hierarchy: &[String],
        hierarchy_level: usize,
    ) -> Result<Option<usize>, EngineError> {
        Ok(self
            .find_hierarchy_level(view, block_name_hierarchy, hierarchy_level)?
            .map(|(_, level)| level))
    }

    /// `renderBlock($view, $resource, $blockName, $variables)`: the
    /// output of the chain's block. Output that is not UTF-8 is replaced
    /// with U+FFFD, as the renderer returns a Rust string.
    fn render_block(
        &self,
        view: &FormViewRef,
        resource: &Rc<BlockChain>,
        block_name: &str,
        variables: PhpArray,
    ) -> Result<String, EngineError> {
        let _ = view;
        let env = self.environment()?;
        let html = resource.render_block(&env, block_name.as_bytes(), variables)?;
        Ok(String::from_utf8_lossy(&html).into_owned())
    }
}
