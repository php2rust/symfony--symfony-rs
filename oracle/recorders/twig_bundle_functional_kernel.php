<?php
// TwigBundle's functional tests (Tests/Functional/*Test.php) as PHPUnit
// runs them: their kernels booted on the install of symfony/twig-bundle
// with its require-dev (lib/upstream_install.php), and what each test
// reads from them.
//
// The test classes need PHPUnit, which is not installed: each file's
// kernel and helper classes (what follows the test class) are written,
// with the file's namespace and use statements, to a copy of the bundle's
// directory under /tmp (its composer.json included, so Kernel::
// getProjectDir() finds the bundle's root as it does in the checkout),
// and loaded from there. The anonymous kernels of AttributeExtensionTest
// are declared here as upstream's test declares them.
// (scripts/record.sh twig-bundle-functional-kernel)
//
// Records:
// - "versions", "extensions", "classes" and "functions", as
//   security_bundle_functional_kernel.php records them;
// - "EmptyAppTest": hasParameter('twig.default_path') and its value;
// - "NoTemplatingEntryTest": twig.alias's render('index.html.twig');
// - "AttributeExtensionTest": testExtensionWithAttributes's classes of
//   getExtension(StaticExtensionWithAttributes::class),
//   getExtension(RuntimeExtensionWithAttributes::class) and
//   getRuntime(RuntimeExtensionWithAttributes::class), the error chain of
//   getRuntime(StaticExtensionWithAttributes::class), and what the
//   template of testExtensionClassWithAttributes renders, and what the
//   ones of testExtensionClassWithAttributesAndOtherFeatures render;
// - "FormThemesWarmupTest": the form themes that the warm-up compiles, the
//   HTML of the form with the theme picked at run time, and the compiled
//   form themes after it;
// - "LazyExtensionTest": for each extension class, what the two templates
//   render and ExtensionDependency::$instances after each;
// - "TemplateRouteTest": for each routing file, the response's status,
//   content and max-age, and the route's defaults;
// - "MovedClassesTest": the classes of the two services.
//
// An error chain is [class, message] pairs, outermost first. Paths are
// written from ROOT: upstream/ is ROOT/vendor, the bundle's copy
// ROOT/bundle, the system's temporary directory ROOT/tmp.
//
// Output: crates/twig-bundle/tests/data/functional.json

ini_set('display_errors', 'stderr');
error_reporting(E_ALL);
require __DIR__.'/lib/upstream_install.php';
require __DIR__.'/lib/declared_classes.php';

const BUNDLE = '/work/upstream/symfony/twig-bundle';
const COPY = '/tmp/twig-bundle';

$versions = upstream_install('symfony/twig-bundle');

use Symfony\Component\Filesystem\Filesystem;

$fs = new Filesystem();
$fs->copy(BUNDLE.'/composer.json', COPY.'/composer.json');
$fs->mirror(BUNDLE.'/Tests/Functional/templates', COPY.'/Tests/Functional/templates');
$fs->mirror(BUNDLE.'/Tests/Functional/Resources', COPY.'/Tests/Functional/Resources');
foreach (['MovedClassesTest' => 'class MovedClassesKernel'] as $test => $from) {
    $source = file_get_contents(BUNDLE.'/Tests/'.$test.'.php');
    $header = substr($source, 0, strpos($source, 'class '.$test));
    $file = COPY.'/Tests/'.$test.'Classes.php';
    $fs->dumpFile($file, $header.substr($source, strpos($source, $from)));
    require $file;
}
foreach (['EmptyAppTest' => 'class EmptyAppKernel', 'NoTemplatingEntryTest' => 'class NoTemplatingEntryKernel', 'AttributeExtensionTest' => 'abstract class AttributeExtensionKernel', 'FormThemesWarmupTest' => 'class FormThemesWarmupKernel', 'LazyExtensionTest' => 'class LazyExtensionKernel', 'TemplateRouteTest' => 'class TemplateRouteKernel'] as $test => $from) {
    $source = file_get_contents(BUNDLE.'/Tests/Functional/'.$test.'.php');
    $header = substr($source, 0, strpos($source, 'class '.$test));
    // The header's use of the test's base class is harmless: a use
    // statement loads nothing.
    $file = COPY.'/Tests/Functional/'.$test.'Classes.php';
    $fs->dumpFile($file, $header.substr($source, strpos($source, $from)));
    require $file;
}

