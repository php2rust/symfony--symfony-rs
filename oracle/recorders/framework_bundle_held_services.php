<?php
// Services taken from a booted kernel's container, used after the kernel
// and the container are dropped, after Kernel::shutdown(), and after the
// container's reset() (scripts/record.sh
// framework-bundle-held-services).
//
// "cases": by what was done ("drop", "shutdown", "shutdown_drop",
// "reset", "reset_drop") and whether each service was used before it, what
// each use gives: its JSON value, or the exception. "alive": whether the
// kernel and the container exist while the services are held, and after
// those are dropped too, once PHP's cycle collector ran.
//
// Output: crates/framework-bundle/tests/data/held_services.json

ini_set('display_errors', 'stderr');
error_reporting(E_ALL);

// The pinned packages (scripts/fetch-upstream.sh) a project requiring
// only these has, recursively.
$upstream = getenv('UPSTREAM') ?: dirname(__DIR__, 2).'/upstream';
$prefixes = $files = $stubs = $seen = [];
$pending = ['symfony/framework-bundle', 'symfony/console'];
while ($name = array_shift($pending)) {
    if (isset($seen[$name]) || !is_file($json = $upstream.'/'.$name.'/composer.json')) {
        continue;
    }
    $seen[$name] = true;
    $package = json_decode(file_get_contents($json), true, 512, JSON_THROW_ON_ERROR);
    foreach ($package['autoload']['psr-4'] ?? [] as $prefix => $paths) {
        foreach ((array) $paths as $path) {
            $prefixes[$prefix][] = $upstream.'/'.$name.'/'.$path;
        }
    }
    foreach ($package['autoload']['files'] ?? [] as $file) {
        $files[] = $upstream.'/'.$name.'/'.$file;
    }
    foreach (glob($upstream.'/'.$name.'/Resources/stubs/*.php') as $stub) {
        $stubs[basename($stub, '.php')] = $stub;
    }
    array_push($pending, ...array_keys($package['require'] ?? []));
}
spl_autoload_register(static function (string $class) use ($prefixes, $stubs) {
    if (isset($stubs[$class])) {
        require $stubs[$class];

        return;
    }
    foreach ($prefixes as $prefix => $dirs) {
        if (str_starts_with($class, $prefix)) {
            foreach ($dirs as $dir) {
                if (is_file($file = rtrim($dir, '/').'/'.strtr(substr($class, strlen($prefix)), '\\', '/').'.php')) {
                    require $file;

                    return;
                }
            }
        }
    }
});
array_map(static fn ($file) => require_once $file, $files);

// No Composer here: every package found is installed for production.
eval('namespace Composer; class InstalledVersions {
    public static function isInstalled($name, $dev = true) { return isset($GLOBALS["seen"][$name]); }
    public static function getRootPackage() { return ["name" => "app/app"]; }
    public static function getVersion($name) { return "8.1.0.0"; }
    public static function getPrettyVersion($name) { return "v8.1.0"; }
    public static function getAllRawData() { return []; }
}');

use Symfony\Bundle\FrameworkBundle\FrameworkBundle;
use Symfony\Bundle\FrameworkBundle\Kernel\MicroKernelTrait;
use Symfony\Component\Config\Loader\LoaderInterface;
use Symfony\Component\DependencyInjection\Argument\ServiceLocatorArgument;
use Symfony\Component\DependencyInjection\Compiler\CompilerPassInterface;
use Symfony\Component\DependencyInjection\ContainerBuilder;
use Symfony\Component\DependencyInjection\Reference;
use Symfony\Component\DependencyInjection\ServiceLocator;
use Symfony\Component\HttpFoundation\Request;
use Symfony\Component\HttpFoundation\Response;
use Symfony\Component\HttpKernel\Kernel;
use Symfony\Component\Routing\Loader\Configurator\RoutingConfigurator;

$projectDir = sys_get_temp_dir().'/framework-bundle-held/project';
@mkdir($projectDir, 0o777, true);

class HeldController
{
    public function show(string $slug): Response
    {
        return new Response($slug);
    }
}

class HeldCounter
{
    public int $n = 0;

    public function next(): int
    {
        return ++$this->n;
    }
}

class HeldKernel extends Kernel implements CompilerPassInterface
{
    use MicroKernelTrait;

    public function getProjectDir(): string
    {
        return $GLOBALS['projectDir'];
    }

    public function registerBundles(): iterable
    {
        yield new FrameworkBundle();
    }

