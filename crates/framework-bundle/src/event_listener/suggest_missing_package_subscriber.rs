//! Port of Symfony\Bundle\FrameworkBundle\EventListener\SuggestMissingPackageSubscriber.php:
//! suggests a package that should be installed (via composer) when the
//! package is missing and the input command namespace can be mapped to
//! a Symfony bundle.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle EventListener/SuggestMissingPackageSubscriber.php

use symfony_console::event::console_error_event::ConsoleErrorEvent;
use symfony_console::exception::{ConsoleError, Result};
use symfony_event_dispatcher::{
    Callable, EventDispatcherInterface, EventObject, EventSubscriber, Subscription, UndefinedMethod,
};

/// `SuggestMissingPackageSubscriber::class`.
pub const CLASS: &str =
    "Symfony\\Bundle\\FrameworkBundle\\EventListener\\SuggestMissingPackageSubscriber";

/// `ConsoleEvents::ERROR`.
const CONSOLE_ERROR: &str = "console.error";

/// A suggestion: the bundle and the package.
type Suggestion = (&'static str, &'static str);

/// A namespace's suggestions, by command.
type Commands = &'static [(&'static str, Suggestion)];

/// `self::PACKAGES`: namespace, then command with the suggestion.
///
/// Each namespace maps to the package providing it, limited to packages
/// having a recipe in symfony/recipes or belonging to a family of packages
/// that do, like symfony/ux-*. A `_default` requires a namespace that no
/// Symfony command uses and that a single package owns; otherwise the
/// package only gets the sub-namespaces of the commands it provides.
const PACKAGES: &[(&str, Commands)] = &[
    (
        "api",
        &[("_default", ("ApiPlatformBundle", "api-platform/symfony"))],
    ),
    (
        "bazinga",
        &[(
            "js-translation",
            (
                "BazingaJsTranslationBundle",
                "willdurand/js-translation-bundle",
            ),
        )],
    ),
    (
        "debug",
        &[
            (
                "live-component",
                ("LiveComponentBundle", "symfony/ux-live-component"),
            ),
            (
                "twig-component",
                ("TwigComponentBundle", "symfony/ux-twig-component"),
            ),
        ],
    ),
    (
        "doctrine",
        &[
            (
                "fixtures",
                (
                    "DoctrineFixturesBundle",
                    "doctrine/doctrine-fixtures-bundle --dev",
                ),
            ),
            (
                "migrations",
                (
                    "DoctrineMigrationsBundle",
                    "doctrine/doctrine-migrations-bundle",
                ),
            ),
            (
                "mongodb",
                ("DoctrineMongoDBBundle", "doctrine/mongodb-odm-bundle"),
            ),
            ("_default", ("Doctrine ORM", "symfony/orm-pack")),
        ],
    ),
    (
        "hautelook",
        &[(
            "fixtures",
            ("HautelookAliceBundle", "hautelook/alice-bundle --dev"),
        )],
    ),
    (
        "league",
        &[(
            "oauth2-server",
            ("LeagueOAuth2ServerBundle", "league/oauth2-server-bundle"),
        )],
    ),
    (
        "lexik",
        &[(
            "jwt",
            (
                "LexikJWTAuthenticationBundle",
                "lexik/jwt-authentication-bundle",
            ),
        )],
    ),
    (
        "make",
        &[
            ("admin", ("EasyAdminBundle", "easycorp/easyadmin-bundle")),
            ("_default", ("MakerBundle", "symfony/maker-bundle --dev")),
        ],
    ),
    (
        "sass",
        &[("_default", ("SassBundle", "symfonycasts/sass-bundle"))],
    ),
    (
        "server",
        &[("_default", ("Debug Bundle", "symfony/debug-bundle --dev"))],
    ),
    (
        "tailwind",
        &[(
            "_default",
            ("TailwindBundle", "symfonycasts/tailwind-bundle"),
        )],
    ),
    (
        "ux",
        &[
            ("icons", ("UXIconsBundle", "symfony/ux-icons")),
            ("install", ("UXToolkitBundle", "symfony/ux-toolkit")),
            ("native", ("UXNativeBundle", "symfony/ux-native")),
            ("toolkit", ("UXToolkitBundle", "symfony/ux-toolkit")),
            (
                "translator",
                ("UxTranslatorBundle", "symfony/ux-translator"),
            ),
        ],
    ),
];

