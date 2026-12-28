//! Port of Symfony\Bundle\TwigBundle\Tests\Functional\LazyExtensionTest.php,
//! on the kernel of `functional.rs`, with what PHP gave
//! (`data/functional.json`).
//!
//! The strings upstream gives `createTemplate()` are template files, since
//! twig-rs compiles templates at build time. `TwigBundle` makes an
//! extension with dependencies lazy, and a thread's environment creates its
//! lazy extensions when it is built, at the first render: so the kernel's
//! `ExtensionWithDependency` and its dependency exist after the first
//! template, where PHP creates them at the first call of the function. The
//! extensions whose callables are declared with attributes are runtimes,
//! created at the first call as in PHP. `AttributeExtension` is final in this Twig, so
//! the data set of its subclass does not exist.
//!
//! Upstream: symfony/twig-bundle Tests/Functional/LazyExtensionTest.php

#![expect(
    clippy::disallowed_types,
    reason = "twig's environment takes its extensions as Rc"
)]

use std::any::Any;
use std::rc::Rc;
use std::sync::atomic::Ordering;

use php2rs_compatibility_tools::value::Value;
use php2rs_compatibility_tools::value::value::same_object;
use symfony_dependency_injection::kernel::KernelInterface as _;
use symfony_twig_bridge::service::ExtensionObject;
use twig::extension::Extension;
use twig::runtime::{Call, R};

use crate::functional::{
    DATA, NAMESPACE, Test, call, call_runtime, class_of, service, with_kernel,
};

/// The extension of `ExtensionWithDependency`.
struct ExtensionWithDependency {
    class: String,
    dependency: Value,
}

impl Extension for ExtensionWithDependency {
    fn name(&self) -> &str {
        &self.class
    }

    fn as_any(&self) -> Option<&dyn Any> {
        Some(self)
    }
}

/// `new ExtensionWithDependency($dependency)`.
pub fn extension(class: &str, dependency: &Value) -> Value {
    let (class, dependency) = (class.to_owned(), dependency.clone());
    ExtensionObject::value(class.clone(), move || {
        let extension: Rc<dyn Extension> = Rc::new(ExtensionWithDependency {
            class: class.clone(),
            dependency: dependency.clone(),
        });
        Ok(extension)
    })
}

/// `ExtensionWithDependency::getValue()`.
pub fn dependency_value(twig: &Call<'_>, _arguments: Vec<Value>) -> R {
    let extension = twig
        .env
        .extension(&format!("{NAMESPACE}ExtensionWithDependency"))?;
    let extension = extension
        .as_any()
        .and_then(|extension| extension.downcast_ref::<ExtensionWithDependency>())
        .ok_or_else(|| twig::Error::logic("not ExtensionWithDependency"))?;
    call(&extension.dependency, "getValue", &[]).map_err(twig::Error::logic)
}

/// `AttributeExtensionWithDependency::getValue()`.
#[expect(
    clippy::needless_pass_by_value,
    reason = "the signature compiled templates call"
)]
pub fn attribute_dependency_value(twig: &Call<'_>, arguments: Vec<Value>) -> R {
    call_runtime(
        twig,
        "AttributeExtensionWithDependency",
        "getValue",
        &arguments,
    )
}

/// `DelegatingAttributeExtensionWithDependency::getValue()`.
#[expect(
    clippy::needless_pass_by_value,
    reason = "the signature compiled templates call"
)]
pub fn delegating_dependency_value(twig: &Call<'_>, arguments: Vec<Value>) -> R {
    call_runtime(
        twig,
        "DelegatingAttributeExtensionWithDependency",
        "getValue",
        &arguments,
    )
}

#[rstest::rstest]
#[case::extension("ExtensionWithDependency", "dependency_value")]
#[case::attributes("AttributeExtensionWithDependency", "attribute_dependency_value")]
#[case::delegating(
    "DelegatingAttributeExtensionWithDependency",
    "delegating_dependency_value"
)]
fn testExtensionDependenciesAreCreatedOnFirstUse(#[case] name: &str, #[case] function: &str) {
    let expected = &DATA["tests"]["LazyExtensionTest"][name];
    let class = format!("{NAMESPACE}{name}");
    with_kernel(Test::LazyExtension, function, |kernel| {
        kernel.boot().expect("boot");
        let instances = || {
            kernel
                .subclass()
                .subclass()
                .instances
                .load(Ordering::Relaxed)
        };
        let twig = service(kernel, "twig_test");
        assert_eq!(0, instances());

        let foo = call(&twig, "render", &[Value::from("foo.html.twig")]).expect("foo");
        assert_eq!(Value::from("foo"), foo);
        assert_eq!(expected[0][0], "foo");
        // PHP: 0. The environment, built now, created `ExtensionWithDependency`.
        assert_eq!(1, instances());

        let template = Value::from(format!("{function}.html.twig"));
        let bar = call(&twig, "render", &[template]).expect("bar");
        assert_eq!(Value::from("bar"), bar);
        assert_eq!(expected[1][0], "bar");
        assert_eq!(expected[1][1], instances());

        let get = || call(&twig, "getExtension", &[Value::from(class.as_str())]);
        let extension = get().expect("getExtension");
        assert_eq!(expected[2][0], class_of(&extension).as_str());
        let again = get().expect("getExtension");
        assert!(same_object(
            extension.as_object().expect("an object"),
            again.as_object().expect("an object"),
        ));
        assert_eq!(expected[2][1], instances());
    });
}
