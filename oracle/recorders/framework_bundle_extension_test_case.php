<?php
// FrameworkBundle's FrameworkExtensionTestCase, run on the bundle's own
// install (lib/upstream_install.php: framework-bundle with its require-dev)
// by a small PHPUnit stand-in (scripts/record.sh
// framework-bundle-extension-test-case). PHPUnit itself is not in the
// pinned checkouts; the stand-in has the assertions the test case uses,
// with PHPUnit's comparisons (assertEquals is ==, assertSame is ===,
// assertContains is strict).
//
// Records:
// - "versions": the install's packages (Composer\InstalledVersions);
// - "extensions": the loaded PHP extensions;
// - "results": for PhpFrameworkExtensionTest and YamlFrameworkExtensionTest,
//   each test method (with " with data set #n" or "name" for a data
//   provider) and its outcome: ["pass"], ["skip", message],
//   ["fail", message] or ["error", class, message];
// - "fixtures": what each file of Fixtures/php does to the container it is
//   loaded into: the configs it gives the framework extension, the
//   parameters it sets, the services it registers ([class, public]) and
//   the aliases it sets ([id, public]);
// - "classes": every class PHP declared meanwhile (lib/declared_classes.php),
//   with paths from ROOT (/work/upstream).
//
// Output: crates/framework-bundle/tests/data/extension_test_case.json

namespace PHPUnit\Framework {
    class AssertionFailedError extends \Exception
    {
    }

    class SkippedTest extends \Exception
    {
    }

    abstract class TestCase
    {
        public ?string $expectedException = null;
        public ?string $expectedMessage = null;
        public ?string $expectedMessageRegex = null;
        public array $expectedDeprecations = [];

        public function __construct(public string $name = '')
        {
        }

        public static function fail(string $message = ''): never
        {
            throw new AssertionFailedError($message);
        }

        private static function check(bool $ok, string $what, string $message): void
        {
            if (!$ok) {
                self::fail(('' !== $message ? $message."\n" : '').$what);
            }
        }

        private static function export(mixed $v): string
        {
            return str_replace("\n", ' ', var_export(\is_object($v) ? get_debug_type($v) : $v, true));
        }

        public static function assertTrue(mixed $v, string $message = ''): void
        {
            self::check(true === $v, 'Failed asserting that '.self::export($v).' is true.', $message);
        }

        public static function assertFalse(mixed $v, string $message = ''): void
        {
            self::check(false === $v, 'Failed asserting that '.self::export($v).' is false.', $message);
        }

        public static function assertNull(mixed $v, string $message = ''): void
        {
            self::check(null === $v, 'Failed asserting that '.self::export($v).' is null.', $message);
        }

        public static function assertNotNull(mixed $v, string $message = ''): void
        {
            self::check(null !== $v, 'Failed asserting that null is not null.', $message);
        }

        public static function assertSame(mixed $expected, mixed $actual, string $message = ''): void
        {
            self::check($expected === $actual, 'Failed asserting that '.self::export($actual).' is identical to '.self::export($expected).'.', $message);
        }

        public static function assertEquals(mixed $expected, mixed $actual, string $message = ''): void
        {
            self::check($expected == $actual, 'Failed asserting that '.self::export($actual).' matches expected '.self::export($expected).'.', $message);
        }

        public static function assertEqualsCanonicalizing(mixed $expected, mixed $actual, string $message = ''): void
        {
            if (\is_array($expected)) {
                sort($expected);
            }
            if (\is_array($actual)) {
                sort($actual);
            }
            self::assertEquals($expected, $actual, $message);
        }

        public static function assertCount(int $count, mixed $haystack, string $message = ''): void
        {
            self::check($count === \count($haystack), 'Failed asserting that actual size '.\count($haystack)." matches expected size $count.", $message);
        }

        public static function assertInstanceOf(string $class, mixed $actual, string $message = ''): void
        {
            self::check($actual instanceof $class, 'Failed asserting that '.self::export($actual)." is an instance of $class.", $message);
        }

        public static function assertContains(mixed $needle, iterable $haystack, string $message = ''): void
        {
            self::check(\in_array($needle, \is_array($haystack) ? $haystack : iterator_to_array($haystack), true), 'Failed asserting that an array contains '.self::export($needle).'.', $message);
        }

        public static function assertNotContains(mixed $needle, iterable $haystack, string $message = ''): void
        {
            self::check(!\in_array($needle, \is_array($haystack) ? $haystack : iterator_to_array($haystack), true), 'Failed asserting that an array does not contain '.self::export($needle).'.', $message);
        }

        public static function assertArrayHasKey(mixed $key, array|\ArrayAccess $array, string $message = ''): void
        {
            self::check(\is_array($array) ? \array_key_exists($key, $array) : $array->offsetExists($key), 'Failed asserting that an array has the key '.self::export($key).'.', $message);
        }

        public static function assertArrayNotHasKey(mixed $key, array|\ArrayAccess $array, string $message = ''): void
        {
            self::check(!(\is_array($array) ? \array_key_exists($key, $array) : $array->offsetExists($key)), 'Failed asserting that an array does not have the key '.self::export($key).'.', $message);
        }

