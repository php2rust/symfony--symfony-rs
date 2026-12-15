<?php
// AddSessionDomainConstraintPassTest's containers on the pinned checkouts
// (lib/upstream_install.php, symfony/security-bundle with its require-dev;
// scripts/record.sh security-bundle-session-domain): createContainer() as
// the test does it, for each of its session storage options, and the
// redirects its tests ask for.
//
// Records:
// - "versions": the installed packages (lib/upstream_install.php);
// - "extensions": PHP's loaded extensions;
// - "redirects": per test, [path, https context, Location] of
//   createRedirectResponse(Request::create('/', 'get'), path);
// - "classes": lib/declared_classes.php's list, files under ROOT/vendor.
//
// Output: crates/security-bundle/tests/data/session_domain.json

ini_set('display_errors', 'stderr');
error_reporting(E_ALL);
require __DIR__.'/lib/upstream_install.php';
require __DIR__.'/lib/declared_classes.php';
$versions = upstream_install('symfony/security-bundle');

use Psr\Container\ContainerInterface;
use Symfony\Bundle\FrameworkBundle\DependencyInjection\FrameworkExtension;
use Symfony\Bundle\SecurityBundle\DependencyInjection\Compiler\AddSessionDomainConstraintPass;
use Symfony\Bundle\SecurityBundle\DependencyInjection\SecurityExtension;
use Symfony\Component\DependencyInjection\Alias;
use Symfony\Component\DependencyInjection\Container;
use Symfony\Component\DependencyInjection\ContainerBuilder;
use Symfony\Component\DependencyInjection\Definition;
use Symfony\Component\DependencyInjection\Kernel\ServicesBundle;
use Symfony\Component\HttpFoundation\Request;

// The test's directory, as its __DIR__.
$dir = '/work/upstream/symfony/security-bundle/Tests/DependencyInjection/Compiler';

$createContainer = static function ($sessionStorageOptions) use ($dir): ContainerBuilder {
    $container = new ContainerBuilder();
    $container->setParameter('kernel.bundles_metadata', []);
    $container->setParameter('kernel.cache_dir', $dir);
    $container->setParameter('kernel.build_dir', $dir);
    $container->setParameter('kernel.charset', 'UTF-8');
    $container->setParameter('kernel.container_class', 'cc');
    $container->setParameter('kernel.debug', true);
    $container->setParameter('kernel.project_dir', $dir);
    $container->setParameter('kernel.secret', $dir);
    if (null !== $sessionStorageOptions) {
        $container->setParameter('session.storage.options', $sessionStorageOptions);
    }
    $container->setParameter('request_listener.http_port', 80);
    $container->setParameter('request_listener.https_port', 443);

    if (class_exists(ServicesBundle::class)) {
        new ServicesBundle()->getContainerExtension()->load([], $container);
    }

    $config = ['csrf_protection' => false];
    if (class_exists($routerBundle = 'Symfony\\Component\\Routing\\RouterBundle')) {
        new $routerBundle()->getContainerExtension()->load([['resource' => 'dummy']], $container);
    } else {
        $config['router'] = ['resource' => 'dummy'];
    }

    $ext = new FrameworkExtension();
    $ext->load([$config], $container);

    $config = [
        'security' => [
            'providers' => ['some_provider' => ['id' => 'foo']],
            'firewalls' => ['some_firewall' => ['security' => false]],
        ],
    ];

    $ext = new SecurityExtension();
    $ext->load($config, $container);

    $pass = new AddSessionDomainConstraintPass();
    $pass->process($container);

    $container->setDefinition('.service_subscriber.fallback_container', new Definition(Container::class));
    $container->setAlias(ContainerInterface::class, new Alias('.service_subscriber.fallback_container', false));

    return $container;
};

$paths = ['https://symfony.com/blog', 'https://www.symfony.com/blog', 'https://localhost/foo', 'http://localhost/foo', 'https://www.localhost/foo', 'http://symfony.com/blog', 'http://pirate.com/foo'];
$tests = [
    'testSessionCookie' => ['cookie_domain' => '.symfony.com.', 'cookie_secure' => true, 'cookie_samesite' => 'lax'],
    'testSessionNoDomain' => ['cookie_secure' => true, 'cookie_samesite' => 'lax'],
    'testSessionNoSecure' => ['cookie_domain' => '.symfony.com.', 'cookie_samesite' => 'lax'],
    'testSessionNoSecureAndNoDomain' => [],
    'testNoSession' => null,
    'testSessionAutoSecure' => ['cookie_domain' => '.symfony.com.', 'cookie_secure' => 'auto', 'cookie_samesite' => 'lax'],
];
$redirects = [];
foreach ($tests as $test => $options) {
    $container = $createContainer($options);
    $utils = $container->get('security.http_utils');
    foreach ([false, true] as $https) {
        if ($https) {
            if ('testSessionAutoSecure' !== $test) {
                continue;
            }
            $container->get('router.request_context')->setScheme('https');
        }
        foreach ($paths as $path) {
            $response = $utils->createRedirectResponse(Request::create('/', 'get'), $path);
            $redirects[$test][] = [$path, $https, $response->headers->get('Location')];
        }
    }
}

// A checkout's upstream/ may be a link to another one's: any path up to
// upstream/ is the vendor directory.
$root = static fn (string $s): string => preg_replace(['#^.*/upstream/#', '#^/work/oracle/#'], ['ROOT/vendor/', 'ROOT/oracle/'], $s);

echo json_encode([
    'versions' => $versions,
    'extensions' => get_loaded_extensions(),
    'redirects' => $redirects,
    'classes' => array_values(array_filter(declared_classes($root), static fn (array $class): bool => !str_contains($class['name'], '@anonymous'))),
], \JSON_PRETTY_PRINT | \JSON_UNESCAPED_SLASHES | \JSON_UNESCAPED_UNICODE | \JSON_THROW_ON_ERROR), "\n";
