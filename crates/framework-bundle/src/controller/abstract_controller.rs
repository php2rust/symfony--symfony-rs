//! Port of Symfony\Bundle\FrameworkBundle\Controller\AbstractController.php:
//! shortcuts for controllers (URLs, redirects, forwards, JSON and file
//! responses, flash messages, security checks, templates, forms, CSRF
//! tokens, links), over the services of a service locator.
//!
//! The locator's services are PHP values. A service with a Rust interface
//! is read with that interface's reader: the HTTP kernel
//! ([`HttpKernelObject`]), the request stack ([`RequestStackObject`]),
//! the token storage ([`token_storage_of`]), the authorization checker
//! ([`authorization_checker_of`]), the CSRF token manager
//! ([`token_manager_of`]), the parameter bag ([`ContainerBagObject`]) and
//! the link serializer ([`HttpHeaderSerializer`]). The router, the
//! serializer, Twig, the form factory and forms are called by method
//! name ([`call_method`]), as PHP calls them.
//!
//! PHP's protected methods are public here: a Rust controller embeds an
//! `AbstractController` and calls them.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle Controller/AbstractController.php

use std::fmt;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{Handle, Key, PhpArray, PhpString, Value};
use symfony_dependency_injection::container_interface::{ContainerInterface, InvalidBehavior};
use symfony_dependency_injection::parameter_bag::container_bag_object::ContainerBagObject;
use symfony_dependency_injection::service_object::call_method;
use symfony_http_foundation::binary_file_response::{self, FileArgument};
use symfony_http_foundation::exception::Error as HttpError;
use symfony_http_foundation::header_bag::{HeaderValues, ResponseHeaderBag};
use symfony_http_foundation::header_utils::DISPOSITION_ATTACHMENT;
use symfony_http_foundation::json_response::{JsonResponse, JsonResponseError};
use symfony_http_foundation::redirect_response::RedirectResponse;
use symfony_http_foundation::request::Duplicate;
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_foundation::request_stack_object::RequestStackObject;
use symfony_http_foundation::response::Response;
use symfony_http_foundation::streamed_response::{self, Callback, CallbackOrChunks};
use symfony_http_kernel::controller::ResponseHandle;
use symfony_http_kernel::exception::{HttpArgs, HttpException, Throwable};
use symfony_http_kernel::http_kernel::HttpKernelInterface;
use symfony_http_kernel::kernel::HttpKernelObject;
use symfony_security_core::authentication::token::storage::token_storage::token_storage_of;
use symfony_security_core::authorization::access_decision::AccessDecision;
use symfony_security_core::authorization::authorization_checker::authorization_checker_of;
use symfony_security_core::exception::{AccessDenied, Class as SecurityClass};
use symfony_security_core::user::UserRef;
use symfony_security_csrf::csrf_token::CsrfToken;
use symfony_security_csrf::values::token_manager_of;
use symfony_web_link::{GenericLinkProvider, HttpHeaderSerializer, Link};

/// `Symfony\Bundle\FrameworkBundle\Controller\AbstractController`.
pub const CLASS: &str = "Symfony\\Bundle\\FrameworkBundle\\Controller\\AbstractController";

/// `Symfony\Component\Form\FormInterface`.
const FORM_INTERFACE: &str = "Symfony\\Component\\Form\\FormInterface";

/// `Symfony\Component\Form\Extension\Core\Type\FormType`.
const FORM_TYPE: &str = "Symfony\\Component\\Form\\Extension\\Core\\Type\\FormType";

/// `Symfony\Component\Form\Flow\Type\FormFlowType`.
const FORM_FLOW_TYPE: &str = "Symfony\\Component\\Form\\Flow\\Type\\FormFlowType";

/// `UrlGeneratorInterface::ABSOLUTE_PATH`.
pub const ABSOLUTE_PATH: i64 = 1;

/// `JsonResponse::DEFAULT_ENCODING_OPTIONS`.
const JSON_DEFAULT_ENCODING_OPTIONS: i64 = JsonResponse::DEFAULT_ENCODING_OPTIONS;

const SECURITY_BUNDLE_MISSING: &str = "The SecurityBundle is not registered in your application. Try running \"composer require symfony/security-bundle\".";

