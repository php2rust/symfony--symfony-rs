//! `TwigBundle` (no upstream test): `build()` adds the bundle's passes
//! where upstream's does, and the bundle's extension is `TwigExtension`.
//!
//! Upstream: none

use php2rs_rustfony_twig_bundle::TwigBundle;
use php2rs_rustfony_twig_bundle::dependency_injection::compiler::{
    AttributeExtensionPass, ExtensionPass, LazyExtensionPass, RuntimeLoaderPass, SafeClassPass,
    TwigEnvironmentPass, TwigLoaderPass,
};
use php2rs_rustfony_twig_bundle::dependency_injection::twig_extension;
use symfony_dependency_injection::ContainerBuilder;
use symfony_dependency_injection::kernel::BundleInterface;

fn classes(passes: &[symfony_dependency_injection::compiler::Pass]) -> Vec<String> {
    passes
        .iter()
        .map(symfony_dependency_injection::compiler::Pass::class)
        .collect()
}

#[test]
fn build_adds_the_passes_in_upstream_order() {
    let mut container = ContainerBuilder::new();
    let config = container.get_compiler_pass_config();
    let before_optimization = classes(&config.get_before_optimization_passes());
    let before_removing = classes(&config.get_before_removing_passes());

    TwigBundle::new().build(&mut container).unwrap();

    let config = container.get_compiler_pass_config();
    let added: Vec<String> = classes(&config.get_before_optimization_passes())
        .into_iter()
        .filter(|c| !before_optimization.contains(c))
        .collect();
    // ExtensionPass first (priority 10), then the priority-0 passes in
    // the order they were added.
    assert_eq!(
        vec![
            ExtensionPass::CLASS.to_owned(),
            AttributeExtensionPass::CLASS.to_owned(),
            TwigEnvironmentPass::CLASS.to_owned(),
            TwigLoaderPass::CLASS.to_owned(),
        ],
        added
    );
    let added: Vec<String> = classes(&config.get_before_removing_passes())
        .into_iter()
        .filter(|c| !before_removing.contains(c))
        .collect();
    assert_eq!(
        vec![
            SafeClassPass::CLASS.to_owned(),
            LazyExtensionPass::CLASS.to_owned(),
            RuntimeLoaderPass::CLASS.to_owned(),
        ],
        added
    );
}

#[test]
fn the_container_extension_is_twig_extension() {
    let bundle = TwigBundle::new();
    assert_eq!("TwigBundle", bundle.get_name());
    let extension = bundle.get_container_extension().unwrap().unwrap();
    assert_eq!(twig_extension::CLASS, extension.class());
    assert_eq!("twig", extension.get_alias());
}