        public static function assertStringEndsWith(string $suffix, string $string, string $message = ''): void
        {
            self::check(str_ends_with($string, $suffix), "Failed asserting that '$string' ends with '$suffix'.", $message);
        }

        public static function assertStringStartsWith(string $prefix, string $string, string $message = ''): void
        {
            self::check(str_starts_with($string, $prefix), "Failed asserting that '$string' starts with '$prefix'.", $message);
        }

        public static function assertNotSame(mixed $expected, mixed $actual, string $message = ''): void
        {
            self::check($expected !== $actual, 'Failed asserting that '.self::export($actual).' is not identical to '.self::export($expected).'.', $message);
        }

        public static function assertStringContainsString(string $needle, string $haystack, string $message = ''): void
        {
            self::check(str_contains($haystack, $needle), "Failed asserting that '$haystack' contains '$needle'.", $message);
        }

        public static function assertStringMatchesFormat(string $format, string $string, string $message = ''): void
        {
            $regex = preg_quote($format, '/');
            $regex = strtr($regex, ['%s' => '[^\r\n]+', '%S' => '[^\r\n]*', '%a' => '.+', '%A' => '.*', '%d' => '\d+', '%i' => '[+-]?\d+', '%x' => '[0-9a-fA-F]+', '%c' => '.', '%%' => '%']);
            self::check(1 === preg_match('/^'.$regex.'$/s', $string), "Failed asserting that '$string' matches format '$format'.", $message);
        }

        public static function assertGreaterThan(mixed $expected, mixed $actual, string $message = ''): void
        {
            self::check($actual > $expected, 'Failed asserting that '.self::export($actual).' is greater than '.self::export($expected).'.', $message);
        }

        public static function assertIsArray(mixed $actual, string $message = ''): void
        {
            self::check(\is_array($actual), 'Failed asserting that '.self::export($actual).' is of type array.', $message);
        }

        public static function assertNotEmpty(mixed $actual, string $message = ''): void
        {
            self::check(!empty($actual), 'Failed asserting that '.self::export($actual).' is not empty.', $message);
        }

        public function expectException(string $class): void
        {
            $this->expectedException = $class;
        }

        public function expectExceptionMessage(string $message): void
        {
            $this->expectedMessage = $message;
        }

        public function expectExceptionMessageMatches(string $regex): void
        {
            $this->expectedMessageRegex = $regex;
        }

        public function expectUserDeprecationMessage(string $message): void
        {
            $this->expectedDeprecations[] = $message;
        }

        public function expectNotToPerformAssertions(): void
        {
        }

        public static function markTestSkipped(string $message = ''): never
        {
            throw new SkippedTest($message);
        }

        public function atLeastOnce(): object
        {
            return new \stdClass();
        }

        public static function createStub(string $class): object
        {
            if (\Symfony\Component\HttpKernel\HttpKernelInterface::class !== $class) {
                throw new \LogicException("createStub($class) is not supported by the recorder");
            }

            return new class implements \Symfony\Component\HttpKernel\HttpKernelInterface {
                public function handle(\Symfony\Component\HttpFoundation\Request $request, int $type = self::MAIN_REQUEST, bool $catch = true): \Symfony\Component\HttpFoundation\Response
                {
                    return new \Symfony\Component\HttpFoundation\Response();
                }
            };
        }

        public function createPartialMock(string $class, array $methods): object
        {
            throw new \LogicException('createPartialMock() is not supported by the recorder');
        }
    }
}

