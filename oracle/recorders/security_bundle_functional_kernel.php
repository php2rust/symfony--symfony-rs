<?php
// SecurityBundle's functional test kernel (its
// Tests/Functional/app/AppKernel.php) booted as AbstractWebTestCase boots
// it, for one test case (the first argument), on the install of an
// application that requires symfony/framework-bundle,
// symfony/security-bundle and what the shared configuration
// (app/config/framework.yml) needs: symfony/form, symfony/validator,
// symfony/security-csrf, symfony/asset, symfony/browser-kit (the test
// client) and symfony/yaml (lib/upstream_install.php), with the test
// case's own packages. SecurityBundle's own require-dev adds components
// this port has no crate for; they register services these test cases do
// not use.
//
// Test cases (each key names a test class; 'test_case' is the app/
// directory):
// - "MissingUserProviderTest": config.yml, and the response or the
//   exception of testUserProviderIsNeeded()'s request;
// - "AutowiringTypesTest": config.yml without and with debug, and the
//   class of the access decision manager AutowiredServices received;
// - "EventAliasTest": config.yml, and TestSubscriber's calledMethods
//   after testAliasedEvents()'s dispatches;
// - "FirewallEntryPointTest": config_form_login.yml, and the response
//   of its request.
// (scripts/record.sh security-bundle-functional-kernel)
//
// The checkout is mounted read-only and the kernel writes
// config/reference.php in its project directory, so the recorder copies
// AppKernel.php, config/, templates/ and the test case's directory to
// /tmp/app and loads the kernel from there.
//
// Records:
// - "versions": the installed packages, their normalized versions and
//   whether only the root's require-dev reaches them;
// - "extensions": the loaded PHP extensions;
// - "classes": every class PHP declared once the kernels booted and the
//   test's steps ran (lib/declared_classes.php), without the classes of
//   the containers the kernels dumped;
// - "functions": the names of PHP's internal functions;
// - "kernels": per kernel key, getContainerClass(), the services the
//   booted container holds (public, then private) and what the test
//   case's steps gave ("requests": per request [method, path, status,
//   content, location] or [method, path, exception chain as [class,
//   message] pairs]).
//
// Paths are written from ROOT: upstream/ is ROOT/vendor, the copied app
// directory ROOT/project, the kernels' var directory ROOT/var.
//
// Output: crates/security-bundle/tests/data/functional/<test class>.json

ini_set('display_errors', 'stderr');
error_reporting(E_ALL);
require __DIR__.'/lib/upstream_install.php';
require __DIR__.'/lib/declared_classes.php';

use Symfony\Bundle\SecurityBundle\Tests\Functional\app\AppKernel;
use Symfony\Component\DependencyInjection\Container;
use Symfony\Component\Filesystem\Filesystem;

const FUNCTIONAL = '/work/upstream/symfony/security-bundle/Tests/Functional';

$cases = [
    'MissingUserProviderTest' => [
        'test_case' => 'MissingUserProvider',
        'kernels' => ['config.yml' => ['config.yml', false]],
        'requests' => [['GET', '/', ['PHP_AUTH_USER' => 'username', 'PHP_AUTH_PW' => 'pa$$word']]],
    ],
    'AutowiringTypesTest' => [
        'test_case' => 'AutowiringTypes',
        'kernels' => ['config.yml' => ['config.yml', false], 'config.yml debug' => ['config.yml', true]],
        'autowired' => true,
    ],
    'EventAliasTest' => [
        'test_case' => 'AliasedEvents',
        'kernels' => ['config.yml' => ['config.yml', false]],
        'aliased_events' => true,
    ],
    'FirewallEntryPointTest' => [
        'test_case' => 'FirewallEntryPoint',
        'kernels' => ['config_form_login.yml' => ['config_form_login.yml', false]],
        'requests' => [['GET', '/secure/resource', []]],
    ],
];
$testClass = $argv[1] ?? '';
if (!isset($cases[$testClass])) {
    fwrite(STDERR, 'usage: security_bundle_functional_kernel.php <'.implode('|', array_keys($cases)).">\n");
    exit(1);
}
$case = $cases[$testClass];
$testCase = $case['test_case'];

$versions = upstream_install('symfony/security-bundle', ['symfony/framework-bundle', 'symfony/form', 'symfony/validator', 'symfony/security-csrf', 'symfony/asset', 'symfony/browser-kit', 'symfony/yaml', ...($case['requires'] ?? [])]);

