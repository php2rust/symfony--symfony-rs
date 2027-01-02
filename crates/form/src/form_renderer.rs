//! Port of Symfony\Component\Form\FormRenderer.php and
//! FormRendererInterface.php.
//!
//! `encodeCurrency()` (an internal helper of the Twig bridge's `MoneyType`
//! blocks) belongs to the Twig bridge here.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form FormRenderer.php FormRendererInterface.php

use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard, PoisonError};

use php2rs_compatibility_tools::value::{Key, PhpArray, Thrown, Value};
use symfony_security_csrf::CsrfTokenManagerRef;

use crate::exception::{Class, Error};
use crate::form_renderer_engine_interface::FormRendererEngineInterface;
use crate::form_view::FormViewRef;
use crate::php;

/// `FormRenderer::CACHE_KEY_VAR`.
pub const CACHE_KEY_VAR: &str = "unique_block_prefix";

/// The state of a renderer's recursive calls.
#[derive(Debug, Default)]
struct State {
    /// By block name suffix and view.
    block_name_hierarchy_map: HashMap<(String, usize), Vec<String>>,
    hierarchy_level_map: HashMap<(String, usize), usize>,
    variable_stack: HashMap<usize, Vec<PhpArray>>,
}

/// `FormRenderer`: renders form views with a renderer engine.
#[derive(Debug)]
pub struct FormRenderer<E> {
    engine: E,
    csrf_token_manager: Option<CsrfTokenManagerRef>,
    state: Mutex<State>,
}

/// An exception of this component, as the engine's error type.
fn fail<T, X: From<Error>>(class: Class, message: impl Into<String>) -> Result<T, X> {
    Err(X::from(Error::new(class, message)))
}

/// `$view->vars[$name]` as a string.
fn string_var(view: &FormViewRef, name: &str) -> Result<String, Error> {
    Ok(php::string_cast(&view.var(name))?
        .to_string_lossy()
        .into_owned())
}

/// `spl_object_id($view)`.
fn object_id(view: &FormViewRef) -> usize {
    std::sync::Arc::as_ptr(view).addr()
}

/// `$view->vars['block_prefixes']` as strings.
fn block_prefixes(view: &FormViewRef) -> Result<Vec<String>, Error> {
    let Value::Array(prefixes) = view.var("block_prefixes") else {
        return Ok(Vec::new());
    };
    prefixes
        .values()
        .map(|prefix| Ok(php::string_cast(prefix)?.to_string_lossy().into_owned()))
        .collect()
}

/// Merges the passed with the existing `attr` and `label_attr`, then
/// `array_replace($scopeVariables, $variables)`.
///
/// A passed value that is not an array gives the `\TypeError` of
/// `array_replace()`.
fn merge_variables(scope_variables: &PhpArray, mut variables: PhpArray) -> Result<PhpArray, Error> {
    for name in ["attr", "label_attr"] {
        let key = Key::from(name);
        // Merge the passed with the existing attributes
        let (scope, passed) = match (scope_variables.get(&key), variables.get(&key)) {
            // `isset()` is false for null
            (None | Some(Value::Null), _) | (_, None | Some(Value::Null)) => continue,
            (Some(Value::Array(scope)), Some(Value::Array(passed))) => (scope, passed),
            (Some(Value::Array(_)), Some(other)) => return Err(not_an_array(2, other)),
            (Some(other), _) => return Err(not_an_array(1, other)),
        };
        let merged = php::array_replace(scope, &[passed]);
        variables.insert(key, Value::from(merged));
    }

    // Do not use array_replace_recursive(), otherwise array variables
    // cannot be overwritten
    Ok(php::array_replace(scope_variables, &[&variables]))
}

/// The `\TypeError` of `array_replace()` for its argument `position`.
fn not_an_array(position: u8, given: &Value) -> Error {
    let name = if position == 1 { " ($array)" } else { "" };
    Error::php(Thrown::new(
        "TypeError",
        format!(
            "array_replace(): Argument #{position}{name} must be of type array, {} given",
            given.debug_type()
        ),
        0,
    ))
}