/// `SuggestMissingPackageSubscriber`.
#[derive(Debug, Clone, Copy, Default)]
pub struct SuggestMissingPackageSubscriber;

impl SuggestMissingPackageSubscriber {
    /// `new SuggestMissingPackageSubscriber()`.
    pub fn new() -> Self {
        Self
    }

    /// `onConsoleError($event)`.
    ///
    /// # Errors
    ///
    /// What reading the input's first argument throws.
    #[expect(
        clippy::unused_self,
        clippy::trivially_copy_pass_by_ref,
        reason = "upstream's instance method"
    )]
    pub fn on_console_error(&self, event: &mut ConsoleErrorEvent) -> Result<()> {
        let ConsoleError::CommandNotFound(message, alternatives) = event.get_error() else {
            return Ok(());
        };
        let (message, has_alternatives) = (message.clone(), !alternatives.is_empty());

        let first_argument = event
            .get_input()
            .get_first_argument()?
            .and_then(|argument| argument.to_php_string())
            .map_or_else(String::new, |s| s.to_string_lossy().into_owned());
        let (namespace, command) = first_argument.split_once(':').map_or(
            (first_argument.as_str(), ""),
            |(namespace, rest)| {
                // explode(':') keeps the second part only.
                (namespace, rest.split(':').next().unwrap_or(""))
            },
        );

        let Some((_, commands)) = PACKAGES.iter().find(|(n, _)| *n == namespace) else {
            return Ok(());
        };

        let (suggestion, exact) = match commands.iter().find(|(c, _)| *c == command) {
            Some((_, suggestion)) => (suggestion, true),
            None => match commands.iter().find(|(c, _)| *c == "_default") {
                Some((_, suggestion)) => (suggestion, false),
                None => return Ok(()),
            },
        };

        if has_alternatives && !exact {
            return Ok(());
        }

        let message = format!(
            "{message}\n\nYou may be looking for a command provided by the \"{}\" which is currently not installed. Try running \"composer require {}\".",
            suggestion.0, suggestion.1
        );
        event.set_error(ConsoleError::CommandNotFound(message, Vec::new()));
        Ok(())
    }

    /// `getSubscribedEvents()`.
    pub fn get_subscribed_events() -> Vec<(&'static str, Subscription)> {
        vec![(
            CONSOLE_ERROR,
            Subscription::Prioritized("onConsoleError", 0),
        )]
    }
}

impl Callable for SuggestMissingPackageSubscriber {
    fn class(&self) -> &'static str {
        CLASS
    }

    fn call(
        &self,
        method: &str,
        event: &mut dyn EventObject,
        _event_name: &str,
        _dispatcher: &dyn EventDispatcherInterface,
    ) -> std::result::Result<(), symfony_event_dispatcher::Throwable> {
        match method {
            "onConsoleError" => {
                let Some(event) = event.downcast_mut::<ConsoleErrorEvent>() else {
                    return Err(Box::new(ConsoleError::Thrown(
                        php2rs_compatibility_tools::value::value::Thrown::new(
                            "TypeError",
                            format!(
                                "{CLASS}::onConsoleError(): Argument #1 ($event) must be of type Symfony\\Component\\Console\\Event\\ConsoleErrorEvent"
                            ),
                            0,
                        ),
                    )));
                };
                self.on_console_error(event).map_err(|e| Box::new(e) as _)
            }
            other => Err(UndefinedMethod::error(CLASS, other)),
        }
    }
}

impl EventSubscriber for SuggestMissingPackageSubscriber {
    fn subscribed_events(&self) -> Vec<(&'static str, Subscription)> {
        Self::get_subscribed_events()
    }
}