$app = '/tmp/app';
$fs = new Filesystem();
$fs->copy(FUNCTIONAL.'/app/AppKernel.php', $app.'/AppKernel.php');
$fs->mirror(FUNCTIONAL.'/app/config', $app.'/config');
$fs->mirror(FUNCTIONAL.'/app/templates', $app.'/templates');
$fs->mirror(FUNCTIONAL.'/app/'.$testCase, $app.'/'.$testCase);
require $app.'/AppKernel.php';

// AbstractWebTestCase::getVarDir() and the default environment.
$varDir = 'SB'.$testClass;
$environment = strtolower($varDir.$testCase);
$tmp = sys_get_temp_dir().'/'.$varDir;
$root = static fn (string $s): string => str_replace([$tmp, $app, '/work/upstream'], ['ROOT/var', 'ROOT/project', 'ROOT/vendor'], $s);

// The chain of a throwable: [class, message] pairs, outermost first.
$chain = static function (Throwable $e) use ($root): array {
    $chain = [];
    for (; $e; $e = $e->getPrevious()) {
        $chain[] = [get_class($e), $root($e->getMessage())];
    }

    return $chain;
};

$kernels = [];
foreach ($case['kernels'] as $key => [$rootConfig, $debug]) {
    // WebTestCase::createClient() runs the kernel in web mode.
    if (isset($case['requests'])) {
        $_SERVER['APP_RUNTIME_MODE'] = 'web=1';
    }
    $kernel = new AppKernel($varDir, $testCase, $rootConfig, $environment, $debug);
    $kernel->boot();
    $container = $kernel->getContainer();
    $property = static fn (string $name): array => array_keys((new ReflectionProperty(Container::class, $name))->getValue($container));
    $kernels[$key] = [
        'container_class' => (fn (): string => $this->getContainerClass())->call($kernel),
        'booted' => ['services' => $property('services'), 'privates' => $property('privates')],
    ];
    if (isset($case['requests'])) {
        $client = $container->get('test.client');
        foreach ($case['requests'] as [$method, $path, $server]) {
            try {
                $client->request($method, $path, [], [], $server);
                $response = $client->getResponse();
                $kernels[$key]['requests'][] = [$method, $path, $response->getStatusCode(), $response->getContent(), $response->headers->get('location')];
            } catch (Throwable $e) {
                $kernels[$key]['requests'][] = [$method, $path, $chain($e)];
            }
        }
    }
    if (isset($case['autowired'])) {
        $services = $container->get('test.service_container')->get('test.autowiring_types.autowired_services');
        $kernels[$key]['access_decision_manager'] = get_class($services->getAccessDecisionManager());
    }
    if (isset($case['aliased_events'])) {
        $dispatcher = $container->get('test.service_container')->get('event_dispatcher');
        $token = static fn (string $name) => new Symfony\Component\Security\Core\Authentication\Token\UsernamePasswordToken(new Symfony\Component\Security\Core\User\InMemoryUser($name, 'password'), 'main');
        $dispatcher->dispatch(new Symfony\Component\Security\Core\Event\AuthenticationSuccessEvent($token('John')), Symfony\Component\Security\Core\AuthenticationEvents::AUTHENTICATION_SUCCESS);
        $dispatcher->dispatch(new Symfony\Component\Security\Http\Event\InteractiveLoginEvent(new Symfony\Component\HttpFoundation\Request(), $token('John')), Symfony\Component\Security\Http\SecurityEvents::INTERACTIVE_LOGIN);
        $dispatcher->dispatch(new Symfony\Component\Security\Http\Event\SwitchUserEvent(new Symfony\Component\HttpFoundation\Request(), new Symfony\Component\Security\Core\User\InMemoryUser('John', 'password'), $token('Alice')), Symfony\Component\Security\Http\SecurityEvents::SWITCH_USER);
        $kernels[$key]['called_methods'] = $container->get('test.service_container')->get('test_subscriber')->calledMethods;
    }
    $container->get('services_resetter');
    $kernel->shutdown();
}

echo json_encode([
    'versions' => $versions,
    'extensions' => get_loaded_extensions(),
    'classes' => array_values(array_filter(
        declared_classes($root),
        static fn (array $class): bool => !str_starts_with($class['file'] ?? '', 'ROOT/var/'),
    )),
    'functions' => get_defined_functions()['internal'],
    'kernels' => $kernels,
], JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE | JSON_THROW_ON_ERROR), "\n";