$tmp = sys_get_temp_dir();
$root = static fn (string $s): string => str_replace([COPY, '/work/upstream', $tmp], ['ROOT/bundle', 'ROOT/vendor', 'ROOT/tmp'], $s);
$chain = static function (Throwable $e) use ($root): array {
    $chain = [];
    for (; $e; $e = $e->getPrevious()) {
        $chain[] = [get_class($e), $root($e->getMessage())];
    }

    return $chain;
};

use Symfony\Bundle\TwigBundle\Tests\Functional\AttributeExtensionKernel;
use Symfony\Bundle\TwigBundle\Tests\Functional\EmptyAppKernel;
use Symfony\Bundle\TwigBundle\Tests\Functional\ExtensionClassWithAttributes;
use Symfony\Bundle\TwigBundle\Tests\Functional\ExtensionClassWithAttributesAndGlobals;
use Symfony\Bundle\TwigBundle\Tests\Functional\ExtensionClassWithAttributesAndMethods;
use Symfony\Bundle\TwigBundle\Tests\Functional\ExtensionDependency;
use Symfony\Bundle\TwigBundle\Tests\Functional\FormThemesWarmupKernel;
use Symfony\Bundle\TwigBundle\Tests\Functional\LazyExtensionKernel;
use Symfony\Bundle\TwigBundle\Tests\Functional\NoTemplatingEntryKernel;
use Symfony\Bundle\TwigBundle\Tests\Functional\RuntimeExtensionWithAttributes;
use Symfony\Bundle\TwigBundle\Tests\Functional\StaticExtensionWithAttributes;
use Symfony\Bundle\TwigBundle\Tests\Functional\TemplateRouteKernel;
use Symfony\Bundle\TwigBundle\Tests\MovedClassesKernel;
use Symfony\Component\Config\Loader\LoaderInterface;
use Symfony\Component\DependencyInjection\ContainerBuilder;
use Symfony\Component\HttpKernel\Kernel;

$results = [];

// EmptyAppTest::testBootEmptyApp
$fs->remove($tmp.'/EmptyAppKernel');
$kernel = new EmptyAppKernel('test', true);
$kernel->boot();
$results['EmptyAppTest'] = [
    'has_default_path' => $kernel->getContainer()->hasParameter('twig.default_path'),
    'default_path' => $root($kernel->getContainer()->getParameter('twig.default_path')),
];
$kernel->shutdown();
$fs->remove($tmp.'/EmptyAppKernel');

// NoTemplatingEntryTest::test
$fs->remove($tmp.'/NoTemplatingEntryKernel');
$kernel = new NoTemplatingEntryKernel('dev', true);
$kernel->boot();
$results['NoTemplatingEntryTest'] = [
    'content' => $kernel->getContainer()->get('twig.alias')->render('index.html.twig'),
];
$kernel->shutdown();
$fs->remove($tmp.'/NoTemplatingEntryKernel');

