//! The constructors of the `DebugBundle` services a container creates
//! (`Resources/config/services.php`): the dump server and its connection,
//! the CLI dumper, the context providers the connection takes, and the
//! dump data collector; and the extension's `Configuration` class.
//!
//! A service is a PHP object that holds its Rust value
//! ([`ServiceObject`]); the constructor of a service that takes another
//! gets the Rust value back from it.
//!
//! Upstream: none

use std::fmt;
use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::{Key, PhpArray, PhpObject, PhpString, Thrown, Value};
use symfony_dependency_injection::Result;
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_dependency_injection::exception::{Error, ErrorKind};
use symfony_dependency_injection::logger_object::logger_of;
use symfony_error_handler::error_renderer::file_link_formatter::FileLinkFormatter;
use symfony_http_foundation::request_stack_object::RequestStackObject;
use symfony_http_kernel::data_collector::DumpDataCollector;
use symfony_http_kernel::data_collector::dump_data_collector::{
    CollectorDumper, FileLinkFormat, ServerConnection,
};
use symfony_http_kernel::debug::services::StopwatchObject;
use symfony_http_kernel::profiler::collector::collector;
use symfony_http_kernel::profiler::services::{COLLECTOR, collector_value};
use symfony_http_kernel::request_context_provider::RequestContextProvider;
use symfony_http_kernel::services::{FileLinkFormatterObject, argument};
use symfony_var_dumper::caster::reflection_caster;
use symfony_var_dumper::dumper::context_provider::ContextProviderInterface;
use symfony_var_dumper::dumper::context_provider::cli_context_provider::CliContextProvider;
use symfony_var_dumper::dumper::context_provider::source_context_provider::SourceContextProvider;
use symfony_var_dumper::server::connection::Connection;
use symfony_var_dumper::server::dump_server::DumpServer;
use symfony_var_dumper::{CliDumper, Data, DataDumperInterface, Output, VarCloner};

/// `Symfony\Bridge\Twig\Extension\DumpExtension`.
pub const DUMP_EXTENSION: &str = "Symfony\\Bridge\\Twig\\Extension\\DumpExtension";
/// `Symfony\Component\HttpKernel\DataCollector\DumpDataCollector`.
pub const DUMP_DATA_COLLECTOR: &str =
    symfony_http_kernel::data_collector::dump_data_collector::CLASS;
/// `Symfony\Component\HttpKernel\EventListener\DumpListener`.
pub const DUMP_LISTENER: &str = "Symfony\\Component\\HttpKernel\\EventListener\\DumpListener";
/// `Symfony\Component\VarDumper\Cloner\VarCloner`.
pub const VAR_CLONER: &str = "Symfony\\Component\\VarDumper\\Cloner\\VarCloner";
/// `Symfony\Component\VarDumper\Command\Descriptor\CliDescriptor`.
pub const CLI_DESCRIPTOR: &str =
    "Symfony\\Component\\VarDumper\\Command\\Descriptor\\CliDescriptor";
/// `Symfony\Component\VarDumper\Command\Descriptor\HtmlDescriptor`.
pub const HTML_DESCRIPTOR: &str =
    "Symfony\\Component\\VarDumper\\Command\\Descriptor\\HtmlDescriptor";
/// `Symfony\Component\VarDumper\Command\ServerDumpCommand`.
pub const SERVER_DUMP_COMMAND: &str = "Symfony\\Component\\VarDumper\\Command\\ServerDumpCommand";
/// `Symfony\Component\VarDumper\Dumper\CliDumper`.
pub const CLI_DUMPER: &str = "Symfony\\Component\\VarDumper\\Dumper\\CliDumper";
/// `Symfony\Component\VarDumper\Dumper\ContextProvider\CliContextProvider`.
pub const CLI_CONTEXT_PROVIDER: &str =
    "Symfony\\Component\\VarDumper\\Dumper\\ContextProvider\\CliContextProvider";
/// `Symfony\Component\VarDumper\Dumper\ContextProvider\RequestContextProvider`.
pub const REQUEST_CONTEXT_PROVIDER: &str =
    "Symfony\\Component\\VarDumper\\Dumper\\ContextProvider\\RequestContextProvider";