impl<E: FormRendererEngineInterface> FormRenderer<E> {
    /// `new FormRenderer($engine)`.
    pub fn new(engine: E) -> Self {
        Self::with_csrf_token_manager(engine, None)
    }

    /// `new FormRenderer($engine, $csrfTokenManager)`.
    pub fn with_csrf_token_manager(
        engine: E,
        csrf_token_manager: Option<CsrfTokenManagerRef>,
    ) -> Self {
        Self {
            engine,
            csrf_token_manager,
            state: Mutex::new(State::default()),
        }
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// `getEngine()`.
    pub const fn get_engine(&self) -> &E {
        &self.engine
    }

    /// `setTheme($view, $themes, $useDefaultThemes)`.
    ///
    /// # Errors
    ///
    /// What the engine throws.
    pub fn set_theme(
        &self,
        view: &FormViewRef,
        themes: Value,
        use_default_themes: bool,
    ) -> Result<(), E::Error> {
        self.engine.set_theme(view, themes, use_default_themes)
    }

    /// `renderCsrfToken($tokenId)`: the value of the token manager's
    /// token `token_id`.
    ///
    /// # Errors
    ///
    /// A `BadMethodCallException` without a CSRF token manager, or what
    /// the token manager throws.
    pub fn render_csrf_token(&self, token_id: &str) -> Result<String, Error> {
        let Some(csrf_token_manager) = &self.csrf_token_manager else {
            return Err(Error::new(
                Class::BadMethodCall,
                "CSRF tokens can only be generated if a CsrfTokenManagerInterface is injected in FormRenderer::__construct(). Try running \"composer require symfony/security-csrf\".",
            ));
        };

        csrf_token_manager
            .get_token(token_id)
            .map(|token| token.get_value().to_owned())
            .map_err(|e| crate::extension::csrf::event_listener::csrf_error(&e))
    }

    /// The variables of a block of `view`: the current scope of the view
    /// (its variables on the first call) merged with `variables`. Also
    /// whether this call opened the scope.
    fn enter_scope(
        &self,
        view_cache_key: usize,
        view: &FormViewRef,
        variables: PhpArray,
    ) -> Result<(PhpArray, bool), Error> {
        let mut state = self.state();
        // The variables are cached globally for a view (instead of for the
        // current suffix)
        let (scope_variables, var_init) = match state.variable_stack.get(&view_cache_key) {
            // Reuse the current scope and merge it with the explicitly passed variables
            Some(stack) => (stack.last().cloned().unwrap_or_default(), false),
            None => {
                // The default variable scope contains all view variables, merged with
                // the variables passed explicitly to the helper
                (view.vars(), true)
            }
        };
        let variables = merge_variables(&scope_variables, variables)?;
        state
            .variable_stack
            .entry(view_cache_key)
            .or_default()
            .push(variables.clone());
        Ok((variables, var_init))
    }

    /// Clears the stack of a view after a block.
    fn leave_scope(&self, view_cache_key: usize, var_init: bool) {
        let mut state = self.state();
        if let Some(stack) = state.variable_stack.get_mut(&view_cache_key) {
            stack.pop();
        }
        if var_init {
            state.variable_stack.remove(&view_cache_key);
        }
    }

    /// `renderBlock($view, $blockName, $variables)`.
    ///
    /// # Errors
    ///
    /// A `LogicException` when no resource has the block, and what the
    /// engine throws.
    pub fn render_block(
        &self,
        view: &FormViewRef,
        block_name: &str,
        variables: PhpArray,
    ) -> Result<String, E::Error> {
        let Some(resource) = self.engine.get_resource_for_block_name(view, block_name)? else {
            return fail(
                Class::Logic,
                format!("No block \"{block_name}\" found while rendering the form."),
            );
        };

        let view_cache_key = object_id(view);
        let (variables, var_init) = self.enter_scope(view_cache_key, view, variables)?;

        // Do the rendering
        let html = self
            .engine
            .render_block(view, &resource, block_name, variables);

        // Clear the stack
        self.leave_scope(view_cache_key, var_init);

        html
    }

    /// `searchAndRenderBlock($view, $blockNameSuffix, $variables)`.
    ///
    /// # Errors
    ///
    /// A `BadMethodCallException` for a row or widget rendered before, a
    /// `LogicException` when no block of the hierarchy exists, and what
    /// the engine throws.
    #[expect(
        clippy::too_many_lines,
        clippy::single_match_else,
        reason = "one PHP method; the match keeps the upstream RECURSIVE/INITIAL CALL comments"
    )]
    pub fn search_and_render_block(
        &self,
        view: &FormViewRef,
        block_name_suffix: &str,
        variables: PhpArray,
    ) -> Result<String, E::Error> {
        let render_only_once = block_name_suffix == "row" || block_name_suffix == "widget";

        if render_only_once && view.is_rendered() {
            // This is not allowed, because it would result in rendering same IDs multiple times, which is not valid.
            return fail(
                Class::BadMethodCall,
                format!(
                    "Field \"{}\" has already been rendered, save the result of previous render call to a variable and output that instead.",
                    string_var(view, "name")?
                ),
            );
        }

        // The cache key for storing the variables and types
        let view_cache_key = object_id(view);
        let view_and_suffix_cache_key = (block_name_suffix.to_owned(), view_cache_key);

        // The block hierarchies of the templates: see upstream's comment. A
        // block that calls searchAndRenderBlock() again for the same view
        // and suffix resumes with the parent type in the hierarchy.
        let known = {
            let state = self.state();
            state
                .block_name_hierarchy_map
                .get(&view_and_suffix_cache_key)
                .cloned()
                .zip(
                    state
                        .hierarchy_level_map
                        .get(&view_and_suffix_cache_key)
                        .copied(),
                )
        };
        let previous_hierarchy_level = known.as_ref().map(|(_, level)| *level);
        let (block_name_hierarchy, hierarchy_level) = match known {
            // RECURSIVE CALL
            Some((hierarchy, level)) => {
                let Some(level) = level.checked_sub(1) else {
                    return fail(
                        Class::Logic,
                        format!(
                            "Unable to render the form as none of the following blocks exist: \"{}\".",
                            hierarchy
                                .iter()
                                .rev()
                                .cloned()
                                .collect::<Vec<_>>()
                                .join("\", \"")
                        ),
                    );
                };
                (hierarchy, level)
            }
            // INITIAL CALL
            // Calculate the hierarchy of template blocks and start on
            // the bottom level of the hierarchy (= "_<id>_<section>" block)
            None => {
                let hierarchy: Vec<String> = block_prefixes(view)?
                    .into_iter()
                    .map(|prefix| format!("{prefix}_{block_name_suffix}"))
                    .collect();
                let Some(level) = hierarchy.len().checked_sub(1) else {
                    return fail(
                        Class::Logic,
                        "Unable to render the form as none of the following blocks exist: \"\".",
                    );
                };
                (hierarchy, level)
            }
        };

        // Load the resource where this block can be found
        let resource = self.engine.get_resource_for_block_name_hierarchy(
            view,
            &block_name_hierarchy,
            hierarchy_level,
        )?;

        // Update the current hierarchy level to the one at which the resource was
        // found. For example, if looking for "choice_widget", but only a resource
        // is found for its parent "form_widget", then the level is updated here
        // to the parent level.
        let hierarchy_level = self
            .engine
            .get_resource_hierarchy_level(view, &block_name_hierarchy, hierarchy_level)?
            // `$blockNameHierarchy[false]` is `$blockNameHierarchy[0]`.
            .unwrap_or(0);

        // The actually existing block name in $resource
        let block_name = block_name_hierarchy[hierarchy_level].clone();

        // Escape if no resource exists for this block
        let Some(resource) = resource else {
            let reversed = block_name_hierarchy
                .iter()
                .rev()
                .cloned()
                .collect::<Vec<_>>()
                .join("\", \"");
            let mut unique = block_name_hierarchy.clone();
            unique.sort();
            unique.dedup();
            if unique.len() != block_name_hierarchy.len() {
                return fail(
                    Class::Logic,
                    format!(
                        "Unable to render the form because the block names array contains duplicates: \"{reversed}\"."
                    ),
                );
            }

            return fail(
                Class::Logic,
                format!(
                    "Unable to render the form as none of the following blocks exist: \"{reversed}\"."
                ),
            );
        };

        let (variables, var_init) = self.enter_scope(view_cache_key, view, variables)?;

        // In order to make recursive calls possible, we need to store the block hierarchy,
        // the current level of the hierarchy and the variables so that this method can
        // resume rendering one level higher of the hierarchy when it is called recursively.
        //
        // We need to store these values in maps (associative arrays) because within a
        // call to widget() another call to widget() can be made, but for a different view
        // object. These nested calls should not override each other.
        {
            let mut state = self.state();
            state
                .block_name_hierarchy_map
                .insert(view_and_suffix_cache_key.clone(), block_name_hierarchy);
            state
                .hierarchy_level_map
                .insert(view_and_suffix_cache_key.clone(), hierarchy_level);
        }

        // Do the rendering
        let html = self
            .engine
            .render_block(view, &resource, &block_name, variables);

        // Clear the stack
        self.leave_scope(view_cache_key, var_init);

        {
            let mut state = self.state();
            if let Some(previous_hierarchy_level) = previous_hierarchy_level {
                // Let the calling block resume from its own level if it renders the same block again
                state
                    .hierarchy_level_map
                    .insert(view_and_suffix_cache_key, previous_hierarchy_level);
            } else {
                // Clear the caches if they were filled for the first time within
                // this function call
                state
                    .block_name_hierarchy_map
                    .remove(&view_and_suffix_cache_key);
                state.hierarchy_level_map.remove(&view_and_suffix_cache_key);
            }
        }

        let html = html?;

        if render_only_once {
            view.set_rendered();
        }

        Ok(html)
    }

    /// `humanize($text)`.
    #[expect(clippy::unused_self, reason = "an instance method in PHP")]
    pub fn humanize(&self, text: &str) -> String {
        humanize(text)
    }
}

