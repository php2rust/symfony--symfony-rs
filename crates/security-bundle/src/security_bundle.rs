//! Port of Symfony\Bundle\SecurityBundle\SecurityBundle.php: the bundle,
//! which adds the factories to the `security` extension and registers
//! the compiler passes.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-bundle SecurityBundle.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_dependency_injection::compiler::{Pass, PassType};
use symfony_dependency_injection::container_builder::ContainerBuilder;
use symfony_dependency_injection::exception::Result;
use symfony_dependency_injection::extension::ExtensionInterface;
use symfony_event_dispatcher::dependency_injection::AddEventAliasesPass;
use symfony_http_kernel::bundle::{Bundle, BundleSubclass};

use crate::dependency_injection::SecurityExtension;
use crate::dependency_injection::compiler::{
    AddExpressionLanguageProvidersPass, AddSecurityVotersPass, AddSessionDomainConstraintPass,
    MakeFirewallsEventDispatcherTraceablePass, RegisterCsrfFeaturesPass,
    RegisterDebugRoleHierarchyPass, RegisterEntryPointPass,
    RegisterGlobalSecurityEventListenersPass, RegisterLdapLocatorPass,
    RegisterTokenUsageTrackingPass, RemoveSecurityDataCollectorListenerPass,
    RemoveUnusedChannelListenerPass, ReplaceDecoratedRememberMeHandlerPass,
    SortFirewallListenersPass,
};
use crate::dependency_injection::security::access_token::{
    CasTokenHandlerFactory, OAuth2TokenHandlerFactory, OidcTokenHandlerFactory,
    OidcUserInfoTokenHandlerFactory, ServiceTokenHandlerFactory,
};
use crate::dependency_injection::security::factory::form_login_ldap_factory::form_login_ldap_factory;
use crate::dependency_injection::security::factory::http_basic_ldap_factory::http_basic_ldap_factory;
use crate::dependency_injection::security::factory::json_login_ldap_factory::json_login_ldap_factory;
use crate::dependency_injection::security::factory::{
    AccessTokenFactory, CustomAuthenticatorFactory, FormLoginFactory, HttpBasicFactory,
    JsonLoginFactory, LoginLinkFactory, LoginThrottlingFactory, OidcLoginFactory,
    RememberMeFactory, RemoteUserFactory, X509Factory,
};
use crate::dependency_injection::security::user_provider::{
    InMemoryFactory, LdapFactory, OidcFactory,
};

/// `array_merge(AuthenticationEvents::ALIASES, SecurityEvents::ALIASES)`.
const EVENT_ALIASES: [(&str, &str); 3] = [
    (
        "Symfony\\Component\\Security\\Core\\Event\\AuthenticationSuccessEvent",
        "security.authentication.success",
    ),
    (
        "Symfony\\Component\\Security\\Http\\Event\\InteractiveLoginEvent",
        "security.interactive_login",
    ),
    (
        "Symfony\\Component\\Security\\Http\\Event\\SwitchUserEvent",
        "security.switch_user",
    ),
];

/// `class SecurityBundle extends Bundle`.
#[derive(Debug, Default, Clone, Copy)]
pub struct SecurityBundle;

impl SecurityBundle {
    /// `SecurityBundle::class`.
    pub const CLASS: &'static str = "Symfony\\Bundle\\SecurityBundle\\SecurityBundle";

    /// `new SecurityBundle()`. The bundle's `Resources/views` directory
    /// exists under `vendor://`, as in PHP's install: `TwigBundle` adds it
    /// to the Twig loader as the `Security` namespace. The
    /// web profiler bundle has the profiler's template and embeds it: here
    /// only its presence is, when that bundle is not installed.
    pub fn new() -> Bundle<Self> {
        let panel = "symfony/security-bundle/Resources/views/Collector/security.html.twig";
        if !symfony_finder::fs::is_file(
            format!("{}://{panel}", symfony_finder::embedded::SCHEME).as_bytes(),
        ) {
            symfony_finder::embedded::embed(panel, b"");
        }
        Bundle::new(Self::CLASS, Self)
    }
}

