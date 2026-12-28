//! Port of Tests/Fixtures/DummyFormRendererEngine.php.
//!
//! Upstream: symfony/form Tests/Fixtures/DummyFormRendererEngine.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_form::abstract_renderer_engine::{AbstractRendererEngine, ResourceLoader};
use php2rs_rustfony_form::exception::Error;
use php2rs_rustfony_form::form_renderer_engine_interface::FormRendererEngineInterface;
use php2rs_rustfony_form::form_view::FormViewRef;

/// `DummyFormRendererEngine`: renders every block as `''`.
#[derive(Debug)]
pub struct DummyFormRendererEngine {
    engine: AbstractRendererEngine<()>,
}

impl Default for DummyFormRendererEngine {
    fn default() -> Self {
        Self {
            engine: AbstractRendererEngine::new(Vec::new()),
        }
    }
}

/// `loadResourceForBlockName()`: always `true`.
struct Loader;

impl ResourceLoader<()> for Loader {
    type Error = Error;

    fn load_resource_for_block_name(
        &self,
        _engine: &AbstractRendererEngine<()>,
        _cache_key: &str,
        _view: &FormViewRef,
        _block_name: &str,
    ) -> Result<bool, Error> {
        Ok(true)
    }
}

impl FormRendererEngineInterface for DummyFormRendererEngine {
    type Resource = ();
    type Error = Error;

    fn set_theme(
        &self,
        view: &FormViewRef,
        themes: Value,
        use_default_themes: bool,
    ) -> Result<(), Error> {
        self.engine.set_theme(view, themes, use_default_themes)
    }

    fn get_resource_for_block_name(
        &self,
        view: &FormViewRef,
        block_name: &str,
    ) -> Result<Option<()>, Error> {
        self.engine
            .get_resource_for_block_name(&Loader, view, block_name)
    }

    fn get_resource_for_block_name_hierarchy(
        &self,
        view: &FormViewRef,
        block_name_hierarchy: &[String],
        hierarchy_level: usize,
    ) -> Result<Option<()>, Error> {
        self.engine.get_resource_for_block_name_hierarchy(
            &Loader,
            view,
            block_name_hierarchy,
            hierarchy_level,
        )
    }

    fn get_resource_hierarchy_level(
        &self,
        view: &FormViewRef,
        block_name_hierarchy: &[String],
        hierarchy_level: usize,
    ) -> Result<Option<usize>, Error> {
        self.engine.get_resource_hierarchy_level(
            &Loader,
            view,
            block_name_hierarchy,
            hierarchy_level,
        )
    }

    fn render_block(
        &self,
        _view: &FormViewRef,
        _resource: &(),
        _block_name: &str,
        _variables: PhpArray,
    ) -> Result<String, Error> {
        Ok(String::new())
    }
}