/// `Symfony\Component\VarDumper\Dumper\ContextProvider\SourceContextProvider`.
pub const SOURCE_CONTEXT_PROVIDER: &str =
    "Symfony\\Component\\VarDumper\\Dumper\\ContextProvider\\SourceContextProvider";
/// `Symfony\Component\VarDumper\Dumper\ContextualizedDumper`.
pub const CONTEXTUALIZED_DUMPER: &str =
    "Symfony\\Component\\VarDumper\\Dumper\\ContextualizedDumper";
/// `Symfony\Component\VarDumper\Dumper\HtmlDumper`.
pub const HTML_DUMPER: &str = "Symfony\\Component\\VarDumper\\Dumper\\HtmlDumper";
/// `Symfony\Component\VarDumper\Server\Connection`.
pub const CONNECTION: &str = "Symfony\\Component\\VarDumper\\Server\\Connection";
/// `Symfony\Component\VarDumper\Server\DumpServer`.
pub const DUMP_SERVER: &str = "Symfony\\Component\\VarDumper\\Server\\DumpServer";
/// `Symfony\Bridge\Monolog\Command\ServerLogCommand`.
pub const SERVER_LOG_COMMAND: &str = "Symfony\\Bridge\\Monolog\\Command\\ServerLogCommand";
/// `Symfony\Component\Console\Command\Command`.
pub const CONSOLE_COMMAND: &str = "Symfony\\Component\\Console\\Command\\Command";
/// `Symfony\Bridge\Monolog\Formatter\ConsoleFormatter`.
pub const CONSOLE_FORMATTER: &str = "Symfony\\Bridge\\Monolog\\Formatter\\ConsoleFormatter";
/// `Monolog\Formatter\FormatterInterface`.
pub const FORMATTER_INTERFACE: &str = "Monolog\\Formatter\\FormatterInterface";

const CONFIGURATION_INTERFACE: &str =
    "Symfony\\Component\\Config\\Definition\\ConfigurationInterface";
const CONTEXT_PROVIDER_INTERFACE: &str =
    "Symfony\\Component\\VarDumper\\Dumper\\ContextProvider\\ContextProviderInterface";
const CLONER_INTERFACE: &str = "Symfony\\Component\\VarDumper\\Cloner\\ClonerInterface";
const DATA_DUMPER_INTERFACE: &str = "Symfony\\Component\\VarDumper\\Dumper\\DataDumperInterface";

/// A PHP method of a [`ServiceObject`]: the service, the method's name
/// and its arguments.
type MethodCall<T> = fn(&T, &str, &[Value]) -> Option<std::result::Result<Value, Thrown>>;

/// A service whose Rust value is `T`.
pub struct ServiceObject<T: ?Sized> {
    class: &'static str,
    interfaces: &'static [&'static str],
    /// The Rust service.
    pub service: Arc<T>,
    methods: &'static [&'static str],
    call: Option<MethodCall<T>>,
}

impl<T: ?Sized> fmt::Debug for ServiceObject<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("ServiceObject").field(&self.class).finish()
    }
}

impl<T: ?Sized + Send + Sync + 'static> ServiceObject<T> {
    /// The service as a value of class `class`, which implements
    /// `interfaces`.
    pub fn value(
        class: &'static str,
        interfaces: &'static [&'static str],
        service: Arc<T>,
    ) -> Value {
        Value::new_object(Self {
            class,
            interfaces,
            service,
            methods: &[],
            call: None,
        })
    }

    /// The service a value holds.
    pub fn of(value: &Value) -> Option<Arc<T>> {
        value
            .as_object()?
            .downcast_ref::<Self>()
            .map(|object| Arc::clone(&object.service))
    }

    fn with_methods(mut self, methods: &'static [&'static str], call: MethodCall<T>) -> Self {
        self.methods = methods;
        self.call = Some(call);
        self
    }
}

impl<T: ?Sized + Send + Sync + 'static> PhpObject for ServiceObject<T> {
    fn class(&self) -> &str {
        self.class
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        std::iter::once(self.class)
            .chain(self.interfaces.iter().copied())
            .any(|c| c.eq_ignore_ascii_case(class))
    }

    fn methods(&self) -> Vec<String> {
        self.methods.iter().map(|&m| m.to_owned()).collect()
    }

    fn call_method(
        &self,
        name: &str,
        arguments: &[Value],
    ) -> Option<std::result::Result<Value, Thrown>> {
        let call = self.call?;
        let method = self.methods.iter().find(|m| m.eq_ignore_ascii_case(name))?;
        call(&self.service, method, arguments)
    }
}

