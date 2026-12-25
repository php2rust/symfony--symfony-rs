<?php
// The classes PHP declares once SecurityBundle's compiler-pass tests have
// compiled their containers (RegisterGlobalSecurityEventListenersPassTest,
// MakeFirewallsEventDispatcherTraceablePassTest), with every class of the
// security packages and SecurityExtensionTest's fixture classes, on the
// pinned checkouts
// (lib/upstream_install.php; scripts/record.sh security-bundle-passes).
// The Rust tests give these classes to the container: the compiler passes
// check what a class implements (AddSecurityVotersPass) and read a
// subscriber's getSubscribedEvents() (RegisterListenersPass), which the
// build-time port takes from the recorded metadata.
//
// Records:
// - "version": symfony/security-bundle's version (the tree's docUrl());
// - "fixtures": what each file of CompleteConfigurationTestCase's
//   Fixtures/php gives the security extension (lib/typed.php values);
// - "classes": lib/declared_classes.php's list, files under ROOT/vendor.
//
// Output: crates/security-bundle/tests/data/passes.json

ini_set('display_errors', 'stderr');
error_reporting(E_ALL);
require __DIR__.'/lib/upstream_install.php';
require __DIR__.'/lib/declared_classes.php';
require_once __DIR__.'/lib/typed.php';
upstream_install('symfony/security-bundle');

use Composer\InstalledVersions;
use Symfony\Bundle\SecurityBundle\DependencyInjection\SecurityExtension;
use Symfony\Bundle\SecurityBundle\SecurityBundle;
use Symfony\Component\DependencyInjection\Compiler\DecoratorServicePass;
use Symfony\Component\DependencyInjection\Compiler\PassConfig;
use Symfony\Component\DependencyInjection\ContainerBuilder;
use Symfony\Component\EventDispatcher\DependencyInjection\RegisterListenersPass;
use Symfony\Component\EventDispatcher\EventDispatcher;
use Symfony\Component\Security\Core\AuthenticationEvents;
use Symfony\Component\Security\Http\Event\LoginSuccessEvent;
use Symfony\Component\Security\Http\Event\LogoutEvent;
use Symfony\Component\Stopwatch\Stopwatch;

// Tests/DependencyInjection/Compiler/RegisterGlobalSecurityEventListenersPassTest.php's
// TestSubscriber (the test file also declares the PHPUnit test case).
eval(<<<'PHP'
    namespace Symfony\Bundle\SecurityBundle\Tests\DependencyInjection\Compiler;

    use Symfony\Component\EventDispatcher\EventSubscriberInterface;
    use Symfony\Component\Security\Core\AuthenticationEvents;
    use Symfony\Component\Security\Http\Event\CheckPassportEvent;
    use Symfony\Component\Security\Http\Event\LoginSuccessEvent;
    use Symfony\Component\Security\Http\Event\LogoutEvent;

    class TestSubscriber implements EventSubscriberInterface
    {
        public static function getSubscribedEvents(): array
        {
            return [
                LogoutEvent::class => ['onLogout', -200],
                CheckPassportEvent::class => ['onCheckPassport', 120],
                LoginSuccessEvent::class => 'onLoginSuccess',
                AuthenticationEvents::AUTHENTICATION_SUCCESS => 'onAuthenticationSuccess',
            ];
        }
    }
    PHP);

// RegisterGlobalSecurityEventListenersPassTest: setUp(), a subscriber, two
// firewalls, the listener tags.
$container = new ContainerBuilder();
$container->setParameter('kernel.debug', false);
$container->register('request_stack', \stdClass::class);
$container->register('event_dispatcher', EventDispatcher::class);
$container->registerExtension(new SecurityExtension());
$container->addCompilerPass(new RegisterListenersPass(), PassConfig::TYPE_BEFORE_REMOVING);
$container->getCompilerPassConfig()->setRemovingPasses([]);
$container->getCompilerPassConfig()->setAfterRemovingPasses([]);
(new SecurityBundle())->build($container);
$container->loadFromExtension('security', [
    'firewalls' => ['main' => ['pattern' => '/', 'http_basic' => true], 'api' => ['pattern' => '/api', 'http_basic' => true]],
]);
$container->register('security.event_dispatcher.api', EventDispatcher::class)
    ->addTag('security.event_dispatcher')
    ->setPublic(true);