impl SecurityBundle {
    /// What `build()` does to the `security` extension: adds the
    /// authenticator and user provider factories.
    pub fn add_factories(extension: &SecurityExtension) {
        extension.add_authenticator_factory(Arc::new(FormLoginFactory::new()));
        extension.add_authenticator_factory(Arc::new(form_login_ldap_factory()));
        extension.add_authenticator_factory(Arc::new(JsonLoginFactory::new()));
        extension.add_authenticator_factory(Arc::new(json_login_ldap_factory()));
        extension.add_authenticator_factory(Arc::new(HttpBasicFactory));
        extension.add_authenticator_factory(Arc::new(http_basic_ldap_factory()));
        extension.add_authenticator_factory(Arc::new(RememberMeFactory::new()));
        extension.add_authenticator_factory(Arc::new(X509Factory));
        extension.add_authenticator_factory(Arc::new(RemoteUserFactory));
        extension.add_authenticator_factory(Arc::new(CustomAuthenticatorFactory));
        extension.add_authenticator_factory(Arc::new(LoginThrottlingFactory));
        extension.add_authenticator_factory(Arc::new(LoginLinkFactory::new()));
        extension.add_authenticator_factory(Arc::new(OidcLoginFactory::new()));
        extension.add_authenticator_factory(Arc::new(AccessTokenFactory::new(vec![
            Arc::new(ServiceTokenHandlerFactory),
            Arc::new(OidcUserInfoTokenHandlerFactory),
            Arc::new(OidcTokenHandlerFactory),
            Arc::new(CasTokenHandlerFactory),
            Arc::new(OAuth2TokenHandlerFactory),
        ])));
        extension.add_user_provider_factory(Arc::new(InMemoryFactory));
        extension.add_user_provider_factory(Arc::new(LdapFactory));
        extension.add_user_provider_factory(Arc::new(OidcFactory));
    }
}

impl BundleSubclass for SecurityBundle {
    fn file_name(&self) -> String {
        "vendor://symfony/security-bundle/SecurityBundle.php".to_owned()
    }

    #[expect(
        clippy::too_many_lines,
        reason = "one upstream method, kept in its order"
    )]
    fn build(bundle: &Bundle<Self>, container: &mut ContainerBuilder) -> Result<()> {
        // parent::build($container) does nothing. The factories are added
        // in create_container_extension(), as the extension is made.
        let _ = bundle;

        // Rust only: the bundle's run-time classes get their Rust
        // constructors, as PHP's autoloader finds them once the bundle is
        // installed.
        let mut classes = (*container.class_registry()).clone();
        classes.adopt_implementations(&crate::run_time_classes());
        container.set_class_registry(std::sync::Arc::new(classes));

        let add = |container: &mut ContainerBuilder, pass: Pass, type_: PassType, priority: i64| {
            container
                .add_compiler_pass(pass, type_, priority)
                .map(|_| ())
        };
        add(
            container,
            Pass::new(AddExpressionLanguageProvidersPass::new()),
            PassType::BeforeOptimization,
            0,
        )?;
        add(
            container,
            Pass::new(AddSecurityVotersPass::new()),
            PassType::BeforeOptimization,
            0,
        )?;
        add(
            container,
            Pass::new(AddSessionDomainConstraintPass::new()),
            PassType::BeforeOptimization,
            0,
        )?;
        add(
            container,
            Pass::new(RegisterCsrfFeaturesPass::new()),
            PassType::BeforeOptimization,
            0,
        )?;
        add(
            container,
            Pass::new(RegisterTokenUsageTrackingPass::new()),
            PassType::BeforeOptimization,
            200,
        )?;
        add(
            container,
            Pass::new(RegisterLdapLocatorPass::new()),
            PassType::BeforeOptimization,
            0,
        )?;
        add(
            container,
            Pass::new(RemoveSecurityDataCollectorListenerPass::new()),
            PassType::BeforeOptimization,
            0,
        )?;
        add(
            container,
            Pass::new(RegisterEntryPointPass::new()),
            PassType::BeforeOptimization,
            0,
        )?;
        // must be registered after RegisterListenersPass (in the FrameworkBundle)
        add(
            container,
            Pass::new(RegisterGlobalSecurityEventListenersPass::new()),
            PassType::BeforeRemoving,
            -200,
        )?;
        // execute after ResolveChildDefinitionsPass optimization pass, to ensure class names are set
        add(
            container,
            Pass::new(SortFirewallListenersPass::new()),
            PassType::BeforeRemoving,
            0,
        )?;
        // execute after DecoratorServicePass, so that a decorated access map is seen
        add(
            container,
            Pass::new(RemoveUnusedChannelListenerPass::new()),
            PassType::BeforeRemoving,
            0,
        )?;
        add(
            container,
            Pass::new(ReplaceDecoratedRememberMeHandlerPass::new()),
            PassType::Optimize,
            0,
        )?;
        add(
            container,
            Pass::new(RegisterDebugRoleHierarchyPass::new()),
            PassType::Optimize,
            0,
        )?;

        let aliases: PhpArray = EVENT_ALIASES
            .iter()
            .map(|(class, name)| (Key::from(*class), Value::from(*name)))
            .collect();
        add(
            container,
            Pass::new(AddEventAliasesPass::new(
                aliases,
                PhpArray::new(),
                PhpArray::new(),
            )),
            PassType::BeforeOptimization,
            0,
        )?;

        // must be registered before DecoratorServicePass
        add(
            container,
            Pass::new(MakeFirewallsEventDispatcherTraceablePass::new()),
            PassType::BeforeOptimization,
            10,
        )?;
        Ok(())
    }

    fn create_container_extension(
        _bundle: &Bundle<Self>,
    ) -> Result<Option<Arc<dyn ExtensionInterface>>> {
        let extension = SecurityExtension::new();
        Self::add_factories(&extension);
        Ok(Some(Arc::new(extension)))
    }
}
