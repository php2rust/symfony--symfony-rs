//! The constructors of the HTTP cache services of `FrameworkBundle`
//! (`Resources/config/services.php`): `http_cache.store` and `http_cache`.
//! The cache is an `HttpKernelInterface` over the `kernel` service.
//!
//! Upstream: none

use std::sync::Arc;

use php_value::{PhpArray, PhpString, Value};
use symfony_dependency_injection::bundle_support::service::{
    Service, add_class, argument, string_argument, type_error, typed_argument,
};
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry, MethodMetadata};
use symfony_dependency_injection::{Error, ErrorKind, Result};
use symfony_http_foundation::request::Request;
use symfony_http_kernel::exception::{Throwable, to_thrown};
use symfony_http_kernel::http_cache::esi::Esi;
use symfony_http_kernel::http_cache::ssi::Ssi;
use symfony_http_kernel::http_cache::store::Store;
use symfony_http_kernel::http_cache::store_interface::StoreInterface;
use symfony_http_kernel::http_cache::surrogate_interface::SurrogateInterface;
use symfony_http_kernel::kernel::{HttpKernelObject, kernel_of};

use crate::http_cache::{CLASS, Cache, HttpCache};

const STORE: &str = "Symfony\\Component\\HttpKernel\\HttpCache\\Store";
const STORE_INTERFACE: &str = "Symfony\\Component\\HttpKernel\\HttpCache\\StoreInterface";
const ESI: &str = "Symfony\\Component\\HttpKernel\\HttpCache\\Esi";
const SSI: &str = "Symfony\\Component\\HttpKernel\\HttpCache\\Ssi";
const SURROGATE_INTERFACE: &str = "Symfony\\Component\\HttpKernel\\HttpCache\\SurrogateInterface";
const REQUEST: &str = "Symfony\\Component\\HttpFoundation\\Request";

fn error(e: &Throwable) -> Error {
    let thrown = to_thrown(e.as_ref());
    Error::new(
        ErrorKind::Other(thrown.class.clone()),
        thrown.message.to_string_lossy(),
    )
}

/// A surrogate as an object of `class`.
fn surrogate(class: &str, surrogate: Arc<dyn SurrogateInterface>) -> Value {
    Service::new(class, surrogate)
        .implementing(&[SURROGATE_INTERFACE])
        .into_value()
}

/// `new HttpCache($kernel, $cache, $surrogate, $options)`. What follows
/// the options is calls that the container makes for their effect on
/// `Request`.
fn http_cache(arguments: &PhpArray) -> Result<Value> {
    let kernel = typed_argument(
        arguments,
        CLASS,
        (0, "kernel"),
        "Symfony\\Component\\HttpKernel\\KernelInterface",
        kernel_of,
    )?;
    let given = argument(arguments, 1, "cache");
    let cache = match Service::<Arc<Store>>::of(&given) {
        Some(store) => Cache::Store(Arc::clone(store) as Arc<dyn StoreInterface>),
        None if matches!(given, Value::Object(_)) => {
            return Err(type_error(
                CLASS,
                1,
                "cache",
                "Symfony\\Component\\HttpKernel\\HttpCache\\StoreInterface|string|null",
                &given,
            ));
        }
        None => Cache::Dir(string_argument(arguments, 1, "cache")),
    };
    let surrogate = match argument(arguments, 2, "surrogate") {
        Value::Null => None,
        given => Some(
            Service::<Arc<dyn SurrogateInterface>>::of(&given)
                .cloned()
                .ok_or_else(|| {
                    type_error(
                        CLASS,
                        2,
                        "surrogate",
                        &format!("?{SURROGATE_INTERFACE}"),
                        &given,
                    )
                })?,
        ),
    };
    let options = argument(arguments, 3, "options").as_array().cloned();
    let cache = HttpCache::create(kernel, cache, surrogate, options).map_err(|e| error(&e))?;
    Ok(HttpKernelObject::terminable(CLASS, cache).into_value())
}

/// Declares to `registry` the constructors of the cache, its store and
/// the surrogates, and the static methods of `Request` that the arguments
/// of `http_cache` call.
pub fn register_classes(registry: &mut ClassRegistry) {
    add_class(registry, STORE, &[STORE_INTERFACE], |arguments| {
        let root = string_argument(arguments, 0, "root").unwrap_or_default();
        let store = Store::new(root, None).map_err(|e| error(&e))?;
        Ok(Service::new(STORE, Arc::new(store))
            .implementing(&[STORE_INTERFACE])
            .with_methods(&["clear"], |store, name, _| {
                name.eq_ignore_ascii_case("clear").then(|| {
                    store
                        .clear()
                        .map(|()| Value::Null)
                        .map_err(|e| to_thrown(e.as_ref()))
                })
            })
            .into_value())
    });
    add_class(registry, ESI, &[SURROGATE_INTERFACE], |_| {
        Ok(surrogate(ESI, Arc::new(Esi::new())))
    });
    add_class(registry, SSI, &[SURROGATE_INTERFACE], |_| {
        Ok(surrogate(SSI, Arc::new(Ssi::new())))
    });
    add_class(registry, CLASS, &[], http_cache);

    let request = registry
        .class(REQUEST)
        .map_or_else(|| ClassMetadata::class(REQUEST), |class| (*class).clone())
        .with_method(
            MethodMetadata::public("enableHttpMethodParameterOverride")
                .with_static(true)
                .with_implementation(|_| {
                    Request::enable_http_method_parameter_override();
                    Ok(Value::Null)
                }),
        )
        .with_method(
            MethodMetadata::public("setAllowedHttpMethodOverride")
                .with_static(true)
                .with_implementation(|arguments| {
                    let methods = argument(arguments, 0, "methods");
                    let methods: Option<Vec<PhpString>> = methods
                        .as_array()
                        .map(|methods| methods.values().filter_map(Value::to_php_string).collect());
                    Request::set_allowed_http_method_override(methods)
                        .map_err(|e| Error::invalid_argument(e.to_string()))?;
                    Ok(Value::Null)
                }),
        );
    registry.add_class(request);
}