    protected function configureContainer(ContainerBuilder $c, LoaderInterface $loader): void
    {
        $c->loadFromExtension('framework', [
            'secret' => 'S3CRET',
            'router' => ['utf8' => true],
            'http_method_override' => false,
            'php_errors' => ['log' => true],
            'handle_all_throwables' => true,
            'cache' => ['prefix_seed' => 'recorded'],
        ]);
        $c->setParameter('env(HELD_ENV)', 'from env');
        $c->setParameter('held.env', '%env(HELD_ENV)%');
        $c->setParameter('held.plain', 'plain');
        $c->register(HeldController::class, HeldController::class)->setPublic(true);
        $c->register('held.counter', HeldCounter::class);
        $c->register('held.locator', ServiceLocator::class)
            ->setPublic(true)
            ->addTag('container.service_locator')
            ->setArguments([['counter' => new Reference('held.counter'), 'kernel' => new Reference('kernel')]]);
    }

    protected function configureRoutes(RoutingConfigurator $routes): void
    {
        $routes->add('show', '/show/{slug}')->controller([HeldController::class, 'show']);
    }

    public function process(ContainerBuilder $container): void
    {
        foreach (['controller_resolver', 'parameter_bag', 'container.env_var_processor', 'file_locator'] as $id) {
            $container->getDefinition($id)->setPublic(true);
        }
    }
}

$uses = [
    'router.generate' => ['router', static fn ($s) => $s->generate('show', ['slug' => 'a b'])],
    'router.match' => ['router', static fn ($s) => $s->match('/show/x')],
    'controller_resolver' => ['controller_resolver', static function ($s) {
        $request = Request::create('/show/x');
        $request->attributes->set('_controller', HeldController::class.'::show');

        return $s->getController($request)[0]::class;
    }],
    'parameter_bag.plain' => ['parameter_bag', static fn ($s) => $s->get('held.plain')],
    'parameter_bag.env' => ['parameter_bag', static fn ($s) => $s->get('held.env')],
    'env_var_processor.string' => ['container.env_var_processor', static fn ($s) => $s->getEnv('string', 'HELD_ENV', static fn ($n) => null)],
    'env_var_processor.env' => ['container.env_var_processor', static fn ($s) => $s->getEnv('default', 'held.plain:HELD_MISSING', static fn ($n) => null)],
    'locator.counter' => ['held.locator', static fn ($s) => $s->get('counter')->next()],
    'locator.kernel' => ['held.locator', static fn ($s) => get_debug_type($s->get('kernel'))],
    'file_locator' => ['file_locator', static fn ($s) => basename($s->locate('@FrameworkBundle/Resources/config/routing/errors.php'))],
];

$run = static function (Closure $use, object $service): array {
    try {
        return ['value' => $use($service)];
    } catch (Throwable $e) {
        return ['exception' => [$e::class, $e->getMessage()]];
    }
};

$cases = [];
foreach (['drop', 'shutdown', 'shutdown_drop', 'reset', 'reset_drop'] as $action) {
    foreach ([false, true] as $used) {
        // One service held at a time, so that it alone keeps the rest.
        foreach ($uses as $name => [$id, $use]) {
            $kernel = new HeldKernel('test', false);
            $kernel->boot();
            $container = $kernel->getContainer();
            $service = $container->get($id);
            $weak = [WeakReference::create($kernel), WeakReference::create($container)];
            $alive = static fn () => array_map(static fn ($w) => null !== $w->get(), $weak);
            $case = $used ? ['before' => $run($use, $service)] : [];
            if (str_starts_with($action, 'shutdown')) {
                $kernel->shutdown();
            } elseif (str_starts_with($action, 'reset')) {
                $container->reset();
            }
            if (str_ends_with($action, 'drop')) {
                $kernel = $container = null;
            }
            gc_collect_cycles();
            $case['alive_held'] = $alive();
            $case['after'] = $run($use, $service);
            $case['again'] = $run($use, $service);
            $service = $kernel = $container = null;
            gc_collect_cycles();
            $case['alive_dropped'] = $alive();
            $cases[$action][$used ? 'used' : 'fresh'][$name] = $case;
        }
    }
}

echo json_encode(['php' => \PHP_VERSION, 'cases' => $cases], \JSON_PRETTY_PRINT | \JSON_UNESCAPED_SLASHES | \JSON_THROW_ON_ERROR), "\n";