/// A `TypeError` of the container, for argument `position` (from 0) of
/// `class::__construct()`.
fn type_error(class: &str, position: i64, name: &str, expected: &str, given: &Value) -> Error {
    Error::new(
        ErrorKind::Other("TypeError".to_owned()),
        format!(
            "{class}::__construct(): Argument #{} (${name}) must be of type {expected}, {} given",
            position + 1,
            given.debug_type()
        ),
    )
}

fn string(value: &Value) -> String {
    value
        .to_php_string()
        .map_or_default(|s| s.to_string_lossy().into_owned())
}

/// A `?string` argument.
fn optional_string(arguments: &PhpArray, position: i64, name: &str) -> Option<String> {
    let value = argument(arguments, position, name);
    (!value.is_null()).then(|| string(&value))
}

/// The `FileLinkFormatter` a `debug.file_link_formatter` value holds.
fn file_link_formatter(value: &Value) -> Option<FileLinkFormatter> {
    value
        .as_object()?
        .downcast_ref::<FileLinkFormatterObject>()
        .map(|object| object.0.clone())
}

/// A context provider service: a provider the services that take it
/// share.
struct SharedProvider(Arc<dyn ContextProviderInterface>);

impl ContextProviderInterface for SharedProvider {
    fn class(&self) -> &str {
        self.0.class()
    }

    fn get_context(&self) -> Option<PhpArray> {
        self.0.get_context()
    }
}

/// A context provider as a value.
fn provider_value(class: &'static str, provider: Arc<dyn ContextProviderInterface>) -> Value {
    ServiceObject::<dyn ContextProviderInterface>::value(
        class,
        &[CONTEXT_PROVIDER_INTERFACE],
        provider,
    )
}

/// `array $contextProviders`: the providers by name.
fn context_providers(
    class: &str,
    arguments: &PhpArray,
    position: i64,
) -> Result<Vec<(String, Box<dyn ContextProviderInterface>)>> {
    let given = argument(arguments, position, "contextProviders");
    let providers = match &given {
        Value::Null => return Ok(Vec::new()),
        Value::Array(providers) => providers,
        _ => {
            return Err(type_error(
                class,
                position,
                "contextProviders",
                "array",
                &given,
            ));
        }
    };
    providers
        .iter()
        .map(|(name, provider)| {
            // PHP calls getContext() on each provider when it writes.
            let provider =
                ServiceObject::<dyn ContextProviderInterface>::of(provider).ok_or_else(|| {
                    Error::new(
                        ErrorKind::Other("Error".to_owned()),
                        format!(
                            "Call to a member function getContext() on {}",
                            provider.debug_type()
                        ),
                    )
                })?;
            let name = match name {
                Key::Int(i) => i.to_string(),
                Key::Str(s) => s.to_string_lossy().into_owned(),
            };
            Ok((
                name,
                Box::new(SharedProvider(provider)) as Box<dyn ContextProviderInterface>,
            ))
        })
        .collect()
}

/// The output a dumper's `$output` argument names: `php://stdout` and
/// `php://output` are standard output, `php://stderr` standard error,
/// and any other stream is opened for writing (`fopen($output, 'w')`).
fn output(class: &str, given: &Value) -> Result<Option<Output>> {
    let name = match given {
        Value::Null => return Ok(None),
        Value::String(name) => name.as_bytes().to_vec(),
        _ => {
            return Err(type_error(
                class,
                0,
                "output",
                "callable|resource|string|null",
                given,
            ));
        }
    };
    Ok(Some(match name.as_slice() {
        b"php://stdout" | b"php://output" => Output::Stdout,
        b"php://stderr" => Output::Callable(Box::new(|line: &[u8], depth: i64, pad: &[u8]| {
            use std::io::Write as _;
            if depth == -1 {
                return;
            }
            let mut text = pad.repeat(usize::try_from(depth).unwrap_or(0));
            text.extend_from_slice(line);
            text.push(b'\n');
            // PHP's fwrite() on a closed stderr fails without a word.
            let _ = std::io::stderr().lock().write_all(&text);
        })),
        _ => {
            let stream = php2rs_compatibility_tools::value::stream::fopen(&name, b"w")
                .ok()
                .flatten()
                .ok_or_else(|| {
                    Error::new(
                        ErrorKind::Other("TypeError".to_owned()),
                        // not a PHP message: the port opens no other wrapper
                        format!(
                            "{class}: this port cannot open the output \"{}\"",
                            String::from_utf8_lossy(&name)
                        ),
                    )
                })?;
            Output::Stream(stream)
        }
    }))
}