/// What the controller methods throw.
#[derive(Debug)]
pub enum Error {
    /// A `\LogicException`: a service or a component is missing.
    Logic(String),
    /// A dependency injection exception (`ServiceNotFoundException`), or
    /// what a service called by name threw.
    DependencyInjection(symfony_dependency_injection::Error),
    /// A security exception (`AccessDeniedException`).
    Security(symfony_security_core::Error),
    /// An HTTP foundation exception (`FileNotFoundException`, ...).
    HttpFoundation(HttpError),
    /// What another service threw (the HTTP kernel, the CSRF token
    /// manager, `JsonResponse`).
    Thrown(Throwable),
    /// An `HttpException` (`RedirectController` without a target).
    Http(HttpException),
    /// A `\RuntimeException`.
    Runtime(String),
}

impl Error {
    /// The exception's message.
    #[must_use]
    pub fn message(&self) -> String {
        match self {
            Self::Logic(message) | Self::Runtime(message) => message.clone(),
            Self::DependencyInjection(error) => error.message(),
            Self::Security(error) => error.message.clone(),
            Self::HttpFoundation(error) => error.message().to_string_lossy().into_owned(),
            Self::Thrown(error) => error.to_string(),
            Self::Http(error) => error.to_string(),
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message())
    }
}

impl std::error::Error for Error {}

impl From<symfony_dependency_injection::Error> for Error {
    fn from(error: symfony_dependency_injection::Error) -> Self {
        Self::DependencyInjection(error)
    }
}

impl From<symfony_security_core::Error> for Error {
    fn from(error: symfony_security_core::Error) -> Self {
        Self::Security(error)
    }
}

impl From<HttpError> for Error {
    fn from(error: HttpError) -> Self {
        Self::HttpFoundation(error)
    }
}

impl From<symfony_routing::controller::redirect_controller::Error> for Error {
    fn from(error: symfony_routing::controller::redirect_controller::Error) -> Self {
        use symfony_routing::controller::redirect_controller::Error as Redirect;
        match error {
            Redirect::HttpStatus(status) => {
                Self::Http(HttpException::new(status, HttpArgs::default()))
            }
            Redirect::Http(status, e) => Self::Http(HttpException::new(
                status,
                HttpArgs {
                    message: e.message().into(),
                    previous: Some(Arc::new(e)),
                    ..HttpArgs::default()
                },
            )),
            Redirect::Runtime(message) => Self::Runtime(message),
            Redirect::Router(error) => Self::DependencyInjection(error),
            Redirect::HttpFoundation(error) => Self::HttpFoundation(error),
        }
    }
}

impl From<JsonResponseError> for Error {
    fn from(error: JsonResponseError) -> Self {
        Self::Thrown(Arc::new(error))
    }
}

/// What the methods return.
pub type Result<T> = std::result::Result<T, Error>;

fn string(s: impl Into<PhpString>) -> Value {
    Value::String(s.into())
}

/// `$value instanceof FormInterface`.
fn is_form(value: &Value) -> bool {
    value
        .as_object()
        .is_some_and(|object| object.instance_of(FORM_INTERFACE))
}

/// The string a service method returned.
fn string_result(value: &Value) -> PhpString {
    value.to_php_string().unwrap_or_default()
}

/// `AbstractController`: the class of the controller (`static::class`)
/// and its service locator.
#[derive(Clone)]
pub struct AbstractController {
    class: String,
    container: Option<Arc<dyn ContainerInterface>>,
}

impl fmt::Debug for AbstractController {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AbstractController")
            .field("class", &self.class)
            .field("container", &self.container.is_some())
            .finish()
    }
}

#[expect(
    clippy::unused_self,
    reason = "upstream's instance methods; a controller calls them on itself"
)]
impl AbstractController {
    /// A controller of class `class` (`static::class`), with no container
    /// yet.
    #[must_use]
    pub fn new(class: impl Into<String>) -> Self {
        Self {
            class: class.into(),
            container: None,
        }
    }

    /// `static::class`.
    #[must_use]
    pub fn class(&self) -> &str {
        &self.class
    }

    /// `setContainer($container)`: the previous container.
    pub fn set_container(
        &mut self,
        container: Arc<dyn ContainerInterface>,
    ) -> Option<Arc<dyn ContainerInterface>> {
        self.container.replace(container)
    }

