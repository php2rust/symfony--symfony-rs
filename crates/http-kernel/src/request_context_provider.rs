//! Port of Symfony\Component\VarDumper\Dumper\ContextProvider\RequestContextProvider.php.
//!
//! It lives here, not in symfony-var-dumper: var-dumper cannot depend on
//! http-foundation, which depends on var-dumper through console.
//! `spl_object_id($request)` is the request's address while it lives.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/var-dumper Dumper/ContextProvider/RequestContextProvider.php

use std::sync::Mutex;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_http_foundation::request_stack::RequestStack;
use symfony_var_dumper::caster::reflection_caster::unset_closure_file_info_casters;
use symfony_var_dumper::cloner::var_cloner::VarCloner;
use symfony_var_dumper::dumper::context_provider::ContextProviderInterface;
use symfony_var_dumper::dumper::context_provider::cli_context_provider::{
    float_string, request_time_float, xxh128,
};

/// `RequestContextProvider`.
pub struct RequestContextProvider {
    request_stack: RequestStack,
    cloner: Mutex<VarCloner>,
}

impl std::fmt::Debug for RequestContextProvider {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RequestContextProvider")
            .field("request_stack", &self.request_stack)
            .finish_non_exhaustive()
    }
}

impl RequestContextProvider {
    /// `new RequestContextProvider($requestStack)`: a cloner that keeps no
    /// items and leaves out closures' file and line.
    pub fn new(request_stack: RequestStack) -> Self {
        let mut cloner = VarCloner::new(None);
        cloner.set_max_items(0);
        cloner.add_casters(unset_closure_file_info_casters());
        Self {
            request_stack,
            cloner: Mutex::new(cloner),
        }
    }
}

impl ContextProviderInterface for RequestContextProvider {
    fn class(&self) -> &'static str {
        "Symfony\\Component\\VarDumper\\Dumper\\ContextProvider\\RequestContextProvider"
    }

    fn get_context(&self) -> Option<PhpArray> {
        let request = self.request_stack.get_current_request()?;
        let (uri, method, controller, id) = request.with_mut(|r| {
            let id = std::ptr::from_ref(&*r).addr();
            (
                r.get_uri().ok(),
                r.get_method().ok(),
                r.attributes().get("_controller", Value::Null),
                id,
            )
        });
        let controller = if controller.is_truthy() {
            use symfony_var_dumper::cloner::abstract_cloner::ClonerInterface as _;
            let data = self
                .cloner
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .clone_var(&controller);
            data.to_value()
        } else {
            controller
        };
        let mut context = PhpArray::new();
        context.insert("uri", uri.map_or(Value::Null, Value::String));
        context.insert("method", method.map_or(Value::Null, Value::String));
        context.insert("controller", controller);
        context.insert(
            "identifier",
            Value::from(
                xxh128(format!("{id}@{}", float_string(request_time_float())).as_bytes()).as_str(),
            ),
        );
        Some(context)
    }
}
