//! Port of Symfony\Bundle\FrameworkBundle\Test\KernelTestCase.php: the
//! base of tests that need a kernel.
//!
//! PHP's static properties (`$class`, `$kernel`, `$booted`) belong to the
//! test class; here they are a [`KernelTestCase`] value, which a test
//! creates (or keeps for its test class), with the test class's
//! overrides as a [`KernelTestCaseHooks`]. `new static::$class($env,
//! $debug)` is [`KernelTestCaseHooks::new_kernel`]: Rust cannot create a
//! kernel from its class name.
//!
//! `ensureKernelShutdown()` resets `Kernel::$freshCache` and
//! `SelfCheckingResourceChecker::$cache` through reflection, ignoring
//! their absence: the port has neither (its kernels build their container
//! in memory on each boot), so nothing is reset. `gc_collect_cycles()`
//! has no counterpart: a service is dropped when the container forgets
//! it, and the container when the kernel does. The assertion traits
//! (`ConsoleCommandAssertionsTrait`, `MailerAssertionsTrait`,
//! `MessengerAssertionsTrait`, `NotificationAssertionsTrait` and
//! `WebhookAssertionsTrait`) are methods of [`KernelTestCase`], each in its
//! own module.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle Test/KernelTestCase.php

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use php2rs_compatibility_tools::value::array::Key;
use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_dependency_injection::container_interface::InvalidBehavior;
use symfony_dependency_injection::{Error, ErrorKind, Result};
use symfony_dotenv::Globals;
use symfony_http_kernel::kernel::KernelInterface;

use super::test_container::TestContainer;

/// The kernel a test boots.
pub type TestKernel = Arc<dyn KernelInterface>;

/// What a test class overrides (`static::` calls); each defaults to
/// `KernelTestCase`'s, which an override can still call on the
/// [`KernelTestCase`] (`do_*()`).
pub trait KernelTestCaseHooks: Send + Sync {
    /// `static::class`.
    fn class(&self) -> &str;

    /// `getKernelClass()`.
    fn get_kernel_class(&self, test: &KernelTestCase<Self>) -> Result<String>
    where
        Self: Sized,
    {
        test.do_get_kernel_class()
    }

    /// `createKernel($options)`.
    fn create_kernel(&self, test: &KernelTestCase<Self>, options: &PhpArray) -> Result<TestKernel>
    where
        Self: Sized,
    {
        test.do_create_kernel(options)
    }

    /// `new $class($environment, $debug)`: `None` for a class this test
    /// cannot create (`class_exists()` is false).
    fn new_kernel(
        &self,
        _class: &str,
        _environment: &str,
        _debug: bool,
    ) -> Option<Result<TestKernel>> {
        None
    }
}

#[derive(Default)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "mirrors upstream's static properties"
)]
struct State {
    /// `static::$class`.
    class: Option<String>,
    /// `static::$kernel`.
    kernel: Option<TestKernel>,
    /// `static::$booted`.
    booted: bool,
    /// `self::$kernelHasBeenRebooted`.
    kernel_has_been_rebooted: bool,
}

/// `abstract class KernelTestCase extends TestCase`, over a test class's
/// hooks `H`.
pub struct KernelTestCase<H> {
    hooks: H,
    globals: Arc<Mutex<Globals>>,
    state: Mutex<State>,
}

fn global(class: &str, message: String) -> Error {
    Error::new(ErrorKind::Other(class.to_owned()), message)
}

fn text(value: &Value) -> String {
    value
        .to_php_string()
        .map_or_default(|s| s.to_string_lossy().into_owned())
}

impl<H: KernelTestCaseHooks> KernelTestCase<H> {
    /// The test class `hooks`, reading `$_ENV` and `$_SERVER` from the
    /// process.
    pub fn new(hooks: H) -> Self {
        Self::with_globals(hooks, Arc::new(Mutex::new(Globals::from_process(true))))
    }