    /// `getSubscribedServices()`: each service id and its type (`?` for
    /// optional).
    #[must_use]
    pub fn get_subscribed_services() -> Vec<(&'static str, String)> {
        [
            ("router", "Symfony\\Component\\Routing\\RouterInterface"),
            ("request_stack", "Symfony\\Component\\HttpFoundation\\RequestStack"),
            ("http_kernel", "Symfony\\Component\\HttpKernel\\HttpKernelInterface"),
            ("serializer", "Symfony\\Component\\Serializer\\SerializerInterface"),
            (
                "security.authorization_checker",
                "Symfony\\Component\\Security\\Core\\Authorization\\AuthorizationCheckerInterface",
            ),
            ("twig", "Twig\\Environment"),
            ("form.factory", "Symfony\\Component\\Form\\FormFactoryInterface"),
            (
                "security.token_storage",
                "Symfony\\Component\\Security\\Core\\Authentication\\Token\\Storage\\TokenStorageInterface",
            ),
            (
                "security.csrf.token_manager",
                "Symfony\\Component\\Security\\Csrf\\CsrfTokenManagerInterface",
            ),
            (
                "parameter_bag",
                "Symfony\\Component\\DependencyInjection\\ParameterBag\\ContainerBagInterface",
            ),
            (
                "web_link.http_header_serializer",
                "Symfony\\Component\\WebLink\\HttpHeaderSerializer",
            ),
        ]
        .into_iter()
        .map(|(id, class)| (id, format!("?{class}")))
        .collect()
    }

    /// The container. PHP's typed property throws an `\Error` when it was
    /// never set.
    fn container(&self) -> Result<&Arc<dyn ContainerInterface>> {
        self.container.as_ref().ok_or_else(|| {
            Error::Thrown(Arc::new(symfony_dependency_injection::Error::new(
                symfony_dependency_injection::ErrorKind::Other("Error".to_owned()),
                format!(
                    "Typed property {CLASS}::$container must not be accessed before initialization"
                ),
            )))
        })
    }

    fn has(&self, id: &str) -> Result<bool> {
        Ok(self.container()?.has(id))
    }

    /// `$this->container->get($id)`.
    fn get(&self, id: &str) -> Result<Value> {
        Ok(self
            .container()?
            .get(id, InvalidBehavior::Exception)?
            .unwrap_or(Value::Null))
    }

    /// `getParameter($name)`.
    ///
    /// # Errors
    ///
    /// `ServiceNotFoundException` without a `parameter_bag` service;
    /// what the bag throws.
    pub fn get_parameter(&self, name: &str) -> Result<Value> {
        if !self.has("parameter_bag")? {
            return Err(symfony_dependency_injection::Error::service_not_found(
                "parameter_bag.",
                None,
                Vec::new(),
                Some(format!(
                    "The \"{}::getParameter()\" method is missing a parameter bag to work properly. Did you forget to register your controller as a service subscriber? This can be fixed either by using autoconfiguration or by manually wiring a \"parameter_bag\" in the service locator passed to the controller.",
                    self.class
                )),
            )
            .into());
        }
        let bag = self.get("parameter_bag")?;
        if let Some(bag) = ContainerBagObject::of(&bag) {
            return Ok(bag.get(name)?);
        }
        Ok(call_method(&bag, "get", &[string(name)])?)
    }

    /// `generateUrl($route, $parameters, $referenceType)`.
    ///
    /// # Errors
    ///
    /// What the router throws.
    pub fn generate_url(
        &self,
        route: &str,
        parameters: PhpArray,
        reference_type: i64,
    ) -> Result<PhpString> {
        let router = self.get("router")?;
        let url = call_method(
            &router,
            "generate",
            &[
                string(route),
                Value::Array(parameters),
                Value::Int(reference_type),
            ],
        )?;
        Ok(string_result(&url))
    }