/// The CLI dumper service: `CliDumper` is not `Sync`, so it is kept in a
/// `Mutex`.
type SharedCliDumper = Mutex<CliDumper>;

/// `setDisplayOptions(['fileLinkFormat' => $formatter])` on a
/// `CliDumper`: its link formatter.
fn set_cli_display_options(dumper: &SharedCliDumper, options: &PhpArray) {
    let Some(format) = options.get(&Key::from("fileLinkFormat")) else {
        return;
    };
    let mut dumper = dumper.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(formatter) = file_link_formatter(format) {
        let formatter = Mutex::new(formatter);
        dumper.set_file_link_formatter(Some(Arc::new(move |file: &[u8], line: i64| {
            formatter
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .format(file, line)
                .map(|link| link.as_bytes().to_vec())
        })));
    } else if let Value::String(format) = format {
        dumper.set_file_link_format(Some(&format.to_string_lossy()));
    }
}

/// `new CliDumper($output, $charset, $flags)`.
fn construct_cli_dumper(arguments: &PhpArray) -> Result<Value> {
    let output = output(CLI_DUMPER, &argument(arguments, 0, "output"))?;
    let charset = optional_string(arguments, 1, "charset");
    let flags = php2rs_compatibility_tools::value::ops::to_int(&argument(arguments, 2, "flags"));
    let dumper = CliDumper::new(output, charset.as_deref(), flags);
    Ok(Value::new_object(
        ServiceObject {
            class: CLI_DUMPER,
            interfaces: &[DATA_DUMPER_INTERFACE],
            service: Arc::new(Mutex::new(dumper)),
            methods: &[],
            call: None,
        }
        .with_methods(&["setDisplayOptions"], |dumper, _, arguments| {
            if let Some(Value::Array(options)) = arguments.first() {
                set_cli_display_options(dumper, options);
            }
            Some(Ok(Value::Null))
        }),
    ))
}

/// The connection to the dump server, as the dump collector's dumper.
struct SharedConnection(Arc<Connection>);

impl ServerConnection for SharedConnection {
    fn write(&mut self, data: &Data) -> bool {
        self.0.write(data)
    }
}

/// The CLI dumper service, as the dump collector's dumper.
struct SharedDumper(Arc<SharedCliDumper>);

impl DataDumperInterface for SharedDumper {
    fn dump(
        &mut self,
        data: &Data,
        return_dump: bool,
    ) -> std::result::Result<Option<PhpString>, Thrown> {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .dump(data, return_dump)
    }
}

