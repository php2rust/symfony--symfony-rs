//! Port of Symfony\Bundle\SecurityBundle\Security\FirewallConfig.php: the
//! configuration of a firewall, as the bundle keeps it for run time.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-bundle Security/FirewallConfig.php

use php2rs_compatibility_tools::value::PhpArray;

/// `FirewallConfig::class`.
pub const FIREWALL_CONFIG: &str = "Symfony\\Bundle\\SecurityBundle\\Security\\FirewallConfig";

/// `final class FirewallConfig`.
#[derive(Debug, Clone, PartialEq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "upstream's constructor arguments"
)]
pub struct FirewallConfig {
    name: String,
    user_checker: String,
    request_matcher: Option<String>,
    security_enabled: bool,
    stateless: bool,
    provider: Option<String>,
    context: Option<String>,
    entry_point: Option<String>,
    access_denied_handler: Option<String>,
    access_denied_url: Option<String>,
    authenticators: Vec<String>,
    switch_user: Option<PhpArray>,
    logout: Option<PhpArray>,
}

/// `FirewallConfig`'s arguments after the name and the user checker, by
/// name; the defaults are upstream's (`security` on, not stateless).
#[derive(Debug, Clone, PartialEq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "upstream's constructor arguments"
)]
pub struct FirewallConfigOptions {
    pub request_matcher: Option<String>,
    pub security_enabled: bool,
    pub stateless: bool,
    pub provider: Option<String>,
    pub context: Option<String>,
    pub entry_point: Option<String>,
    pub access_denied_handler: Option<String>,
    pub access_denied_url: Option<String>,
    pub authenticators: Vec<String>,
    pub switch_user: Option<PhpArray>,
    pub logout: Option<PhpArray>,
}

impl Default for FirewallConfigOptions {
    fn default() -> Self {
        Self {
            request_matcher: None,
            security_enabled: true,
            stateless: false,
            provider: None,
            context: None,
            entry_point: None,
            access_denied_handler: None,
            access_denied_url: None,
            authenticators: Vec::new(),
            switch_user: None,
            logout: None,
        }
    }
}

impl FirewallConfig {
    /// `new FirewallConfig($name, $userChecker, ...)`.
    pub fn new(
        name: impl Into<String>,
        user_checker: impl Into<String>,
        options: FirewallConfigOptions,
    ) -> Self {
        Self {
            name: name.into(),
            user_checker: user_checker.into(),
            request_matcher: options.request_matcher,
            security_enabled: options.security_enabled,
            stateless: options.stateless,
            provider: options.provider,
            context: options.context,
            entry_point: options.entry_point,
            access_denied_handler: options.access_denied_handler,
            access_denied_url: options.access_denied_url,
            authenticators: options.authenticators,
            switch_user: options.switch_user,
            logout: options.logout,
        }
    }

    /// `getName()`.
    pub fn get_name(&self) -> &str {
        &self.name
    }

    /// `getRequestMatcher()`.
    pub fn get_request_matcher(&self) -> Option<&str> {
        self.request_matcher.as_deref()
    }

    /// `isSecurityEnabled()`.
    pub fn is_security_enabled(&self) -> bool {
        self.security_enabled
    }

    /// `isStateless()`.
    pub fn is_stateless(&self) -> bool {
        self.stateless
    }

    /// `getProvider()`.
    pub fn get_provider(&self) -> Option<&str> {
        self.provider.as_deref()
    }

    /// `getContext()`.
    pub fn get_context(&self) -> Option<&str> {
        self.context.as_deref()
    }

    /// `getEntryPoint()`.
    pub fn get_entry_point(&self) -> Option<&str> {
        self.entry_point.as_deref()
    }

    /// `getUserChecker()`.
    pub fn get_user_checker(&self) -> &str {
        &self.user_checker
    }

    /// `getAccessDeniedHandler()`.
    pub fn get_access_denied_handler(&self) -> Option<&str> {
        self.access_denied_handler.as_deref()
    }

    /// `getAccessDeniedUrl()`.
    pub fn get_access_denied_url(&self) -> Option<&str> {
        self.access_denied_url.as_deref()
    }

    /// `getAuthenticators()`.
    pub fn get_authenticators(&self) -> &[String] {
        &self.authenticators
    }

    /// `getSwitchUser()`.
    pub fn get_switch_user(&self) -> Option<&PhpArray> {
        self.switch_user.as_ref()
    }

    /// `getLogout()`.
    pub fn get_logout(&self) -> Option<&PhpArray> {
        self.logout.as_ref()
    }
}