    /// `forward($controller, $path, $query)`: the response of a sub
    /// request to `controller`.
    ///
    /// # Errors
    ///
    /// No current request (PHP's `\Error` on `null`), or what the kernel
    /// throws.
    pub fn forward(
        &self,
        controller: &str,
        mut path: PhpArray,
        query: PhpArray,
    ) -> Result<ResponseHandle> {
        let stack = self.get("request_stack")?;
        let request = RequestStackObject::stack(&stack)
            .and_then(|stack| stack.get_current_request())
            .ok_or_else(|| {
                Error::Logic("Call to a member function duplicate() on null".to_owned())
            })?;
        path.insert(Key::from("_controller"), string(controller));
        let sub_request = request.with_mut(|request| {
            request.duplicate(Duplicate {
                query: Some(query),
                attributes: Some(path),
                ..Duplicate::default()
            })
        })?;

        let kernel = self.get("http_kernel")?;
        let Some(kernel) = HttpKernelObject::from_value(&kernel) else {
            return Err(Error::Logic(format!(
                "Call to undefined method {}::handle()",
                kernel.debug_type()
            )));
        };
        kernel
            .http_kernel()
            .handle(
                &Handle::new(sub_request),
                <dyn HttpKernelInterface>::SUB_REQUEST,
                true,
            )
            .map_err(Error::Thrown)
    }

    /// `redirect($url, $status)`.
    ///
    /// # Errors
    ///
    /// An empty URL or a status that is not a redirect.
    pub fn redirect(&self, url: &str, status: i64) -> Result<RedirectResponse> {
        Ok(RedirectResponse::new(
            url,
            status,
            Vec::<(&str, &str)>::new(),
        )?)
    }

    /// `redirectToRoute($route, $parameters, $status)`.
    ///
    /// # Errors
    ///
    /// What the router throws; see [`Self::redirect`].
    pub fn redirect_to_route(
        &self,
        route: &str,
        parameters: PhpArray,
        status: i64,
    ) -> Result<RedirectResponse> {
        let url = self.generate_url(route, parameters, ABSOLUTE_PATH)?;
        self.redirect(&url.to_string_lossy(), status)
    }

    /// `json($data, $status, $headers, $context)`: with the `serializer`
    /// service when there is one.
    ///
    /// # Errors
    ///
    /// What the serializer throws; data that cannot be encoded.
    pub fn json(
        &self,
        data: Value,
        status: i64,
        headers: Vec<(String, HeaderValues)>,
        context: &PhpArray,
    ) -> Result<JsonResponse> {
        if self.has("serializer")? {
            let mut merged = PhpArray::new();
            merged.insert(
                Key::from("json_encode_options"),
                Value::Int(JSON_DEFAULT_ENCODING_OPTIONS),
            );
            for (key, value) in context.iter() {
                merged.insert(key.clone(), value.clone());
            }
            let serializer = self.get("serializer")?;
            let json = call_method(
                &serializer,
                "serialize",
                &[data, string("json"), Value::Array(merged)],
            )?;
            return Ok(JsonResponse::new(json, status, headers, true)?);
        }

        if data.is_null() {
            return Ok(JsonResponse::from_json_string("null", status, headers)?);
        }

        Ok(JsonResponse::new(data, status, headers, false)?)
    }

    /// `file($file, $fileName, $disposition)`: a `BinaryFileResponse`;
    /// the file's own name when `file_name` is `None`.
    ///
    /// # Errors
    ///
    /// `FileNotFoundException` for a path that is not a file.
    pub fn file(
        &self,
        file: FileArgument,
        file_name: Option<&str>,
        disposition: &str,
    ) -> Result<Response> {
        let mut response = binary_file_response::new(
            file,
            200,
            Vec::<(&str, &str)>::new(),
            true,
            None,
            false,
            true,
        )?;
        let file_name = match file_name {
            Some(name) => name.as_bytes().to_vec(),
            None => response
                .binary_file()
                .map_or_else(Vec::new, |binary| binary.get_file().get_filename().to_vec()),
        };
        response.set_content_disposition(disposition.as_bytes(), &file_name, b"")?;
        Ok(response)
    }

    /// `file($file)` with the default name and disposition (attachment).
    ///
    /// # Errors
    ///
    /// See [`Self::file`].
    pub fn file_attachment(&self, file: FileArgument) -> Result<Response> {
        self.file(file, None, DISPOSITION_ATTACHMENT)
    }