    /// The test class `hooks`, reading `$_ENV` and `$_SERVER` from
    /// `globals`.
    pub fn with_globals(hooks: H, globals: Arc<Mutex<Globals>>) -> Self {
        Self {
            hooks,
            globals,
            state: Mutex::new(State::default()),
        }
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The test class's hooks.
    pub fn hooks(&self) -> &H {
        &self.hooks
    }

    /// `static::$kernel`.
    pub fn kernel(&self) -> Option<TestKernel> {
        self.state().kernel.clone()
    }

    /// `static::$class`.
    pub fn class(&self) -> Option<String> {
        self.state().class.clone()
    }

    /// `static::$booted`.
    pub fn booted(&self) -> bool {
        self.state().booted
    }

    /// `static::$kernel = $kernel; static::$booted = $booted;`, as a
    /// test that boots its own kernel sets them.
    pub fn set_kernel(&self, kernel: Option<TestKernel>, booted: bool) {
        let mut state = self.state();
        state.kernel = kernel;
        state.booted = booted;
    }

    /// `$_ENV`, `$_SERVER` and `putenv()`, as the test sees them.
    pub fn globals(&self) -> MutexGuard<'_, Globals> {
        self.globals.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The globals of [`Self::globals`], to share with the kernels the
    /// test creates (PHP's process has one `$_ENV`, `$_SERVER` and
    /// environment).
    pub fn globals_handle(&self) -> Arc<Mutex<Globals>> {
        Arc::clone(&self.globals)
    }

    /// `$_SERVER[$name] ?? $_ENV[$name]`.
    fn server_or_env(&self, name: &str) -> Option<Value> {
        let globals = self.globals.lock().unwrap_or_else(PoisonError::into_inner);
        let key = Key::from(name);
        let isset = |variables: &PhpArray| {
            variables
                .get(&key)
                .filter(|v| !matches!(v, Value::Null))
                .cloned()
        };
        isset(&globals.server).or_else(|| isset(&globals.env))
    }

    /// `tearDown()` and `tearDownAfterClass()`.
    pub fn tear_down(&self) -> Result<()> {
        let result = self.ensure_kernel_shutdown();
        let mut state = self.state();
        state.class = None;
        state.kernel = None;
        state.booted = false;
        result
    }

    /// `KernelTestCase::getKernelClass()`: `KERNEL_CLASS` from
    /// `$_SERVER` or `$_ENV`.
    pub fn do_get_kernel_class(&self) -> Result<String> {
        let Some(class) = self.server_or_env("KERNEL_CLASS") else {
            return Err(global(
                "LogicException",
                format!(
                    "You must set the KERNEL_CLASS environment variable to the fully-qualified class name of your Kernel in phpunit.xml / phpunit.xml.dist or override the \"{0}::createKernel()\" or \"{0}::getKernelClass()\" method.",
                    self.hooks.class()
                ),
            ));
        };
        Ok(text(&class))
    }

    /// `bootKernel($options)`.
    pub fn boot_kernel(&self, options: &PhpArray) -> Result<TestKernel> {
        self.ensure_kernel_shutdown()?;

        let kernel = self.hooks.create_kernel(self, options)?;
        kernel.boot()?;
        self.set_kernel(Some(kernel.clone()), true);

        // If the cache warmer is registered, it means that the cache has
        // been warmed up, so the current container is not fresh anymore.
        // Let's reboot a fresh one.
        if kernel.get_container()?.initialized("cache_warmer") {
            self.ensure_kernel_shutdown()?;
            self.state().kernel_has_been_rebooted = true;

            let kernel = self.hooks.create_kernel(self, options)?;
            kernel.boot()?;
            self.set_kernel(Some(kernel), true);
        }

        self.kernel()
            .ok_or_else(|| global("LogicException", "The kernel is not set.".to_owned()))
    }

    /// `getContainer()`: the kernel's `test.service_container`, booting
    /// the kernel first if needed.
    pub fn get_container(&self) -> Result<Value> {
        if !self.booted() {
            self.boot_kernel(&PhpArray::new())?;
        }

        let kernel = self.kernel().ok_or_else(|| {
            global(
                "Error",
                "Call to a member function getContainer() on null".to_owned(),
            )
        })?;
        match kernel
            .get_container()?
            .get("test.service_container", InvalidBehavior::Exception)
        {
            Ok(container) => Ok(container.unwrap_or_default()),
            Err(e) if e.is(&ErrorKind::ServiceNotFound) => Err(global(
                "LogicException",
                "Could not find service \"test.service_container\". Try updating the \"framework.test\" config to \"true\".".to_owned(),
            )),
            Err(e) => Err(e),
        }
    }

    /// [`Self::get_container`] as the [`TestContainer`] it is.
    pub fn with_test_container<R>(&self, f: impl FnOnce(&TestContainer) -> Result<R>) -> Result<R> {
        let container = self.get_container()?;
        let test_container = TestContainer::from_value(&container).ok_or_else(|| {
            global(
                "TypeError",
                format!(
                    "{}::getContainer(): Return value must be of type Symfony\\Component\\DependencyInjection\\Container, {} returned",
                    self.hooks.class(),
                    container.debug_type()
                ),
            )
        })?;
        f(test_container)
    }

    /// `createKernel($options)` of `KernelTestCase`.
    pub fn do_create_kernel(&self, options: &PhpArray) -> Result<TestKernel> {
        let class = if let Some(class) = self.class() {
            class
        } else {
            let class = self.hooks.get_kernel_class(self)?;
            self.state().class = Some(class.clone());
            class
        };

        let option = |name: &str| {
            options
                .get(&Key::from(name))
                .filter(|v| !matches!(v, Value::Null))
                .cloned()
        };
        let env = option("environment")
            .or_else(|| self.server_or_env("APP_ENV"))
            .map_or_else(|| "test".to_owned(), |v| text(&v));
        let debug = option("debug")
            .or_else(|| self.server_or_env("APP_DEBUG"))
            .is_none_or(|v| v.is_truthy());

        self.hooks
            .new_kernel(&class, &env, debug)
            .unwrap_or_else(|| Err(global("Error", format!("Class \"{class}\" not found"))))
    }

    /// `ensureKernelShutdown()`: shuts the kernel down if it was used in
    /// the test.
    pub fn ensure_kernel_shutdown(&self) -> Result<()> {
        let Some(kernel) = self.kernel() else {
            return Ok(());
        };
        kernel.boot()?;
        let container = kernel.get_container()?;

        if container.has("test.service_container") {
            // resetting the container removes the kernel, but the state that services keep outside of the container still has to be reset
            if !container.initialized("kernel")
                && let Some(kernel) = kernel.object()
            {
                container.set("kernel", Some(kernel))?;
            }

            let test_container =
                container.get("test.service_container", InvalidBehavior::Exception)?;
            if let Some(test_container) =
                test_container.as_ref().and_then(TestContainer::from_value)
            {
                test_container.reset_state()?;
            }
        }

        if container.has("services_resetter") {
            // Instantiate the service because Container::reset() only
            // resets services that have been used
            container.get("services_resetter", InvalidBehavior::Exception)?;
        }

        kernel.shutdown()?;
        self.state().booted = false;

        // `Kernel::$freshCache` and `SelfCheckingResourceChecker::$cache`
        // do not exist here (see the module documentation).
        self.state().kernel_has_been_rebooted = false;

        if let Some(container) = container.as_container() {
            container.reset();
        }

        Ok(())
    }
}