/// `new DumpDataCollector($stopwatch, $fileLinkFormat, $charset,
/// $requestStack, $dumper, $webMode)`.
fn construct_dump_data_collector(arguments: &PhpArray) -> Result<Value> {
    let class = DUMP_DATA_COLLECTOR;
    let stopwatch = match argument(arguments, 0, "stopwatch") {
        Value::Null => None,
        given => Some(StopwatchObject::of(&given).ok_or_else(|| {
            type_error(
                class,
                0,
                "stopwatch",
                "?Symfony\\Component\\Stopwatch\\Stopwatch",
                &given,
            )
        })?),
    };
    let file_link_format = match argument(arguments, 1, "fileLinkFormat") {
        Value::Null | Value::Bool(false) => FileLinkFormat::None,
        Value::String(format) => FileLinkFormat::Format(format.to_string_lossy().into_owned()),
        given => {
            let formatter = file_link_formatter(&given).ok_or_else(|| {
                type_error(
                    class,
                    1,
                    "fileLinkFormat",
                    "Symfony\\Component\\ErrorHandler\\ErrorRenderer\\FileLinkFormatter|string|false",
                    &given,
                )
            })?;
            let formatter = Mutex::new(formatter);
            FileLinkFormat::Formatter(Arc::new(move |file: &[u8], line: i64| {
                formatter
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .format(file, line)
                    .map(|link| link.as_bytes().to_vec())
            }))
        }
    };
    let charset = optional_string(arguments, 2, "charset");
    let request_stack = match argument(arguments, 3, "requestStack") {
        Value::Null => None,
        given => Some(RequestStackObject::stack(&given).ok_or_else(|| {
            type_error(
                class,
                3,
                "requestStack",
                "?Symfony\\Component\\HttpFoundation\\RequestStack",
                &given,
            )
        })?),
    };
    let dumper = match argument(arguments, 4, "dumper") {
        Value::Null => None,
        given => {
            if let Some(connection) = ServiceObject::<Connection>::of(&given) {
                Some(CollectorDumper::Connection(Box::new(SharedConnection(
                    connection,
                ))))
            } else if let Some(dumper) = ServiceObject::<SharedCliDumper>::of(&given) {
                Some(CollectorDumper::Other(Box::new(SharedDumper(dumper))))
            } else {
                return Err(type_error(
                    class,
                    4,
                    "dumper",
                    &format!("{DATA_DUMPER_INTERFACE}|{CONNECTION}|null"),
                    &given,
                ));
            }
        }
    };
    let web_mode = match argument(arguments, 5, "webMode") {
        Value::Null => None,
        given => Some(given.is_truthy()),
    };
    let dump = DumpDataCollector::new(
        stopwatch,
        file_link_format,
        charset.as_deref(),
        request_stack,
        dumper,
        web_mode,
    );
    Ok(collector_value(
        class,
        collector(Box::new(dump)),
        COLLECTOR,
        Vec::new(),
        None,
    ))
}

fn add(
    registry: &mut ClassRegistry,
    class: &str,
    constructor: impl Fn(&PhpArray) -> Result<Value> + Send + Sync + 'static,
) {
    let metadata = registry
        .class(class)
        .map_or_else(|| ClassMetadata::class(class), |c| (*c).clone())
        .with_constructor(constructor);
    registry.add_class(metadata);
}

/// Declares to `registry` the constructors of the bundle's services.
pub fn register_classes(registry: &mut ClassRegistry) {
    // the extension's `Configuration`, which `getConfiguration()` reflects
    if registry.class(CONFIGURATION_INTERFACE).is_none() {
        registry.add_class(ClassMetadata::interface(CONFIGURATION_INTERFACE));
    }
    registry.add_class(
        ClassMetadata::class(crate::dependency_injection::Configuration::CLASS)
            .with_interfaces(&[CONFIGURATION_INTERFACE]),
    );

    add(registry, DUMP_SERVER, |arguments| {
        let host = string(&argument(arguments, 0, "host"));
        let logger = match argument(arguments, 1, "logger") {
            Value::Null => None,
            given => Some(logger_of(&given).ok_or_else(|| {
                type_error(
                    DUMP_SERVER,
                    1,
                    "logger",
                    "?Psr\\Log\\LoggerInterface",
                    &given,
                )
            })?),
        };
        Ok(ServiceObject::value(
            DUMP_SERVER,
            &[],
            Arc::new(Mutex::new(DumpServer::new(&host, logger))),
        ))
    });

    add(registry, CONNECTION, |arguments| {
        let host = string(&argument(arguments, 0, "host"));
        let providers = context_providers(CONNECTION, arguments, 1)?;
        Ok(ServiceObject::value(
            CONNECTION,
            &[],
            Arc::new(Connection::new(&host, providers)),
        ))
    });

    add(registry, CLI_DUMPER, construct_cli_dumper);

    add(registry, SOURCE_CONTEXT_PROVIDER, |arguments| {
        let charset = optional_string(arguments, 0, "charset");
        let project_dir = optional_string(arguments, 1, "projectDir");
        let formatter = file_link_formatter(&argument(arguments, 2, "fileLinkFormatter")).map(
            |formatter| {
                let formatter = Mutex::new(formatter);
                Box::new(move |file: &str, line: i64| {
                    formatter
                        .lock()
                        .unwrap_or_else(PoisonError::into_inner)
                        .format(file.as_bytes(), line)
                        .map(|link| link.to_string_lossy().into_owned())
                }) as symfony_var_dumper::dumper::context_provider::source_context_provider::FileLinkFormatter
            },
        );
        Ok(provider_value(
            SOURCE_CONTEXT_PROVIDER,
            Arc::new(SourceContextProvider::new(
                charset.as_deref(),
                project_dir.as_deref(),
                formatter,
            )),
        ))
    });

    add(registry, REQUEST_CONTEXT_PROVIDER, |arguments| {
        let given = argument(arguments, 0, "requestStack");
        let stack = RequestStackObject::stack(&given).ok_or_else(|| {
            type_error(
                REQUEST_CONTEXT_PROVIDER,
                0,
                "requestStack",
                symfony_http_foundation::request_stack_object::CLASS,
                &given,
            )
        })?;
        Ok(provider_value(
            REQUEST_CONTEXT_PROVIDER,
            Arc::new(RequestContextProvider::new(stack)),
        ))
    });

    add(registry, CLI_CONTEXT_PROVIDER, |_| {
        Ok(provider_value(
            CLI_CONTEXT_PROVIDER,
            Arc::new(CliContextProvider),
        ))
    });

    add(registry, DUMP_DATA_COLLECTOR, construct_dump_data_collector);

    add(registry, VAR_CLONER, construct_var_cloner);
}