    /// `addFlash($type, $message)`.
    ///
    /// # Errors
    ///
    /// `\LogicException` without a session, or with a session that has no
    /// flash bag.
    pub fn add_flash(&self, kind: &str, message: Value) -> Result<()> {
        let stack = self.get("request_stack")?;
        let session = RequestStackObject::stack(&stack)
            .ok_or_else(|| {
                Error::Logic("Call to a member function getSession() on a non-RequestStack".to_owned())
            })?
            .get_session()
            .map_err(|_| {
                Error::Logic("You cannot use the addFlash method if sessions are disabled. Enable them in \"config/packages/framework.yaml\".".to_owned())
            })?;

        let Some(session) = session.as_flash_bag_aware() else {
            return Err(Error::Logic(format!(
                "You cannot use the addFlash method because class \"{}\" doesn't implement \"Symfony\\Component\\HttpFoundation\\Session\\FlashBagAwareSessionInterface\".",
                // The session's class is not known here: its interface.
                "Symfony\\Component\\HttpFoundation\\Session\\SessionInterface"
            )));
        };

        session.get_flash_bag()?.add(kind, message)?;
        Ok(())
    }

    /// `isGranted($attribute, $subject)`.
    ///
    /// # Errors
    ///
    /// `\LogicException` without the `SecurityBundle`; what the checker
    /// throws.
    pub fn is_granted(&self, attribute: &Value, subject: &Value) -> Result<bool> {
        self.check_granted(attribute, subject, None)
    }

    fn check_granted(
        &self,
        attribute: &Value,
        subject: &Value,
        access_decision: Option<&mut AccessDecision>,
    ) -> Result<bool> {
        if !self.has("security.authorization_checker")? {
            return Err(Error::Logic(SECURITY_BUNDLE_MISSING.to_owned()));
        }
        let checker = self.get("security.authorization_checker")?;
        if let Some(checker) = authorization_checker_of(&checker) {
            return Ok(checker.is_granted(attribute, subject, access_decision)?);
        }
        Ok(call_method(&checker, "isGranted", &[attribute.clone(), subject.clone()])?.is_truthy())
    }

    /// `getAccessDecision($attribute, $subject)`.
    ///
    /// # Errors
    ///
    /// See [`Self::is_granted`].
    pub fn get_access_decision(
        &self,
        attribute: &Value,
        subject: &Value,
    ) -> Result<AccessDecision> {
        let mut access_decision = AccessDecision::default();
        access_decision.is_granted =
            self.check_granted(attribute, subject, Some(&mut access_decision))?;
        Ok(access_decision)
    }

    /// `denyAccessUnlessGranted($attribute, $subject, $message)`: without
    /// a message, the access decision's.
    ///
    /// # Errors
    ///
    /// `AccessDeniedException` (with the attribute, the subject and the
    /// access decision) when access is denied; see [`Self::is_granted`].
    pub fn deny_access_unless_granted(
        &self,
        attribute: &Value,
        subject: &Value,
        message: Option<&str>,
    ) -> Result<()> {
        let access_decision = self.get_access_decision(attribute, subject)?;
        if access_decision.is_granted {
            return Ok(());
        }

        let message = message.map_or_else(|| access_decision.get_message(), str::to_owned);
        let mut e = self.create_access_denied_exception(&message, None);
        e.class = SecurityClass::AccessDenied(Box::new(AccessDenied {
            attributes: vec![attribute.clone()],
            subject: subject.clone(),
            access_decision: Some(access_decision),
        }));
        Err(e.into())
    }

    /// `renderView($view, $parameters)`.
    ///
    /// # Errors
    ///
    /// `\LogicException` without Twig; what Twig throws.
    pub fn render_view(&self, view: &str, parameters: PhpArray) -> Result<PhpString> {
        self.do_render_view(view, None, parameters, "renderView")
    }

    /// `renderBlockView($view, $block, $parameters)`.
    ///
    /// # Errors
    ///
    /// See [`Self::render_view`].
    pub fn render_block_view(
        &self,
        view: &str,
        block: &str,
        parameters: PhpArray,
    ) -> Result<PhpString> {
        self.do_render_view(view, Some(block), parameters, "renderBlockView")
    }

    /// `render($view, $parameters, $response)`: 422 when a submitted form
    /// of the parameters is not valid and the response is a 200.
    ///
    /// # Errors
    ///
    /// See [`Self::render_view`].
    pub fn render(
        &self,
        view: &str,
        parameters: &PhpArray,
        response: Option<Response>,
    ) -> Result<Response> {
        self.do_render(view, None, parameters, response, "render")
    }

    /// `renderBlock($view, $block, $parameters, $response)`.
    ///
    /// # Errors
    ///
    /// See [`Self::render_view`].
    pub fn render_block(
        &self,
        view: &str,
        block: &str,
        parameters: &PhpArray,
        response: Option<Response>,
    ) -> Result<Response> {
        self.do_render(view, Some(block), parameters, response, "renderBlock")
    }

