//! Port of Symfony\Component\DependencyInjection\Kernel\KernelTrait.php:
//! builds, compiles and holds a kernel's container.
//!
//! The methods are [`AbstractKernel`]'s (`do_*()` where a subclass may
//! override them, [`KernelSubclass`]).
//!
//! Upstream dumps the compiled container to a PHP file
//! (`PhpDumper`, `ConfigCache`, a `.lock` file, the deprecation log,
//! `<Class>.bundles.php`) and `require`s it, and later
//! boots reuse the file while it is fresh. There is no PHP to dump or
//! require here (the Rust emitter replaces the dumper): the compiled
//! `ContainerBuilder` is the booted container, built again on each boot
//! of a kernel without one, and no file is written or read except
//! `CACHEDIR.TAG` and the compiler log. All the bundles are created when the kernel boots, so
//! none is lazy (`isLazyBundle()`).
//! `config/bundles.php` is the subclass's Rust port of it
//! ([`KernelSubclass::bundles_file`]), and bundle classes are created
//! through [`BundleClasses`]. `configureContainer()` always gets the
//! `ContainerConfigurator`. A kernel is not itself an extension or a
//! compiler pass, nor is a bundle a compiler pass.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/dependency-injection Kernel/KernelTrait.php

use std::collections::HashSet;
use std::sync::Arc;

use php2rs_compatibility_tools::value::filter::{
    FILTER_NULL_ON_FAILURE, FILTER_VALIDATE_BOOL, FILTER_VALIDATE_INT, filter_var,
};
use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_config::loader::{DelegatingLoader, LoaderInterface, LoaderResolver};

use super::abstract_kernel::{AbstractKernel, Built, BundleClasses, KernelSubclass, global};
use crate::compiler::{MergeExtensionConfigurationPass, Pass, PassType};
use crate::container_builder::{ContainerBuilder, TrackContents};
use crate::container_interface::ContainerInterface;
use crate::exception::Result;
use crate::kernel::{BundleInterface, FileLocator, KernelInterface};
use crate::loader::configurator::{ContainerConfigurator, set_value_pre_processor};
use crate::loader::{
    ClosureLoader, DirectoryLoader, GlobFileLoader, IgnoreErrors, IniFileLoader, PhpFileLoader,
    SharedContainer, YamlFileLoader, lock, shared,
};
use crate::reference::Reference;

/// The content of the `CACHEDIR.TAG` file of the cache and build
/// directories.
const CACHEDIR_TAG: &str = "Signature: 8a477f597d28d172789f06886806bc55\n# This file is a cache directory tag created by Symfony.\n# For information about cache directory tags, see https://bford.info/cachedir/\n";

/// `str_replace('%', '%%', $path)`.
fn escape(path: &str) -> String {
    path.replace('%', "%%")
}

/// `realpath($path) ?: $path`.
fn realpath_or(path: &str) -> String {
    symfony_finder::fs::realpath(path.as_bytes()).map_or_else(
        || path.to_owned(),
        |p| String::from_utf8_lossy(&p).into_owned(),
    )
}

/// What `getShareDir()`/`getLogDir()` make of `$_SERVER`'s directory.
enum EnvDir {
    /// A false boolean: no directory.
    Off,
    /// A directory.
    Dir(String),
    /// Anything else: the default.
    Default,
}

/// `filter_var($dir, FILTER_VALIDATE_BOOL, FILTER_NULL_ON_FAILURE) ??
/// $dir`, then `false` or a string.
fn bool_or_dir(dir: &Value) -> EnvDir {
    let filtered = filter_var(
        dir,
        FILTER_VALIDATE_BOOL,
        &Value::from(FILTER_NULL_ON_FAILURE),
    )
    .unwrap_or(Value::Null);
    match (filtered, dir) {
        (Value::Bool(false), _) => EnvDir::Off,
        (Value::Null, Value::String(s)) => EnvDir::Dir(s.to_string_lossy().into_owned()),
        _ => EnvDir::Default,
    }
}