/// The `var_dumper.cloner` service.
pub type SharedVarCloner = Mutex<VarCloner>;

/// `Symfony\Component\VarDumper\Caster\ReflectionCaster::unsetClosureFileInfo`,
/// the one caster callable `addCasters()` takes here.
const UNSET_CLOSURE_FILE_INFO: &str =
    "Symfony\\Component\\VarDumper\\Caster\\ReflectionCaster::unsetClosureFileInfo";

/// `new VarCloner($casters)`, with the methods `DebugExtension` calls on
/// it (`setMaxItems()`, `setMinDepth()`, `setMaxString()`, `addCasters()`).
fn construct_var_cloner(arguments: &PhpArray) -> Result<Value> {
    if !matches!(argument(arguments, 0, "casters"), Value::Null) {
        return Err(Error::new(
            ErrorKind::Logic,
            format!("{VAR_CLONER}::__construct(): only the default casters are supported."),
        ));
    }
    Ok(Value::new_object(
        ServiceObject {
            class: VAR_CLONER,
            interfaces: &[CLONER_INTERFACE],
            service: Arc::new(Mutex::new(VarCloner::default())),
            methods: &[],
            call: None,
        }
        .with_methods(
            &["setMaxItems", "setMinDepth", "setMaxString", "addCasters"],
            call_var_cloner,
        ),
    ))
}

/// A method of the `var_dumper.cloner` service.
#[expect(
    clippy::unnecessary_wraps,
    reason = "a `MethodCall`: `None` is a method the service does not have"
)]
fn call_var_cloner(
    cloner: &SharedVarCloner,
    method: &str,
    arguments: &[Value],
) -> Option<std::result::Result<Value, Thrown>> {
    Some(var_cloner_method(cloner, method, arguments))
}

/// `$cloner->$method(...$arguments)`.
fn var_cloner_method(
    cloner: &SharedVarCloner,
    method: &str,
    arguments: &[Value],
) -> std::result::Result<Value, Thrown> {
    let mut cloner = cloner.lock().unwrap_or_else(PoisonError::into_inner);
    let int = || {
        arguments
            .first()
            .map_or(0, php2rs_compatibility_tools::value::ops::to_int)
    };
    match method {
        "setMaxItems" => cloner.set_max_items(int()),
        "setMinDepth" => cloner.set_min_depth(int()),
        "setMaxString" => cloner.set_max_string(int()),
        _ => {
            let Some(Value::Array(casters)) = arguments.first() else {
                return Ok(Value::Null);
            };
            for (r#type, callback) in casters.iter() {
                let known = matches!(callback, Value::String(c) if c.as_bytes() == UNSET_CLOSURE_FILE_INFO.as_bytes());
                if !known {
                    return Err(Thrown::new(
                        "LogicException",
                        format!(
                            "{VAR_CLONER}::addCasters(): only {UNSET_CLOSURE_FILE_INFO} is supported as a caster."
                        ),
                        0,
                    ));
                }
                let r#type = String::from_utf8_lossy(&r#type.bytes()).into_owned();
                cloner.add_casters(
                    reflection_caster::unset_closure_file_info_casters()
                        .into_iter()
                        .map(|(_, callback)| (r#type.clone(), callback)),
                );
            }
        }
    }
    Ok(Value::Null)
}