// AttributeExtensionTest::testExtensionWithAttributes
$fs->remove($tmp.'/'.Kernel::VERSION.'/AttributeExtension');
$kernel = new class extends AttributeExtensionKernel {
    public function registerContainerConfiguration(LoaderInterface $loader): void
    {
        $loader->load(static function (ContainerBuilder $container) {
            $container->setParameter('kernel.secret', 'secret');
            $container->register(StaticExtensionWithAttributes::class, StaticExtensionWithAttributes::class)
                ->setAutoconfigured(true);
            $container->register(RuntimeExtensionWithAttributes::class, RuntimeExtensionWithAttributes::class)
                ->setArguments(['prefix_'])
                ->setAutoconfigured(true);

            $container->setAlias('twig_test', 'twig')->setPublic(true);
        });
    }
};
$kernel->boot();
$twig = $kernel->getContainer()->get('twig_test');
$attribute = [
    'static_extension' => get_class($twig->getExtension(StaticExtensionWithAttributes::class)),
    'runtime_extension' => get_class($twig->getExtension(RuntimeExtensionWithAttributes::class)),
    'runtime' => get_class($twig->getRuntime(RuntimeExtensionWithAttributes::class)),
    // The filters the environment got from the attributes, and what they
    // give, as the test's classes define them.
    'filters' => [
        'foo' => $twig->createTemplate('{{ "a"|foo }}')->render(),
        'prefix_foo' => $twig->createTemplate('{{ "a"|prefix_foo }}')->render(),
        'function' => $twig->createTemplate('{{ prefix_foo("b") }}')->render(),
        'test' => $twig->createTemplate('{{ true is foo ? "yes" : "no" }}')->render(),
    ],
];
try {
    $twig->getRuntime(StaticExtensionWithAttributes::class);
    $attribute['static_runtime'] = null;
} catch (Throwable $e) {
    $attribute['static_runtime'] = $chain($e);
}
$kernel->shutdown();
$fs->remove($tmp.'/'.Kernel::VERSION.'/AttributeExtension');

// AttributeExtensionTest::testExtensionClassWithAttributes
$kernel = new class extends AttributeExtensionKernel {
    public function registerContainerConfiguration(LoaderInterface $loader): void
    {
        $loader->load(static function (ContainerBuilder $container) {
            $container->setParameter('kernel.secret', 'secret');
            $container->register(ExtensionClassWithAttributes::class, ExtensionClassWithAttributes::class)
                ->setAutoconfigured(true);

            $container->setAlias('twig_test', 'twig')->setPublic(true);
        });
    }
};
$kernel->boot();
$attribute['extension_class'] = $kernel->getContainer()->get('twig_test')->createTemplate('{{ "foo"|fun }}')->render();
$kernel->shutdown();
$fs->remove($tmp.'/'.Kernel::VERSION.'/AttributeExtension');

// AttributeExtensionTest::testExtensionClassWithAttributesAndOtherFeatures
$kernel = new class extends AttributeExtensionKernel {
    public function registerContainerConfiguration(LoaderInterface $loader): void
    {
        $loader->load(static function (ContainerBuilder $container) {
            $container->setParameter('kernel.secret', 'secret');
            $container->register(ExtensionClassWithAttributesAndGlobals::class, ExtensionClassWithAttributesAndGlobals::class)
                ->setAutoconfigured(true);
            $container->register(ExtensionClassWithAttributesAndMethods::class, ExtensionClassWithAttributesAndMethods::class)
                ->setLazy(true)
                ->setAutoconfigured(true);

            $container->setAlias('twig_test', 'twig')->setPublic(true);
        });
    }
};
$kernel->boot();
$twig = $kernel->getContainer()->get('twig_test');
$attribute['extension_other_features'] = [
    'globals' => $twig->createTemplate('{{ shop }}: {{ price(1000) }}')->render(),
    'methods' => $twig->createTemplate('{{ foo() }} {{ "BAR"|bar }}')->render(),
    'extension' => get_class($twig->getExtension(ExtensionClassWithAttributesAndGlobals::class)),
];
$kernel->shutdown();
$fs->remove($tmp.'/'.Kernel::VERSION.'/AttributeExtension');
$results['AttributeExtensionTest'] = $attribute;