/// `FormRendererInterface`, as far as code outside the renderer calls it
/// through the interface: the `ViolationMapper` humanizes labels.
pub trait FormRendererInterface: Send + Sync {
    /// `humanize($text)`.
    fn humanize(&self, text: &str) -> String;
}

impl<E: FormRendererEngineInterface + Send + Sync> FormRendererInterface for FormRenderer<E> {
    fn humanize(&self, text: &str) -> String {
        humanize(text)
    }
}

/// `ucfirst(strtolower(trim(preg_replace(['/([A-Z])/', '/[_\s]+/'],
/// ['_$1', ' '], $text))))`.
pub fn humanize(text: &str) -> String {
    let mut underscored = String::with_capacity(text.len());
    for c in text.chars() {
        if c.is_ascii_uppercase() {
            underscored.push('_');
        }
        underscored.push(c);
    }
    // PCRE's \s without the u flag: space, \t, \n, \v, \f and \r.
    let is_separator =
        |c: char| c == '_' || matches!(c, ' ' | '\t' | '\n' | '\x0B' | '\x0C' | '\r');
    let mut spaced = String::with_capacity(underscored.len());
    let mut after_separator = false;
    for c in underscored.chars() {
        if is_separator(c) {
            if !after_separator {
                spaced.push(' ');
            }
            after_separator = true;
        } else {
            spaced.push(c);
            after_separator = false;
        }
    }
    let trimmed = spaced.trim_matches(|c| matches!(c, ' ' | '\t' | '\n' | '\r' | '\0' | '\x0B'));
    let lower = trimmed.to_ascii_lowercase();
    let mut chars = lower.chars();
    chars.next().map_or_else(String::new, |first| {
        first.to_ascii_uppercase().to_string() + chars.as_str()
    })
}