$container->register('app.security_listener', \stdClass::class)
    ->addTag('kernel.event_listener', ['method' => 'onLogout', 'event' => LogoutEvent::class])
    ->addTag('kernel.event_listener', ['method' => 'onLoginSuccess', 'event' => LoginSuccessEvent::class, 'priority' => 20])
    ->addTag('kernel.event_listener', ['method' => 'onAuthenticationSuccess', 'event' => AuthenticationEvents::AUTHENTICATION_SUCCESS]);
$container->register(Symfony\Bundle\SecurityBundle\Tests\DependencyInjection\Compiler\TestSubscriber::class)
    ->addTag('kernel.event_subscriber');
$container->compile();

// MakeFirewallsEventDispatcherTraceablePassTest: setUp() in debug mode.
$container = new ContainerBuilder();
$container->register('request_stack', \stdClass::class);
$container->register('event_dispatcher', EventDispatcher::class);
$container->register('debug.stopwatch', Stopwatch::class);
$container->registerExtension(new SecurityExtension());
$container->loadFromExtension('security', [
    'firewalls' => ['main' => ['pattern' => '/', 'http_basic' => true]],
]);
$container->addCompilerPass(new DecoratorServicePass(), PassConfig::TYPE_OPTIMIZE);
$container->getCompilerPassConfig()->setRemovingPasses([]);
$container->getCompilerPassConfig()->setAfterRemovingPasses([]);
(new SecurityBundle())->build($container);
$container->setParameter('kernel.debug', true);
$container->compile();

// SecurityExtensionTest compiles containers with most of the bundle's
// services: every class of the security packages is loaded, so that the
// registry knows them all (classes whose dependencies are not installed
// are skipped).
foreach ([
    'security-core' => 'Symfony\\Component\\Security\\Core\\',
    'security-http' => 'Symfony\\Component\\Security\\Http\\',
    'security-csrf' => 'Symfony\\Component\\Security\\Csrf\\',
    'security-bundle' => 'Symfony\\Bundle\\SecurityBundle\\',
    'password-hasher' => 'Symfony\\Component\\PasswordHasher\\',
] as $package => $prefix) {
    $dir = __DIR__.'/../../upstream/symfony/'.$package;
    $files = new RecursiveIteratorIterator(new RecursiveDirectoryIterator($dir, FilesystemIterator::SKIP_DOTS));
    $names = [];
    foreach ($files as $file) {
        $path = substr($file->getPathname(), \strlen($dir) + 1);
        if (!str_ends_with($path, '.php') || str_starts_with($path, 'Tests/') || str_starts_with($path, 'Resources/') || !preg_match('/^[A-Z]/', basename($path))) {
            continue;
        }
        $names[] = $prefix.str_replace('/', '\\', substr($path, 0, -4));
    }
    sort($names);
    foreach ($names as $name) {
        try {
            class_exists($name) || interface_exists($name) || trait_exists($name) || enum_exists($name);
        } catch (\Throwable) {
        }
    }
}

