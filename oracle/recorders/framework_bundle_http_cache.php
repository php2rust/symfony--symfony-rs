<?php
// Symfony\Bundle\FrameworkBundle\HttpCache\HttpCache vectors
// (scripts/record.sh framework-bundle-http-cache) for
// crates/framework-bundle/tests/data/http_cache.json: for each case (the
// kernel's debug flag, and the constructor's cache and options), the
// options the base HttpCache gets (debug, trace_level, stale_if_error,
// default_ttl), the store's directory (relative to the kernel's project
// directory), the surrogate's class, and, after handle(Request::create('/')),
// the response's content and trace header and whether the container's
// "cache" service is the HttpCache.

ini_set('display_errors', 'stderr');
error_reporting(E_ALL);
require __DIR__.'/lib/upstream_install.php';
upstream_install('symfony/framework-bundle', ['symfony/http-kernel', 'symfony/http-foundation', 'symfony/dependency-injection', 'symfony/config', 'symfony/filesystem']);

use Symfony\Bundle\FrameworkBundle\HttpCache\HttpCache;
use Symfony\Component\Config\Loader\LoaderInterface;
use Symfony\Component\DependencyInjection\ContainerBuilder;
use Symfony\Component\Filesystem\Filesystem;
use Symfony\Component\HttpFoundation\Request;
use Symfony\Component\HttpFoundation\Response;
use Symfony\Component\HttpKernel\HttpCache\HttpCache as BaseHttpCache;
use Symfony\Component\HttpKernel\HttpCache\Ssi;
use Symfony\Component\HttpKernel\HttpCache\Store;
use Symfony\Component\HttpKernel\HttpKernelInterface;
use Symfony\Component\HttpKernel\Kernel;

class RecorderHttpKernel implements HttpKernelInterface
{
    public function handle(Request $request, int $type = self::MAIN_REQUEST, bool $catch = true): Response
    {
        return new Response('hello');
    }
}

class RecorderKernel extends Kernel
{
    public function __construct(private readonly string $baseDir, bool $debug)
    {
        parent::__construct('test', $debug);
    }

    public function registerBundles(): iterable
    {
        return [];
    }

    public function registerContainerConfiguration(LoaderInterface $loader): void
    {
        $loader->load(static function (ContainerBuilder $container): void {
            $container->register('http_kernel', RecorderHttpKernel::class)->setPublic(true);
        });
    }

    public function getProjectDir(): string
    {
        return $this->baseDir;
    }

    public function getCacheDir(): string
    {
        return $this->baseDir.'/cache';
    }

    public function getLogDir(): string
    {
        return $this->baseDir.'/log';
    }
}

$private = static fn (object $object, string $class, string $property) => (new ReflectionProperty($class, $property))->getValue($object);

$cases = [
    'debug, no options' => [true, null, null],
    'debug, empty options' => [true, null, []],
    'no debug, no options' => [false, null, null],
    'debug option keeps stale_if_error' => [false, null, ['debug' => true, 'stale_if_error' => 5]],
    'debug option sets stale_if_error' => [false, null, ['debug' => true, 'default_ttl' => 10, 'trace_level' => 'short']],
    'cache directory' => [false, 'custom', null],
    'store' => [false, 'store', null],
    'surrogate' => [false, 'ssi', null],
];

$out = [];
foreach ($cases as $name => [$debug, $cache, $options]) {
    $baseDir = sys_get_temp_dir().'/fb-http-cache-'.bin2hex(random_bytes(4));
    $kernel = new RecorderKernel($baseDir, $debug);
    $surrogate = null;
    if ('custom' === $cache) {
        $cache = $baseDir.'/custom';
    } elseif ('store' === $cache) {
        $cache = new Store($baseDir.'/given-store');
    } elseif ('ssi' === $cache) {
        $cache = null;
        $surrogate = new Ssi();
    }
    $httpCache = new HttpCache($kernel, $cache, $surrogate, $options);

    $baseOptions = $private($httpCache, BaseHttpCache::class, 'options');
    $store = $httpCache->getStore();
    $response = $httpCache->handle(Request::create('/'));
    $out[$name] = [
        'options' => [
            'debug' => $baseOptions['debug'],
            'trace_level' => $baseOptions['trace_level'],
            'stale_if_error' => $baseOptions['stale_if_error'],
            'default_ttl' => $baseOptions['default_ttl'],
        ],
        'store_dir' => str_replace($baseDir.'/', '', $private($store, Store::class, 'root')),
        'surrogate' => get_class($httpCache->getSurrogate()),
        'content' => $response->getContent(),
        'trace' => $response->headers->get('X-Symfony-Cache'),
        'cache_service' => $kernel->getContainer()->get('cache') === $httpCache,
    ];
    $kernel->shutdown();
    (new Filesystem())->remove($baseDir);
}

echo json_encode($out, JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES), "\n";
