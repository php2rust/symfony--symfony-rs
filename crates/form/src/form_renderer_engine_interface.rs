//! Port of Symfony\Component\Form\FormRendererEngineInterface.php.
//!
//! A resource is what the engine renders a block from (a Twig template
//! for the Twig engine): the engine's own type, [`Self::Resource`].
//! PHP's `false` for "no resource" is `None`, and so is the hierarchy
//! level `false`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form FormRendererEngineInterface.php

use php2rs_compatibility_tools::value::{PhpArray, Value};

use crate::exception::Error;
use crate::form_view::FormViewRef;

/// `FormRendererEngineInterface`: adapts a template engine to the form
/// renderer.
pub trait FormRendererEngineInterface {
    /// The type of the resources the engine renders blocks from.
    type Resource: Clone;

    /// What the engine throws: this component's exceptions, and those of
    /// the template engine (a Twig error passes through the renderer as
    /// PHP's exceptions do).
    type Error: From<Error>;

    /// `setTheme($view, $themes, $useDefaultThemes)`.
    ///
    /// # Errors
    ///
    /// A view without the `cache_key` variable.
    fn set_theme(
        &self,
        view: &FormViewRef,
        themes: Value,
        use_default_themes: bool,
    ) -> Result<(), Self::Error>;

    /// `getResourceForBlockName($view, $blockName)`.
    ///
    /// # Errors
    ///
    /// What loading the resources throws.
    fn get_resource_for_block_name(
        &self,
        view: &FormViewRef,
        block_name: &str,
    ) -> Result<Option<Self::Resource>, Self::Error>;

    /// `getResourceForBlockNameHierarchy($view, $blockNameHierarchy,
    /// $hierarchyLevel)`.
    ///
    /// # Errors
    ///
    /// What loading the resources throws.
    fn get_resource_for_block_name_hierarchy(
        &self,
        view: &FormViewRef,
        block_name_hierarchy: &[String],
        hierarchy_level: usize,
    ) -> Result<Option<Self::Resource>, Self::Error>;

    /// `getResourceHierarchyLevel($view, $blockNameHierarchy,
    /// $hierarchyLevel)`.
    ///
    /// # Errors
    ///
    /// What loading the resources throws.
    fn get_resource_hierarchy_level(
        &self,
        view: &FormViewRef,
        block_name_hierarchy: &[String],
        hierarchy_level: usize,
    ) -> Result<Option<usize>, Self::Error>;

    /// `renderBlock($view, $resource, $blockName, $variables)`.
    ///
    /// # Errors
    ///
    /// What rendering throws.
    fn render_block(
        &self,
        view: &FormViewRef,
        resource: &Self::Resource,
        block_name: &str,
        variables: PhpArray,
    ) -> Result<String, Self::Error>;
}