impl<K: KernelSubclass> AbstractKernel<K> {
    /// `$_SERVER[$name] ?? null`.
    fn server(&self, name: &str) -> Option<Value> {
        self.globals()
            .server
            .get(&Key::from(name))
            .filter(|v| !matches!(v, Value::Null))
            .cloned()
    }

    /// `getCacheDir()`.
    pub fn do_get_cache_dir(&self) -> Result<String> {
        if let Some(dir) = self.server("APP_CACHE_DIR") {
            return self.get_env_dir(
                &dir.to_php_string()
                    .map_or_default(|s| s.to_string_lossy().into_owned()),
            );
        }

        Ok(format!(
            "{}/var/cache/{}",
            self.project_dir()?,
            self.environment()
        ))
    }

    /// `getBuildDir()`.
    pub fn do_get_build_dir(&self) -> Result<String> {
        if let Some(dir) = self.server("APP_BUILD_DIR") {
            return self.get_env_dir(
                &dir.to_php_string()
                    .map_or_default(|s| s.to_string_lossy().into_owned()),
            );
        }

        self.subclass().get_cache_dir(self)
    }

    /// `getShareDir()`.
    pub fn do_get_share_dir(&self) -> Result<Option<String>> {
        if let Some(dir) = self.server("APP_SHARE_DIR") {
            match bool_or_dir(&dir) {
                EnvDir::Off => return Ok(None),
                EnvDir::Dir(dir) => return self.get_env_dir(&dir).map(Some),
                EnvDir::Default => {}
            }
        }

        self.subclass().get_cache_dir(self).map(Some)
    }

    /// `getLogDir()`.
    pub fn do_get_log_dir(&self) -> Result<Option<String>> {
        if let Some(dir) = self.server("APP_LOG_DIR") {
            match bool_or_dir(&dir) {
                EnvDir::Off => return Ok(None),
                EnvDir::Dir(dir) => return self.get_env_dir(&dir).map(Some),
                EnvDir::Default => {}
            }
        }

        Ok(Some(format!("{}/var/log", self.project_dir()?)))
    }

    /// `initializeBundles()`: the bundle list is not cached.
    pub fn do_initialize_bundles(&self) -> Result<()> {
        {
            let mut state = self.state();
            state.bundles = Vec::new();
            state.bundle_classes = Vec::new();
        }
        let mut bundles = Vec::new();
        let mut registered = HashSet::new();
        for bundle in self.subclass().register_bundles(self)? {
            self.register_bundle(bundle, &mut registered, &mut bundles)?;
        }

        let mut state = self.state();
        state.bundle_classes = bundles
            .iter()
            .map(|(name, b): &(String, Arc<dyn BundleInterface>)| {
                (name.clone(), b.class().to_owned())
            })
            .collect();
        state.bundles = bundles;
        Ok(())
    }

    /// Sets the bundles, as an `initializeBundles()` override does
    /// (`$this->bundles = ...`).
    pub fn set_bundles(&self, bundles: Vec<(String, Arc<dyn BundleInterface>)>) {
        let mut state = self.state();
        state.bundle_classes = bundles
            .iter()
            .map(|(name, b)| (name.clone(), b.class().to_owned()))
            .collect();
        state.bundles = bundles;
    }

    /// `initializeContainer()`: builds and compiles the container, which
    /// becomes the kernel's, with the kernel as its `kernel` service.
    ///
    /// Without debug, a kernel that boots again after `shutdown()` does not
    /// compile the container again, as PHP takes the dumped one. So an
    /// application can give each request its own services at a low cost:
    /// with `shutdown()` after each request.
    pub fn do_initialize_container(&self) -> Result<()> {
        let class = self.get_container_class()?;
        let dir = self.get_effective_build_dir()?;
        self.state().container = None;

        let container = match self.built_container(&class, &dir) {
            Some(container) => container,
            None => self.compile_container(class, dir)?,
        };

        lock(&container).set("kernel", Some(self.to_value()?))?;
        let container: Arc<dyn ContainerInterface> = container;
        self.state().container = Some(container);
        Ok(())
    }

