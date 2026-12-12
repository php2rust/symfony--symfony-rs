<?php
// A FrameworkBundle kernel with SecurityBundle, booted in the test
// environment with debug, on the install of an application that requires
// symfony/framework-bundle and symfony/security-bundle
// (lib/upstream_install.php); its test client sends requests to a public
// and a secured action, also as a logged in user.
// (scripts/record.sh framework-bundle-security)
//
// The kernel (SecurityKernel) is a MicroKernelTrait kernel with
// FrameworkBundle and SecurityBundle, the security configuration of
// symfony/ux-live-component's test kernel:
//   framework: { secret: S3CRET, test: true, router: { utf8: true },
//     secrets: false, http_method_override: false,
//     handle_all_throwables: true, php_errors: { log: true },
//     csrf_protection: false,
//     session: { storage_factory_id: session.storage.factory.mock_file,
//       cookie_secure: auto, cookie_samesite: lax, handler_id: null } }
//   security: { password_hashers: { InMemoryUser: plaintext },
//     providers: { users: { memory: { users: { kevin: { password: pass,
//       roles: [ROLE_USER] } } } } },
//     firewalls: { main: { lazy: true } } }
// and two routes to SecurityController: /public (public()) and /secured
// (secured(), #[IsGranted('ROLE_USER')], its argument #[CurrentUser]
// InMemoryUser $user).
//
// Records:
// - "versions": the installed packages, their normalized versions and
//   whether only the require-dev list reaches them;
// - "extensions": the loaded PHP extensions (FrameworkExtension asks
//   extension_loaded('session'));
// - "requests": [name, method, path, logged in user or null, status code,
//   content (only for a status below 400), the session cookie's name or
//   null, booted] in order, on one client (which reboots the kernel
//   before each request after the first); booted is
//   {services, privates}: the services the client's container holds once
//   the request ran, public ($services) then private ($privates), in
//   creation order;
// - "classes": every class PHP declared at the end (lib/declared_classes.php).
//
// Paths are written from ROOT: upstream/ is ROOT/vendor, the project
// directory ROOT/project.
//
// Output: crates/framework-bundle/tests/data/security.json

ini_set('display_errors', 'stderr');
error_reporting(E_ALL);
require __DIR__.'/lib/upstream_install.php';
require __DIR__.'/lib/declared_classes.php';

$versions = upstream_install('symfony/framework-bundle', ['symfony/security-bundle', 'symfony/browser-kit']);

use Symfony\Bundle\FrameworkBundle\FrameworkBundle;
use Symfony\Bundle\FrameworkBundle\Kernel\MicroKernelTrait;
use Symfony\Bundle\SecurityBundle\SecurityBundle;
use Symfony\Component\DependencyInjection\Container;
use Symfony\Component\DependencyInjection\Loader\Configurator\ContainerConfigurator;
use Symfony\Component\HttpFoundation\Response;
use Symfony\Component\HttpKernel\Kernel;
use Symfony\Component\Routing\Loader\Configurator\RoutingConfigurator;
use Symfony\Component\Security\Core\User\InMemoryUser;
use Symfony\Component\Security\Http\Attribute\CurrentUser;
use Symfony\Component\Security\Http\Attribute\IsGranted;

$projectDir = '/tmp/project';
@mkdir($projectDir, 0o777, true);
$root = static fn (string $s): string => str_replace(['/tmp/var', $projectDir, '/work/upstream'], ['ROOT/project/var', 'ROOT/project', 'ROOT/vendor'], $s);

final class SecurityController
{
    public function public(): Response
    {
        return new Response('public');
    }

    #[IsGranted('ROLE_USER')]
    public function secured(#[CurrentUser] InMemoryUser $user): Response
    {
        return new Response($user->getUserIdentifier());
    }
}

final class SecurityKernel extends Kernel
{
    use MicroKernelTrait;

    public function registerBundles(): iterable
    {
        return [new FrameworkBundle(), new SecurityBundle()];
    }

    public function getProjectDir(): string
    {
        return '/tmp/project';
    }

    public function getCacheDir(): string
    {
        return '/tmp/var/cache/'.$this->environment;
    }

    public function getLogDir(): string
    {
        return '/tmp/var/log';
    }

    protected function configureContainer(ContainerConfigurator $container): void
    {
        $container->extension('framework', [
            'secret' => 'S3CRET',
            'test' => true,
            'router' => ['utf8' => true],
            'secrets' => false,
            'http_method_override' => false,
            'handle_all_throwables' => true,
            'php_errors' => ['log' => true],
            'csrf_protection' => false,
            'session' => [
                'storage_factory_id' => 'session.storage.factory.mock_file',
                'cookie_secure' => 'auto',
                'cookie_samesite' => 'lax',
                'handler_id' => null,
            ],
        ]);
        $container->extension('security', [
            'password_hashers' => [InMemoryUser::class => 'plaintext'],
            'providers' => ['users' => ['memory' => ['users' => ['kevin' => ['password' => 'pass', 'roles' => ['ROLE_USER']]]]]],
            'firewalls' => ['main' => ['lazy' => true]],
        ]);
    }

    protected function configureRoutes(RoutingConfigurator $routes): void
    {
        $routes->add('public', '/public')->controller([SecurityController::class, 'public']);
        $routes->add('secured', '/secured')->controller([SecurityController::class, 'secured']);
    }
}

// As WebTestCase::createClient() does: errors are rendered as HTML.
$_SERVER['APP_RUNTIME_MODE'] = 'web=1';
$kernel = new SecurityKernel('test', true);
$kernel->boot();
$client = $kernel->getContainer()->get('test.client');
$client->catchExceptions(true);

$booted = static function (Container $container): array {
    $property = static fn (string $name): array => array_keys((new ReflectionProperty(Container::class, $name))->getValue($container));

    return ['services' => $property('services'), 'privates' => $property('privates')];
};

$requests = [];
$request = static function (string $name, string $path, ?string $user) use ($client, $booted, &$requests): void {
    if (null !== $user) {
        $client->loginUser(new InMemoryUser($user, 'pass', ['ROLE_USER']));
    }
    $client->request('GET', $path);
    $response = $client->getResponse();
    $cookie = null;
    foreach ($client->getCookieJar()->all() as $c) {
        $cookie = $c->getName();
    }
    $requests[] = [
        $name,
        'GET',
        $path,
        $user,
        $response->getStatusCode(),
        $response->getStatusCode() < 400 ? $response->getContent() : null,
        $cookie,
        $booted($client->getKernel()->getContainer()),
    ];
};

$request('public', '/public', null);
$request('secured anonymously', '/secured', null);
$request('secured as kevin', '/secured', 'kevin');

echo json_encode([
    'versions' => $versions,
    'extensions' => get_loaded_extensions(),
    'requests' => $requests,
    'classes' => declared_classes($root),
], JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE | JSON_THROW_ON_ERROR), "\n";