    /// `stream($view, $parameters, $response)`: a `StreamedResponse` whose
    /// callback displays the template.
    ///
    /// # Errors
    ///
    /// `\LogicException` without Twig.
    pub fn stream(
        &self,
        view: &str,
        parameters: PhpArray,
        response: Option<Response>,
    ) -> Result<Response> {
        if !self.has("twig")? {
            return Err(Error::Logic("You cannot use the \"stream\" method if the Twig Bundle is not available. Try running \"composer require symfony/twig-bundle\".".to_owned()));
        }

        let twig = self.get("twig")?;
        let view = view.to_owned();
        let callback: Callback = Arc::new(move || {
            call_method(
                &twig,
                "display",
                &[string(view.as_str()), Value::Array(parameters.clone())],
            )
            .map(|_| ())
            .map_err(|e| Arc::new(e) as streamed_response::Throwable)
        });

        let Some(mut response) = response else {
            return Ok(streamed_response::new(
                CallbackOrChunks::Callback(callback),
                200,
                ResponseHeaderBag::empty(),
            )?);
        };
        if let Some(stream) = response.stream_mut() {
            stream.set_callback(callback);
        }
        Ok(response)
    }

    /// `createNotFoundException($message, $previous)`.
    #[must_use]
    pub fn create_not_found_exception(
        &self,
        message: &str,
        previous: Option<Throwable>,
    ) -> HttpException {
        HttpException::not_found(HttpArgs {
            previous,
            ..HttpArgs::message(message)
        })
    }

    /// `createAccessDeniedException($message, $previous)`.
    #[must_use]
    pub fn create_access_denied_exception(
        &self,
        message: &str,
        previous: Option<symfony_security_core::Error>,
    ) -> symfony_security_core::Error {
        let e = symfony_security_core::Error::access_denied(message);
        match previous {
            Some(previous) => e.with_previous(previous),
            None => e,
        }
    }

    /// `createForm($type, $data, $options)`.
    ///
    /// # Errors
    ///
    /// What the form factory throws.
    pub fn create_form(&self, kind: &str, data: Value, options: PhpArray) -> Result<Value> {
        let factory = self.get("form.factory")?;
        Ok(call_method(
            &factory,
            "create",
            &[string(kind), data, Value::Array(options)],
        )?)
    }

    /// `createFormBuilder($data, $options)`.
    ///
    /// # Errors
    ///
    /// What the form factory throws.
    pub fn create_form_builder(&self, data: Value, options: PhpArray) -> Result<Value> {
        let factory = self.get("form.factory")?;
        Ok(call_method(
            &factory,
            "createBuilder",
            &[string(FORM_TYPE), data, Value::Array(options)],
        )?)
    }

    /// `createFormFlowBuilder($data, $options)`.
    ///
    /// # Errors
    ///
    /// What the form factory throws.
    pub fn create_form_flow_builder(&self, data: Value, options: PhpArray) -> Result<Value> {
        let factory = self.get("form.factory")?;
        Ok(call_method(
            &factory,
            "createBuilder",
            &[string(FORM_FLOW_TYPE), data, Value::Array(options)],
        )?)
    }

    /// `getUser()`: the user of the token, `None` without a token.
    ///
    /// # Errors
    ///
    /// `\LogicException` without the `SecurityBundle`; what the token
    /// storage throws.
    pub fn get_user(&self) -> Result<Option<UserRef>> {
        if !self.has("security.token_storage")? {
            return Err(Error::Logic(SECURITY_BUNDLE_MISSING.to_owned()));
        }
        let storage = self.get("security.token_storage")?;
        let Some(storage) = token_storage_of(&storage) else {
            return Err(Error::Logic(format!(
                "Call to undefined method {}::getToken()",
                storage.debug_type()
            )));
        };
        Ok(storage.get_token()?.and_then(|token| token.get_user()))
    }