// SecurityExtensionTest's TestAuthenticator, TestUserChecker,
// TestRememberMeHandler and TestRememberMeHandlerWithDefaultOptions, and
// what the last one is autowired with.
class_exists(Psr\Log\NullLogger::class);
class_exists(Symfony\Component\HttpFoundation\RequestStack::class);
interface_exists(Symfony\Component\HttpFoundation\RateLimiter\RequestRateLimiterInterface::class);
eval(<<<'PHP'
    namespace Symfony\Bundle\SecurityBundle\Tests\DependencyInjection;

    use Psr\Log\LoggerInterface;
    use Symfony\Component\HttpFoundation\Request;
    use Symfony\Component\HttpFoundation\RequestStack;
    use Symfony\Component\HttpFoundation\Response;
    use Symfony\Component\Security\Core\Authentication\Token\TokenInterface;
    use Symfony\Component\Security\Core\Exception\AuthenticationException;
    use Symfony\Component\Security\Core\User\UserCheckerInterface;
    use Symfony\Component\Security\Core\User\UserInterface;
    use Symfony\Component\Security\Core\User\UserProviderInterface;
    use Symfony\Component\Security\Http\Authenticator\AuthenticatorInterface;
    use Symfony\Component\Security\Http\Authenticator\Passport\Passport;
    use Symfony\Component\Security\Http\RememberMe\AbstractRememberMeHandler;
    use Symfony\Component\Security\Http\RememberMe\RememberMeDetails;

    class TestAuthenticator implements AuthenticatorInterface
    {
        public function supports(Request $request): ?bool
        {
        }

        public function authenticate(Request $request): Passport
        {
        }

        public function createToken(Passport $passport, string $firewallName): TokenInterface
        {
        }

        public function onAuthenticationSuccess(Request $request, TokenInterface $token, string $firewallName): ?Response
        {
        }

        public function onAuthenticationFailure(Request $request, AuthenticationException $exception): ?Response
        {
        }
    }

    class TestUserChecker implements UserCheckerInterface
    {
        public function checkPreAuth(UserInterface $user): void
        {
        }

        public function checkPostAuth(UserInterface $user, ?TokenInterface $token = null): void
        {
        }
    }

    class TestRememberMeHandler extends AbstractRememberMeHandler
    {
        public function createRememberMeCookie(UserInterface $user): void
        {
        }

        protected function processRememberMe(RememberMeDetails $rememberMeDetails, UserInterface $user): void
        {
        }

        public function getOptions(): array
        {
            return $this->options;
        }
    }

    class TestRememberMeHandlerWithDefaultOptions extends TestRememberMeHandler
    {
        public function __construct(UserProviderInterface $userProvider, RequestStack $requestStack, array $options = ['lifetime' => 60], ?LoggerInterface $logger = null)
        {
            parent::__construct($userProvider, $requestStack, $options, $logger);
        }
    }
    PHP);

// CompleteConfigurationTestCase: what each file of Fixtures/php gives the
// security extension (its imports' configs included, in load order).
$fixtures = [];
$fixturesDir = __DIR__.'/../../upstream/symfony/security-bundle/Tests/DependencyInjection/Fixtures/php';
$fixtureFiles = glob("$fixturesDir/*.php");
sort($fixtureFiles);
foreach ($fixtureFiles as $file) {
    $container = new ContainerBuilder();
    $container->registerExtension(new SecurityExtension());
    $definitions = array_keys($container->getDefinitions());
    $aliases = array_keys($container->getAliases());
    $loader = new Symfony\Component\DependencyInjection\Loader\PhpFileLoader($container, new Symfony\Component\Config\FileLocator($fixturesDir));
    $loader->load(basename($file));
    if (array_keys($container->getDefinitions()) !== $definitions || array_keys($container->getAliases()) !== $aliases || $container->getParameterBag()->all()) {
        throw new LogicException(basename($file).' does more than loadFromExtension()');
    }
    $fixtures[basename($file, '.php')] = typed_value($container->getExtensionConfig('security'));
}

// A checkout's upstream/ may be a link to another one's: any path up to
// upstream/ is the vendor directory.
// The recorder's own file is ROOT/oracle.
$root = static fn (string $s): string => preg_replace(['#^.*/upstream/#', '#^/work/oracle/#'], ['ROOT/vendor/', 'ROOT/oracle/'], $s);

echo json_encode([
    'version' => InstalledVersions::getVersion('symfony/security-bundle'),
    // Anonymous classes (whose names hold a path) are not named in services.
    'fixtures' => $fixtures,
    'classes' => array_values(array_filter(declared_classes($root), static fn (array $class): bool => !str_contains($class['name'], '@anonymous'))),
], \JSON_PRETTY_PRINT | \JSON_UNESCAPED_SLASHES | \JSON_UNESCAPED_UNICODE | \JSON_THROW_ON_ERROR), "\n";