// FormThemesWarmupTest
$fs->remove($tmp.'/'.Kernel::VERSION.'/FormThemesWarmup');
$themes = static function (Twig\Environment $twig): array {
    $themes = [];
    foreach (glob('/work/upstream/symfony/twig-bridge/Resources/views/Form/*.html.twig') as $file) {
        $name = basename($file);
        if (is_file($twig->getCache(false)->generateKey($name, $twig->getTemplateClass($name)))) {
            $themes[] = $name;
        }
    }
    sort($themes);

    return $themes;
};
$kernel = new FormThemesWarmupKernel('test', false);
$kernel->boot();
$container = $kernel->getContainer();
$container->get('test.twig.template_cache_warmer')->warmUp($kernel->getCacheDir(), $kernel->getBuildDir());
$twig = $container->get('test.twig');
$warmup = ['warmed' => $themes($twig)];
$form = $container->get('test.form.factory')->createNamed('name', Symfony\Component\Form\Extension\Core\Type\TextType::class)->createView();
$warmup['html'] = $twig->render('dynamic.html.twig', ['form' => $form, 'theme' => 'bootstrap_4_layout.html.twig']);
$warmup['after'] = $themes($twig);
$kernel->shutdown();
$fs->remove($tmp.'/'.Kernel::VERSION.'/FormThemesWarmup');
$results['FormThemesWarmupTest'] = $warmup;

// LazyExtensionTest::testExtensionDependenciesAreCreatedOnFirstUse
$functions = [
    'ExtensionWithDependency' => 'dependency_value',
    'AttributeExtensionWithDependency' => 'attribute_dependency_value',
    'DelegatingAttributeExtensionWithDependency' => 'delegating_dependency_value',
];
if (!(new ReflectionClass(Twig\Extension\AttributeExtension::class))->isFinal()) {
    $functions['AttributeExtensionSubclassWithDependency'] = 'subclass_dependency_value';
}
foreach ($functions as $class => $function) {
    ExtensionDependency::$instances = 0;
    $fs->remove($tmp.'/'.Kernel::VERSION.'/LazyExtension');
    $kernel = new LazyExtensionKernel();
    $kernel->boot();
    $twig = $kernel->getContainer()->get('twig_test');
    $lazy = [[$twig->createTemplate('{{ "foo" }}')->render(), ExtensionDependency::$instances]];
    $lazy[] = [$twig->createTemplate('{{ '.$function.'() }}')->render(), ExtensionDependency::$instances];
    $extension = $twig->getExtension('Symfony\Bundle\TwigBundle\Tests\Functional\\'.$class);
    $lazy[] = [$extension::class, ExtensionDependency::$instances];
    $results['LazyExtensionTest'][$class] = $lazy;
    $kernel->shutdown();
}
$fs->remove($tmp.'/'.Kernel::VERSION.'/LazyExtension');

// TemplateRouteTest
foreach (['template_default_routing.yml', 'template_routing.yml', 'template_fluent_routing.php'] as $file) {
    $fs->remove($tmp.'/'.Kernel::VERSION.'/TemplateRoute');
    $kernel = new TemplateRouteKernel($file);
    $response = $kernel->handle(Symfony\Component\HttpFoundation\Request::create('/faq.html'));
    $results['TemplateRouteTest'][$file] = [
        'status' => $response->getStatusCode(),
        'content' => $response->getContent(),
        'max_age' => $response->getMaxAge(),
        'defaults' => $kernel->getContainer()->get('router')->getRouteCollection()->get('faq')->getDefaults(),
    ];
    $kernel->shutdown();
}
$fs->remove($tmp.'/'.Kernel::VERSION.'/TemplateRoute');

// MovedClassesTest::testAnAppGetsTheMovedServicesAsInstancesOfTheirLegacyTypes
$kernel = new MovedClassesKernel($tmp.'/sf_twig_moved_classes');
$kernel->boot();
foreach ([Symfony\Bundle\TwigBundle\Controller\TemplateController::class, 'routing.loader'] as $id) {
    $results['MovedClassesTest'][$id] = get_class($kernel->getContainer()->get($id));
}
$kernel->shutdown();
$fs->remove($tmp.'/sf_twig_moved_classes');

echo json_encode([
    'versions' => $versions,
    'extensions' => get_loaded_extensions(),
    'classes' => array_values(array_filter(
        declared_classes($root),
        // Not the classes of the containers the kernels dumped.
        static fn (array $class): bool => !str_starts_with($class['file'] ?? '', 'ROOT/tmp/'),
    )),
    'functions' => get_defined_functions()['internal'],
    'tests' => $results,
], JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE | JSON_THROW_ON_ERROR), "\n";
