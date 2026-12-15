<?php
// The classes PHP declares once SecurityBundle's compiler-pass tests have
// compiled their containers (RegisterGlobalSecurityEventListenersPassTest,
// MakeFirewallsEventDispatcherTraceablePassTest) on the pinned checkouts
// (lib/upstream_install.php; scripts/record.sh security-bundle-passes).
// The Rust tests give these classes to the container: the compiler passes
// check what a class implements (AddSecurityVotersPass) and read a
// subscriber's getSubscribedEvents() (RegisterListenersPass), which the
// build-time port takes from the recorded metadata.
//
// Records:
// - "version": symfony/security-bundle's version (the tree's docUrl());
// - "classes": lib/declared_classes.php's list, files under ROOT/vendor.
//
// Output: crates/security-bundle/tests/data/passes.json

ini_set('display_errors', 'stderr');
error_reporting(E_ALL);
require __DIR__.'/lib/upstream_install.php';
require __DIR__.'/lib/declared_classes.php';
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

// A checkout's upstream/ may be a link to another one's: any path up to
// upstream/ is the vendor directory.
// The recorder's own file is ROOT/oracle.
$root = static fn (string $s): string => preg_replace(['#^.*/upstream/#', '#^/work/oracle/#'], ['ROOT/vendor/', 'ROOT/oracle/'], $s);

echo json_encode([
    'version' => InstalledVersions::getVersion('symfony/security-bundle'),
    // Anonymous classes (whose names hold a path) are not named in services.
    'classes' => array_values(array_filter(declared_classes($root), static fn (array $class): bool => !str_contains($class['name'], '@anonymous'))),
], \JSON_PRETTY_PRINT | \JSON_UNESCAPED_SLASHES | \JSON_UNESCAPED_UNICODE | \JSON_THROW_ON_ERROR), "\n";