    /// Whether the next `initializeContainer()` takes the container that
    /// this kernel built before: `filemtime($cachePath) === $oldMtime`.
    ///
    /// # Errors
    ///
    /// What the subclass throws for the class or the build directory.
    pub fn has_built_container(&self) -> Result<bool> {
        let class = self.get_container_class()?;
        let dir = self.get_effective_build_dir()?;
        let state = self.state();
        let built = state.built.as_ref();
        Ok(built.is_some_and(|built| built.class == class && built.dir == dir))
    }

    /// A new container of the class `class` that this kernel built in `dir`.
    fn built_container(&self, class: &str, dir: &str) -> Option<SharedContainer> {
        let container = self
            .state()
            .built
            .as_ref()
            .filter(|built| built.class == class && built.dir == dir)?
            .container
            .instantiate();
        let container = Arc::new(std::sync::Mutex::new(container));
        lock(&container).set_shared(Arc::downgrade(&container));
        Some(container)
    }

    /// The container of class `class`, built and compiled; its log goes
    /// to `dir`.
    fn compile_container(&self, class: String, dir: String) -> Result<SharedContainer> {
        self.state().built = None;
        let container = self.build_container()?;
        // The builder reads env vars from the kernel's `$_ENV` and
        // `$_SERVER`: while it compiles, for the options that must be
        // known, and as the dumped container, when it creates services.
        lock(&container).set_env_var_resolver(Arc::new(
            crate::container_builder::GlobalsEnvVarResolver(self.globals_handle()),
        ));
        // A compiler pass can create a service, and a service can have
        // closures that call the builder.
        lock(&container).set_shared(Arc::downgrade(&container));
        let compiled = lock(&container).compile(false);
        let log = lock(&container).get_compiler().get_log().join("\n");
        // file_put_contents() with "@": a failure is ignored
        let _ = std::fs::write(format!("{dir}/{class}Compiler.log"), log);
        compiled?;
        // The builder runs as the dumped container: `initialized()`
        // follows its aliases.
        lock(&container).run_as_dumped_container();
        // `dumpContainer()`: the build time the dumped container is given.
        let build_time = {
            let builder = lock(&container);
            if builder.has_parameter("kernel.container_build_time") {
                php2rs_compatibility_tools::value::ops::to_int(
                    &builder.get_parameter("kernel.container_build_time")?,
                )
            } else {
                // `filter_var($_SERVER['SOURCE_DATE_EPOCH'] ?? null,
                // \FILTER_VALIDATE_INT, \FILTER_NULL_ON_FAILURE) ?? time()`
                let epoch = self
                    .globals()
                    .server
                    .get(&Key::from("SOURCE_DATE_EPOCH"))
                    .map(|v| {
                        filter_var(v, FILTER_VALIDATE_INT, &Value::Int(FILTER_NULL_ON_FAILURE))
                    });
                match epoch {
                    Some(Ok(Value::Int(epoch))) => epoch,
                    _ => std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(i64::MAX)),
                }
            }
        };
        lock(&container).add_build_parameters(build_time);
        lock(&container).set_shared(Arc::downgrade(&container));
        // PHP checks with debug if the dumped container is still fresh
        if !self.debug() {
            let container = lock(&container).instantiate();
            self.state().built = Some(Built {
                class,
                dir,
                container,
            });
        }
        Ok(container)
    }

    /// `initializeContainer()` with a fresh cache: the compiled container
    /// (`$this->container = require $cachePath;`, here the container
    /// `symfony-di-emitter` compiled at build time, where Cargo keeps it
    /// fresh) becomes the kernel's, with the kernel as its `kernel`
    /// service (`$this->container->set('kernel', $this)`).
    pub fn do_initialize_compiled_container(
        &self,
        container: Arc<crate::container::Container>,
    ) -> Result<()> {
        self.state().container = None;
        container.set("kernel", Some(self.to_value()?))?;
        let container: Arc<dyn ContainerInterface> = container;
        self.state().container = Some(container);
        Ok(())
    }

    /// `get_parent_class($class)` from the kernel's class registry; `''`
    /// (PHP's `false` in a string) when it has none.
    fn parent_class(&self, class: &str) -> String {
        self.subclass()
            .class_registry()
            .and_then(|classes| classes.class(class))
            .and_then(|metadata| metadata.parent.clone())
            .unwrap_or_default()
    }

    /// `getContainerClass()`: the subclass's.
    pub fn get_container_class(&self) -> Result<String> {
        self.subclass().get_container_class(self)
    }

    /// `getContainerClass()` of `KernelTrait`.
    pub fn do_get_container_class(&self) -> Result<String> {
        let mut environment = self.environment().to_owned();
        if let Some(first) = environment.get(..1) {
            let upper = first.to_ascii_uppercase();
            environment.replace_range(..1, &upper);
        }
        // an anonymous class is named by its parent and the hash of its
        // name
        let mut class = self.subclass().class().to_owned();
        if class.contains("@anonymous\0") {
            class = format!(
                "{}{}",
                self.parent_class(&class),
                ContainerBuilder::hash(&Value::from(class.as_str())).replace('.', "_")
            );
        }
        let class = format!(
            "{}{environment}{}Container",
            class.replace('\\', "_"),
            if self.debug() { "Debug" } else { "" }
        );

        // /^[a-zA-Z_\x7f-\xff][a-zA-Z0-9_\x7f-\xff]*$/
        let valid = class.bytes().enumerate().all(|(i, b)| {
            b == b'_' || b >= 0x7f || b.is_ascii_alphabetic() || (i > 0 && b.is_ascii_digit())
        }) && !class.is_empty();
        if !valid {
            return Err(global(
                "InvalidArgumentException",
                format!(
                    "The environment \"{}\" contains invalid characters, it can only contain characters allowed in PHP class names.",
                    self.environment()
                ),
            ));
        }

        Ok(class)
    }

    /// `buildContainer()`.
    pub fn build_container(&self) -> Result<SharedContainer> {
        for (name, dir) in [
            ("cache", self.subclass().get_cache_dir(self)?),
            ("build", self.get_effective_build_dir()?),
        ] {
            let path = std::path::Path::new(&dir);
            if !path.is_dir() {
                if std::fs::create_dir_all(path).is_err() && !path.is_dir() {
                    return Err(global(
                        "RuntimeException",
                        format!("Unable to create the \"{name}\" directory ({dir})."),
                    ));
                }
            } else if std::fs::metadata(path).is_ok_and(|m| m.permissions().readonly()) {
                return Err(global(
                    "RuntimeException",
                    format!("Unable to write in the \"{name}\" directory ({dir})."),
                ));
            }

            // Tag the directory so backup tools can skip it; see https://bford.info/cachedir/
            let tag = path.join("CACHEDIR.TAG");
            if !tag.is_file() {
                // file_put_contents() with "@": a failure is ignored
                let _ = std::fs::write(tag, CACHEDIR_TAG);
            }
        }

        let mut container = self.get_container_builder()?;
        container.add_object_resource(self.subclass().class())?;
        self.prepare_container(&mut container)?;
        let container = shared(container);
        let loader = self.get_container_loader(&container)?;
        self.subclass()
            .register_container_configuration(self, &container, &loader)?;

        Ok(container)
    }

    /// `prepareContainer($container)`.
    pub fn prepare_container(&self, container: &mut ContainerBuilder) -> Result<()> {
        let bundles = self.bundles();
        for (_, bundle) in &bundles {
            if let Some(extension) = bundle.get_container_extension()? {
                container.register_extension(extension);
            }
            if self.debug() {
                container.add_object_resource(bundle.class())?;
            }
            if let Some(pass) = bundle.compiler_pass() {
                container.add_compiler_pass(pass, PassType::BeforeOptimization, -10000)?;
            }
        }

        for (_, bundle) in &bundles {
            bundle.build(container)?;
        }

        self.subclass().build(self, container)?;

        let extensions = container
            .get_extensions()
            .values()
            .map(|extension| extension.get_alias())
            .collect();

        // ensure registered extensions are implicitly loaded
        container
            .get_compiler_pass_config()
            .set_merge_pass(Pass::new(MergeExtensionConfigurationPass::with_extensions(
                extensions,
            )));
        Ok(())
    }

    /// `getContainerBuilder()`.
    pub fn get_container_builder(&self) -> Result<ContainerBuilder> {
        let mut container = ContainerBuilder::new();
        if let Some(classes) = self.subclass().class_registry() {
            container.set_class_registry(crate::env_var_classes::with_run_time_classes(classes));
        }
        container.set_bundle_classes(self.subclass().bundle_classes().clone());
        let parameters = self.subclass().get_kernel_parameters(self)?;
        container.get_parameter_bag_mut().add(&parameters)?;
        if let Some(extension) = self.subclass().extension(self) {
            container.register_extension(extension);
        }
        if let Some(pass) = self.subclass().compiler_pass(self) {
            container.add_compiler_pass(pass, PassType::BeforeOptimization, -10000)?;
        }

        Ok(container)
    }

    /// `getContainerLoader($container)`.
    pub fn get_container_loader(
        &self,
        container: &SharedContainer,
    ) -> Result<Arc<dyn LoaderInterface>> {
        let env = self.environment().to_owned();
        let env = Some(env.as_str());
        let kernel: Arc<dyn KernelInterface> = self.arc()?;
        let locator = Arc::new(FileLocator::new(kernel));
        let php = PhpFileLoader::new(container.clone(), locator.clone(), env, false);
        self.subclass().register_php_files(&php);
        let resolver = LoaderResolver::new(vec![
            YamlFileLoader::new(container.clone(), locator.clone(), env, false),
            IniFileLoader::new(container.clone(), locator.clone(), env, false),
            php,
            GlobFileLoader::new(container.clone(), locator.clone(), env, false),
            DirectoryLoader::new(container.clone(), locator, env, false),
            ClosureLoader::new(container.clone(), env),
        ]);

        Ok(DelegatingLoader::new(resolver))
    }

    /// `getConfigDir()`: `KernelTrait`'s.
    pub fn do_get_config_dir(&self) -> Result<String> {
        Ok(format!("{}/config", self.project_dir()?))
    }

    /// `getConfigDir()`, as the subclass answers it.
    pub fn get_config_dir(&self) -> Result<String> {
        self.subclass().get_config_dir(self)
    }

    /// `getBundlesPath()`.
    pub fn get_bundles_path(&self) -> Result<String> {
        Ok(format!("{}/bundles.php", self.get_config_dir()?))
    }

    /// `configureContainer($container)`: the `packages` and `services`
    /// files of the config directory.
    pub fn do_configure_container(&self, container: &ContainerConfigurator) -> Result<()> {
        let config = self.get_config_dir()?;
        // preg_replace('{/config$}', '/{config}', ...)
        let config_dir = match config.strip_suffix("/config") {
            Some(base) => format!("{base}/{{config}}"),
            None => config.clone(),
        };
        let env = self.environment();
        let import = |resource: String| {
            container.import(&resource, None, IgnoreErrors::Bool(false), &Value::Null)
        };

        import(format!("{config_dir}/{{packages}}/*.{{php,yaml}}"))?;
        import(format!("{config_dir}/{{packages}}/{env}/*.{{php,yaml}}"))?;

        if symfony_finder::fs::is_file(format!("{config}/services.yaml").as_bytes()) {
            import(format!("{config_dir}/services.yaml"))?;
            import(format!("{config_dir}/{{services}}_{env}.yaml"))?;
        } else {
            import(format!("{config_dir}/{{services}}.php"))?;
            import(format!("{config_dir}/{{services}}_{env}.php"))?;
        }
        Ok(())
    }

    /// `getBundlesDefinition()`: `config/bundles.php` with the bundles its
    /// bundles require.
    pub fn do_get_bundles_definition(&self) -> Result<Vec<(String, PhpArray)>> {
        let bundles_path = self.get_bundles_path()?;
        let bundles = if symfony_finder::fs::is_file(bundles_path.as_bytes()) {
            self.subclass().bundles_file(&bundles_path).ok_or_else(|| {
                global(
                    "LogicException",
                    format!("No Rust port of the PHP file \"{bundles_path}\" is registered."),
                )
            })?
        } else {
            PhpArray::new()
        };
        let bundles: Vec<(String, PhpArray)> = bundles
            .iter()
            .map(|(class, envs)| {
                (
                    String::from_utf8_lossy(&class.bytes()).into_owned(),
                    match envs {
                        Value::Array(envs) => envs.clone(),
                        _ => PhpArray::new(),
                    },
                )
            })
            .collect();

        let mut resolved = Vec::new();
        for (class, envs) in &bundles {
            self.resolve_required_bundles(
                class,
                envs,
                &bundles,
                &mut resolved,
                &mut HashSet::new(),
            );
        }

        Ok(resolved)
    }

    /// `registerBundles()`: the bundles enabled in this environment.
    pub fn do_register_bundles(&self) -> Result<Vec<Arc<dyn BundleInterface>>> {
        let mut bundles = Vec::new();
        for (class, envs) in self.subclass().get_bundles_definition(self)? {
            let enabled = envs
                .get(&Key::from(self.environment()))
                .or_else(|| envs.get(&Key::from("all")))
                .is_some_and(Value::is_truthy);
            if enabled {
                bundles.push(self.subclass().bundle_classes().instantiate(&class)?);
            }
        }
        Ok(bundles)
    }

    /// `getEffectiveBuildDir()`.
    pub fn do_get_effective_build_dir(&self) -> Result<String> {
        self.subclass().get_build_dir(self)
    }

    /// `getEffectiveBuildDir()`, as the subclass answers it.
    pub fn get_effective_build_dir(&self) -> Result<String> {
        self.subclass().get_effective_build_dir(self)
    }

    /// `registerContainerConfiguration($loader)`: what its closure does
    /// to the container, called directly.
    pub fn do_register_container_configuration(
        &self,
        container: &SharedContainer,
        loader: &Arc<dyn LoaderInterface>,
    ) -> Result<()> {
        {
            let mut builder = lock(container);
            builder.file_exists(&self.get_bundles_path()?, &TrackContents::Yes)?;
            let services = format!("{}/services.yaml", self.get_config_dir()?);
            builder.file_exists(&services, &TrackContents::Yes)?;
        }

        // `get_parent_class()` of an anonymous kernel class
        let kernel_class = self.subclass().class().to_owned();
        let kernel_class = if kernel_class.contains("@anonymous\0") {
            self.parent_class(&kernel_class)
        } else {
            kernel_class
        };

        {
            let mut builder = lock(container);
            if !builder.has_definition("kernel") {
                let definition = builder.register("kernel", Some(&kernel_class))?;
                definition.set_synthetic(true);
                definition.set_public(true);
            }
        }

        let file = self.subclass().file_name().unwrap_or_default();
        let kernel: Arc<dyn KernelInterface> = self.arc()?;
        let kernel_loader = PhpFileLoader::new(
            container.clone(),
            Arc::new(FileLocator::new(kernel)),
            Some(self.environment()),
            false,
        );
        self.subclass().register_php_files(&kernel_loader);
        if let Ok(resolver) = loader.get_resolver() {
            kernel_loader.set_resolver(resolver);
        }
        kernel_loader
            .file_loader()
            .set_current_dir(&php2rs_compatibility_tools::value::path::dirname_str(&file));

        // `!is_a(ContainerConfigurator::class, $configuratorClass, true)`:
        // ContainerConfigurator extends AbstractConfigurator.
        let takes_builder = self.subclass().configure_container_type().is_some_and(|type_| {
            ![
                "Symfony\\Component\\DependencyInjection\\Loader\\Configurator\\ContainerConfigurator",
                "Symfony\\Component\\DependencyInjection\\Loader\\Configurator\\AbstractConfigurator",
            ]
            .iter()
            .any(|class| class.eq_ignore_ascii_case(type_.trim_start_matches('\\')))
        });
        if takes_builder {
            let configurator = ContainerConfigurator::new(
                container.clone(),
                kernel_loader,
                &file,
                &file,
                Some(self.environment()),
            );
            return self
                .subclass()
                .configure_container(self, &configurator, loader, container);
        }

        let this = self.to_value()?;
        set_value_pre_processor(Some(Arc::new(move |value: Value, _| {
            if value.identical(&this) {
                Reference::new("kernel").into()
            } else {
                value
            }
        })));

        let configurator = ContainerConfigurator::new(
            container.clone(),
            kernel_loader.clone(),
            &file,
            &file,
            Some(self.environment()),
        );
        let configured =
            self.subclass()
                .configure_container(self, &configurator, loader, container);
        drop(configurator);
        kernel_loader.file_loader().state().instanceof = PhpArray::new();
        let registered = kernel_loader
            .file_loader()
            .register_aliases_for_singly_implemented_interfaces();
        set_value_pre_processor(None);
        configured?;
        registered?;

        lock(container)
            .set_alias(&kernel_class, "kernel")?
            .set_public(true);
        Ok(())
    }

    /// `getKernelParameters()`.
    #[expect(clippy::too_many_lines, reason = "one upstream method")]
    pub fn do_get_kernel_parameters(&self) -> Result<PhpArray> {
        let mut bundles = PhpArray::new();
        let mut bundles_metadata = PhpArray::new();

        for (name, bundle) in self.bundles() {
            bundles.insert(Key::from(name.as_str()), Value::from(bundle.class()));
            let mut metadata = PhpArray::new();
            metadata.insert(Key::from("path"), Value::from(escape(&bundle.get_path())));
            bundles_metadata.insert(Key::from(name.as_str()), Value::Array(metadata));
        }

        let definition = self.subclass().get_bundles_definition(self)?;
        let allowed = self.subclass().get_allowed_envs();
        let mut known_envs: Vec<String> = Vec::new();
        if allowed.is_empty() {
            for (_, envs) in &definition {
                for (env, _) in envs.iter() {
                    let env = String::from_utf8_lossy(&env.bytes()).into_owned();
                    if !known_envs.contains(&env) {
                        known_envs.push(env);
                    }
                }
            }
            if !known_envs.iter().any(|e| e == self.environment()) {
                known_envs.push(self.environment().to_owned());
            }
            known_envs.retain(|e| e != "all");
        } else if !allowed.iter().any(|e| e == self.environment()) {
            return Err(global(
                "InvalidArgumentException",
                format!(
                    "The environment \"{}\" is not registered as allowed by \"{}::getAllowedEnvs()\".",
                    self.environment(),
                    self.subclass().class()
                ),
            ));
        } else {
            for env in allowed {
                if !known_envs.contains(&env) {
                    known_envs.push(env);
                }
            }
        }

        let build_dir = self.get_effective_build_dir()?;
        let cache_dir =
            if self.subclass().get_cache_dir(self)? == self.subclass().get_build_dir(self)? {
                build_dir.clone()
            } else {
                self.subclass().get_cache_dir(self)?
            };
        let mut definition_value = PhpArray::new();
        for (class, envs) in definition {
            definition_value.insert(Key::from(class.as_str()), Value::Array(envs));
        }

        let mut parameters = PhpArray::new();
        let mut set = |name: &str, value: Value| {
            parameters.insert(Key::from(name), value);
        };
        let project_dir = self.project_dir()?;
        set(
            "kernel.project_dir",
            Value::from(escape(&realpath_or(&project_dir))),
        );
        set("kernel.environment", Value::from(self.environment()));
        set(
            "kernel.runtime_environment",
            Value::from("%env(default:kernel.environment:APP_RUNTIME_ENV)%"),
        );
        set(
            "kernel.runtime_mode",
            Value::from("%env(query_string:default:container.runtime_mode:APP_RUNTIME_MODE)%"),
        );
        set(
            "kernel.runtime_mode.web",
            Value::from("%env(bool:default::key:web:default:kernel.runtime_mode:)%"),
        );
        set(
            "kernel.runtime_mode.cli",
            Value::from("%env(not:default:kernel.runtime_mode.web:)%"),
        );
        set(
            "kernel.runtime_mode.worker",
            Value::from("%env(int:default::key:worker:default:kernel.runtime_mode:)%"),
        );
        set("kernel.debug", Value::Bool(self.debug()));
        set(
            "kernel.build_dir",
            Value::from(escape(&realpath_or(&build_dir))),
        );
        set(
            "kernel.cache_dir",
            Value::from(escape(&realpath_or(&cache_dir))),
        );
        set("kernel.bundles", Value::Array(bundles));
        set("kernel.bundles_metadata", Value::Array(bundles_metadata));
        set(
            "kernel.container_class",
            Value::from(self.get_container_class()?),
        );
        set(
            ".kernel.config_dir",
            Value::from(escape(&self.get_config_dir()?)),
        );
        set(".kernel.bundles_definition", Value::Array(definition_value));
        set(
            ".container.known_envs",
            Value::Array(PhpArray::list(known_envs.into_iter().map(Value::from))),
        );
        if let Some(dir) = self.subclass().get_log_dir(self)? {
            set("kernel.logs_dir", Value::from(escape(&realpath_or(&dir))));
        }
        if let Some(dir) = self.subclass().get_share_dir(self)? {
            set("kernel.share_dir", Value::from(escape(&realpath_or(&dir))));
        }

        Ok(parameters)
    }

    /// `getEnvDir($dir)`.
    fn get_env_dir(&self, dir: &str) -> Result<String> {
        let env = self.environment();
        let bytes = dir.as_bytes();
        if matches!(bytes.first(), Some(b'/' | b'\\')) {
            return Ok(format!("{dir}/{env}"));
        }
        if cfg!(windows)
            && bytes.get(1) == Some(&b':')
            && bytes
                .first()
                .is_some_and(|&c| (65..=122).contains(&c) && !b"[]^_`".contains(&c))
        {
            return Ok(format!("{dir}/{env}"));
        }

        Ok(format!("{}/{dir}/{env}", self.project_dir()?))
    }

    /// `resolveRequiredBundles($class, $envs, $bundles, $resolved,
    /// $visiting)`.
    fn resolve_required_bundles(
        &self,
        class: &str,
        envs: &PhpArray,
        bundles: &[(String, PhpArray)],
        resolved: &mut Vec<(String, PhpArray)>,
        visiting: &mut HashSet<String>,
    ) {
        if resolved.iter().any(|(c, _)| c == class) || visiting.contains(class) {
            return;
        }

        let classes: &BundleClasses = self.subclass().bundle_classes();
        if !classes.exists(class) {
            resolved.push((class.to_owned(), envs.clone()));
            return;
        }

        visiting.insert(class.to_owned());

        for required in classes.required(class) {
            if required.ignore_on_invalid && !classes.exists(&required.class) {
                continue;
            }
            if !bundles.iter().any(|(c, _)| *c == required.class) {
                self.resolve_required_bundles(&required.class, envs, bundles, resolved, visiting);
            }
        }

        resolved.push((class.to_owned(), envs.clone()));
    }

    /// `registerBundle($bundle, $registered)`.
    fn register_bundle(
        &self,
        bundle: Arc<dyn BundleInterface>,
        registered: &mut HashSet<String>,
        bundles: &mut Vec<(String, Arc<dyn BundleInterface>)>,
    ) -> Result<()> {
        let class = bundle.class().to_owned();

        if registered.contains(&class) {
            return Ok(());
        }
        registered.insert(class.clone());

        let classes = self.subclass().bundle_classes();
        for required in classes.required(&class) {
            if registered.contains(&required.class) {
                continue;
            }
            if required.ignore_on_invalid && !classes.exists(&required.class) {
                continue;
            }
            self.register_bundle(classes.instantiate(&required.class)?, registered, bundles)?;
        }

        let name = bundle.get_name();
        if bundles.iter().any(|(n, _)| *n == name) {
            return Err(global(
                "LogicException",
                format!("Trying to register two bundles with the same name \"{name}\"."),
            ));
        }
        bundles.push((name, bundle));
        Ok(())
    }
}