namespace {

use PHPUnit\Framework\AssertionFailedError;
use PHPUnit\Framework\SkippedTest;
use PHPUnit\Framework\TestCase;
use Symfony\Bundle\FrameworkBundle\DependencyInjection\FrameworkExtension;
use Symfony\Component\Config\FileLocator;
use Symfony\Component\DependencyInjection\ContainerBuilder;
use Symfony\Component\DependencyInjection\Loader\PhpFileLoader;

error_reporting(E_ALL);
ini_set('memory_limit', '2G');

require __DIR__.'/lib/upstream_install.php';
require __DIR__.'/lib/declared_classes.php';
$versions = upstream_install('symfony/framework-bundle');

$tests = '/work/upstream/symfony/framework-bundle/Tests/DependencyInjection';

$deprecations = [];
set_error_handler(static function (int $type, string $message) use (&$deprecations): bool {
    if (\E_USER_DEPRECATED === $type || \E_DEPRECATED === $type) {
        $deprecations[] = $message;

        return true;
    }

    return false;
});

/** The data sets of a test method: [label => arguments], or null for none. */
function data_sets(ReflectionMethod $method): ?array
{
    $sets = null;
    foreach ($method->getAttributes() as $attribute) {
        $name = $attribute->getName();
        if (str_ends_with($name, '\DataProvider')) {
            $provider = $attribute->getArguments()[0];
            $sets ??= [];
            $i = 0;
            foreach ($method->getDeclaringClass()->getMethod($provider)->invoke(null) as $key => $arguments) {
                $sets[\is_int($key) ? ' with data set #'.$key : ' with data set "'.$key.'"'] = $arguments;
                ++$i;
            }
        } elseif (str_ends_with($name, '\TestWith')) {
            $sets ??= [];
            $sets[' with data set #'.\count($sets)] = $attribute->getArguments()[0];
        }
    }

    return $sets;
}

/** Whether a #[RequiresMethod] of the method is not met. */
function missing_requirement(ReflectionMethod $method): ?string
{
    foreach ($method->getAttributes() as $attribute) {
        if (str_ends_with($attribute->getName(), '\RequiresMethod')) {
            [$class, $name] = $attribute->getArguments();
            if (!method_exists($class, $name)) {
                return "Method $class::$name does not exist";
            }
        }
    }

    return null;
}

function run_test(string $class, ReflectionMethod $method, array $arguments, array &$deprecations): array
{
    if (null !== $missing = missing_requirement($method)) {
        return ['skip', $missing];
    }
    $test = new $class($method->name);
    $deprecations = [];
    try {
        $method->invokeArgs($test, $arguments);
        if (null !== $test->expectedException) {
            return ['fail', "Failed asserting that exception of type \"$test->expectedException\" is thrown."];
        }
    } catch (SkippedTest $e) {
        return ['skip', $e->getMessage()];
    } catch (AssertionFailedError $e) {
        return ['fail', $e->getMessage()];
    } catch (Throwable $e) {
        if (null === $test->expectedException) {
            return ['error', $e::class, $e->getMessage()];
        }
        if (!$e instanceof $test->expectedException) {
            return ['fail', 'Failed asserting that exception of type "'.$e::class."\" matches expected exception \"$test->expectedException\". Message was: \"".$e->getMessage().'"'];
        }
        if (null !== $test->expectedMessage && !str_contains($e->getMessage(), $test->expectedMessage)) {
            return ['fail', "Failed asserting that exception message '".$e->getMessage()."' contains '$test->expectedMessage'."];
        }
        if (null !== $test->expectedMessageRegex && !preg_match($test->expectedMessageRegex, $e->getMessage())) {
            return ['fail', "Failed asserting that exception message '".$e->getMessage()."' matches '$test->expectedMessageRegex'."];
        }
    }
    foreach ($test->expectedDeprecations as $expected) {
        if (!\in_array($expected, $deprecations, true)) {
            return ['fail', "Expected deprecation with message \"$expected\" was not triggered"];
        }
    }

    return ['pass'];
}

require "$tests/PhpFrameworkExtensionTest.php";
require "$tests/YamlFrameworkExtensionTest.php";

$results = [];
foreach (['Php', 'Yaml'] as $loader) {
    $class = "Symfony\\Bundle\\FrameworkBundle\\Tests\\DependencyInjection\\{$loader}FrameworkExtensionTest";
    $r = new ReflectionClass($class);
    $methods = [];
    foreach ($r->getMethods(ReflectionMethod::IS_PUBLIC) as $method) {
        if (str_starts_with($method->name, 'test') && !$method->isStatic()) {
            $methods[] = $method;
        }
    }
    usort($methods, static fn ($a, $b) => strcmp($a->name, $b->name));
    foreach ($methods as $method) {
        $sets = data_sets($method);
        foreach ($sets ?? ['' => []] as $label => $arguments) {
            $results["{$loader}FrameworkExtensionTest"][$method->name.$label] = run_test($class, $method, $arguments, $deprecations);
        }
    }
}

// What each Fixtures/php file does to a container.
$fixtures = [];
foreach (glob("$tests/Fixtures/php/*.php") as $file) {
    $container = new ContainerBuilder();
    $container->registerExtension(new FrameworkExtension());
    $before = ['parameters' => [], 'definitions' => array_keys($container->getDefinitions()), 'aliases' => array_keys($container->getAliases())];
    $loader = new PhpFileLoader($container, new FileLocator("$tests/Fixtures/php"));
    $loader->load(basename($file));
    $definitions = [];
    foreach ($container->getDefinitions() as $id => $definition) {
        if (!\in_array($id, $before['definitions'], true)) {
            $definitions[] = [$id, $definition->getClass(), $definition->isPublic()];
        }
    }
    $aliases = [];
    foreach ($container->getAliases() as $id => $alias) {
        if (!\in_array($id, $before['aliases'], true)) {
            $aliases[] = [$id, (string) $alias, $alias->isPublic()];
        }
    }
    $parameters = [];
    foreach ($container->getParameterBag()->all() as $name => $value) {
        $parameters[] = [$name, typed_value($value)];
    }
    $fixtures[basename($file, '.php')] = [
        'configs' => typed_value($container->getExtensionConfig('framework')),
        'parameters' => $parameters,
        'definitions' => $definitions,
        'aliases' => $aliases,
    ];
}
ksort($fixtures);

$root = static fn (string $s): string => str_replace('/work/upstream', 'ROOT', $s);

echo json_encode([
    'versions' => $versions,
    'extensions' => get_loaded_extensions(),
    'results' => $results,
    'fixtures' => $fixtures,
    'classes' => declared_classes($root),
], JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE | JSON_THROW_ON_ERROR), "\n";
}