    /// `isCsrfTokenValid($id, $token)`.
    ///
    /// # Errors
    ///
    /// `\LogicException` without CSRF protection; what the token manager
    /// throws.
    pub fn is_csrf_token_valid(&self, id: &str, token: Option<&str>) -> Result<bool> {
        if !self.has("security.csrf.token_manager")? {
            return Err(Error::Logic("CSRF protection is not enabled in your application. Enable it with the \"csrf_protection\" key in \"config/packages/framework.yaml\".".to_owned()));
        }
        let manager = self.get("security.csrf.token_manager")?;
        let Some(manager) = token_manager_of(&manager) else {
            return Err(Error::Logic(format!(
                "Call to undefined method {}::isTokenValid()",
                manager.debug_type()
            )));
        };
        manager
            .is_token_valid(&CsrfToken::new(id, token))
            .map_err(|e| Error::Thrown(Arc::new(e)))
    }

    /// `addLink($request, $link)`: the link joins the `_links` request
    /// attribute.
    pub fn add_link(&self, request: &RequestHandle, link: Arc<Link>) {
        request.with_mut(|request| {
            let attributes = request.attributes_mut();
            let provider = match GenericLinkProvider::of(&attributes.get("_links", Value::Null)) {
                None => GenericLinkProvider::new([link]),
                Some(provider) => provider.with_link(link),
            };
            attributes.set("_links", provider.value());
        });
    }

    /// `sendEarlyHints($links, $response)`: a link without a relation is a
    /// `preload` one; the links go in the `Link` header of a 103 response.
    ///
    /// # Errors
    ///
    /// `\LogicException` without the `WebLink` component; what the
    /// serializer throws.
    pub fn send_early_hints(
        &self,
        links: impl IntoIterator<Item = Link>,
        response: Option<Response>,
    ) -> Result<Response> {
        if !self.has("web_link.http_header_serializer")? {
            return Err(Error::Logic("You cannot use the \"sendEarlyHints\" method if the WebLink component is not available. Try running \"composer require symfony/web-link\".".to_owned()));
        }

        let mut response = response.unwrap_or_default();

        let populated_links: Vec<Link> = links
            .into_iter()
            .map(|link| {
                if link.get_rels().is_empty() {
                    link.with_rel("preload")
                } else {
                    link
                }
            })
            .collect();

        let serializer = self.get("web_link.http_header_serializer")?;
        let header = if let Some(serializer) = HttpHeaderSerializer::of(&serializer) {
            serializer
                .serialize(&populated_links)
                .map_err(|e| Error::Thrown(Arc::new(e)))?
        } else {
            let links = PhpArray::list(populated_links.into_iter().map(Value::new_object));
            call_method(&serializer, "serialize", &[Value::Array(links)])?.to_php_string()
        };
        response
            .headers_mut()
            .set(b"Link", HeaderValues::One(header), false)?;
        response.send_headers(Some(103))?;

        Ok(response)
    }

    fn do_render_view(
        &self,
        view: &str,
        block: Option<&str>,
        mut parameters: PhpArray,
        method: &str,
    ) -> Result<PhpString> {
        if !self.has("twig")? {
            return Err(Error::Logic(format!(
                "You cannot use the \"{method}\" method if the Twig Bundle is not available. Try running \"composer require symfony/twig-bundle\"."
            )));
        }

        let forms: Vec<Key> = parameters
            .iter()
            .filter(|(_, value)| is_form(value))
            .map(|(key, _)| key.clone())
            .collect();
        for key in forms {
            if let Some(value) = parameters.get_mut(&key) {
                *value = call_method(value, "createView", &[])?;
            }
        }

        let twig = self.get("twig")?;
        let content = match block {
            Some(block) => {
                let template = call_method(&twig, "load", &[string(view)])?;
                call_method(
                    &template,
                    "renderBlock",
                    &[string(block), Value::Array(parameters)],
                )?
            }
            None => call_method(&twig, "render", &[string(view), Value::Array(parameters)])?,
        };
        Ok(string_result(&content))
    }

    fn do_render(
        &self,
        view: &str,
        block: Option<&str>,
        parameters: &PhpArray,
        response: Option<Response>,
        method: &str,
    ) -> Result<Response> {
        let content = self.do_render_view(view, block, parameters.clone(), method)?;
        let mut response = response.unwrap_or_default();

        if response.get_status_code() == 200 {
            for value in parameters.values() {
                if is_form(value)
                    && call_method(value, "isSubmitted", &[])?.is_truthy()
                    && !call_method(value, "isValid", &[])?.is_truthy()
                {
                    response.set_status_code(422, None)?;
                    break;
                }
            }
        }

        response.set_content(Some(content))?;

        Ok(response)
    }
}
