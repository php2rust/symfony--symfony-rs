<?php

// Records the assertions of symfony/workflow's dumper tests
// (Tests/Dumper/*Test.php) for crates/workflow/tests/dumper/*.rs: the
// tests run against upstream's dumpers with a small PHPUnit stand-in that
// writes down what each assertion expects (assertEquals,
// assertStringEqualsFile, assertStringContainsString and
// assertStringNotContainsString), and fails if the dump does not match.
// Prints JSON: {"<Test>::<method>[#<data set>]": [[kind, expected], ...]}.

namespace PHPUnit\Framework\Attributes {
    #[\Attribute(\Attribute::TARGET_METHOD | \Attribute::IS_REPEATABLE)]
    final class DataProvider
    {
        public function __construct(public string $methodName)
        {
        }
    }
}

namespace PHPUnit\Framework {
    abstract class TestCase
    {
        public static array $log = [];

        private static function record(string $kind, mixed $expected, bool $ok): void
        {
            if (!$ok) {
                throw new \RuntimeException("$kind failed: ".var_export($expected, true));
            }
            self::$log[] = [$kind, $expected];
        }

        public function assertEquals(mixed $expected, mixed $actual): void
        {
            self::record('equals', $expected, $expected == $actual);
        }

        public function assertSame(mixed $expected, mixed $actual): void
        {
            self::record('equals', $expected, $expected === $actual);
        }

        public function assertStringEqualsFile(string $file, string $actual): void
        {
            $expected = file_get_contents($file);
            self::record('equals', $expected, $expected === $actual);
        }

        public function assertStringContainsString(string $needle, string $haystack): void
        {
            self::record('contains', $needle, str_contains($haystack, $needle));
        }

        public function assertStringNotContainsString(string $needle, string $haystack): void
        {
            self::record('not_contains', $needle, !str_contains($haystack, $needle));
        }
    }
}

namespace {
    spl_autoload_register(static function (string $class): void {
        $prefix = 'Symfony\\Component\\Workflow\\';
        if (str_starts_with($class, $prefix)) {
            $file = __DIR__.'/../../upstream/symfony/workflow/'.str_replace('\\', '/', substr($class, strlen($prefix))).'.php';
            if (is_file($file)) {
                require $file;
            }
        }
    });

    $results = [];
    foreach (glob(__DIR__.'/../../upstream/symfony/workflow/Tests/Dumper/*Test.php') as $file) {
        $class = 'Symfony\\Component\\Workflow\\Tests\\Dumper\\'.basename($file, '.php');
        $reflection = new ReflectionClass($class);
        foreach ($reflection->getMethods(ReflectionMethod::IS_PUBLIC) as $method) {
            if (!str_starts_with($method->getName(), 'test')) {
                continue;
            }
            $name = $reflection->getShortName().'::'.$method->getName();
            $providers = $method->getAttributes(PHPUnit\Framework\Attributes\DataProvider::class);
            $sets = [null => []];
            if ($providers) {
                $provider = new ReflectionMethod($class, $providers[0]->newInstance()->methodName);
                $sets = iterator_to_array($provider->invoke(null), true);
            }
            foreach ($sets as $key => $arguments) {
                PHPUnit\Framework\TestCase::$log = [];
                $method->invokeArgs($reflection->newInstanceWithoutConstructor(), $arguments);
                $results[$providers ? "$name#$key" : $name] = PHPUnit\Framework\TestCase::$log;
            }
        }
    }
    ksort($results);
    echo json_encode($results, JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE | JSON_THROW_ON_ERROR), "\n";
}
