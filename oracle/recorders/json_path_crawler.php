<?php
// The crawls of symfony/json-path's JsonCrawlerTest and CustomFunctionTest,
// and the tokenize() calls of JsonPathTokenizerTest,
// as vectors for crates/json-path/tests/data/crawls.json (scripts/record.sh
// json-path-crawls): the tests run on the pinned sources (upstream/), with a
// minimal stand-in for PHPUnit's TestCase, and every JsonCrawler they make
// records its input and what each find() returned or threw.
//
// The tests must pass: the recorder stops with an error otherwise. Inputs
// and queries longer than MAX_RECORDED bytes are not recorded, only their
// length and MD5: the Rust tests build them. A result whose JSON
// (json_encode() with JSON_PRESERVE_ZERO_FRACTION, JSON_UNESCAPED_SLASHES
// and JSON_UNESCAPED_UNICODE) is longer than MAX_RECORDED_RESULT bytes is
// recorded as its count and the MD5 of that JSON.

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
    class AssertionFailedError extends \Exception
    {
    }

    abstract class TestCase
    {
        public ?string $expectedException = null;
        public ?string $expectedMessage = null;
        public ?string $expectedMessageRegex = null;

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

        public function expectNotToPerformAssertions(): void
        {
        }

        public function markTestSkipped(string $message): never
        {
            throw new AssertionFailedError('skipped: '.$message);
        }

        public static function fail(string $message = ''): never
        {
            throw new AssertionFailedError($message);
        }

        private static function check(bool $ok, string $what): void
        {
            if (!$ok) {
                throw new AssertionFailedError($what);
            }
        }

        public static function assertSame($expected, $actual, string $message = ''): void
        {
            self::check($expected === $actual, 'assertSame '.$message);
        }

        public static function assertEquals($expected, $actual, string $message = ''): void
        {
            self::check($expected == $actual, 'assertEquals '.$message);
        }

        public static function assertCount(int $count, $actual, string $message = ''): void
        {
            self::check($count === \count($actual), 'assertCount '.$message);
        }

        public static function assertEmpty($actual, string $message = ''): void
        {
            self::check(empty($actual), 'assertEmpty '.$message);
        }

        public static function assertNotEmpty($actual, string $message = ''): void
        {
            self::check(!empty($actual), 'assertNotEmpty '.$message);
        }

        public static function assertTrue($actual, string $message = ''): void
        {
            self::check(true === $actual, 'assertTrue '.$message);
        }

        // the bounds on time, memory and bytes read: the recording itself
        // costs time and memory, so a miss is only reported
        public static function assertLessThan($expected, $actual, string $message = ''): void
        {
            if (!($actual < $expected)) {
                fwrite(\STDERR, "note: assertLessThan($expected, $actual) missed while recording $message\n");
            }
        }

        public static function assertLessThanOrEqual($expected, $actual, string $message = ''): void
        {
            if (!($actual <= $expected)) {
                fwrite(\STDERR, "note: assertLessThanOrEqual($expected, $actual) missed while recording $message\n");
            }
        }

        public static function assertInstanceOf(string $class, $actual, string $message = ''): void
        {
            self::check($actual instanceof $class, 'assertInstanceOf '.$message);
        }

        public static function assertArrayHasKey($key, $array, string $message = ''): void
        {
            self::check(\array_key_exists($key, $array), 'assertArrayHasKey '.$message);
        }

        public static function assertStringContainsString(string $needle, string $haystack, string $message = ''): void
        {
            self::check(str_contains($haystack, $needle), 'assertStringContainsString '.$message);
        }

        public static function assertContains($needle, $haystack, string $message = ''): void
        {
            self::check(\in_array($needle, $haystack, true), 'assertContains '.$message);
        }
    }
}

namespace Symfony\Component\JsonPath {
    const MAX_RECORDED = 65536;
    const MAX_RECORDED_RESULT = 32768;

    final class Recorder
    {
        /** @var list<array> */
        public static array $crawls = [];
        public static int $crawlers = 0;
        /** Whether to record the tokenizer's calls: in its own test only. */
        public static bool $recordTokenize = false;
    }

    function record_string(string $s): string|array
    {
        if (\strlen($s) > MAX_RECORDED) {
            return ['length' => \strlen($s), 'md5' => hash('md5', $s)];
        }

        return $s;
    }

    function record_value(mixed $value): mixed
    {
        // a list, a map (as pairs, so that numeric keys and their order stay), or a scalar
        if (\is_array($value)) {
            return array_is_list($value)
                ? ['list' => array_map(__NAMESPACE__.'\record_value', $value)]
                : ['map' => array_map(static fn ($k, $v) => [$k, record_value($v)], array_keys($value), array_values($value))];
        }
        if (\is_float($value)) {
            return ['float' => var_export($value, true)];
        }
        if (\is_string($value)) {
            return ['string' => record_string($value)];
        }

        return $value;
    }
}

namespace {
    $root = getenv('UPSTREAM') ?: '/work/upstream';
    $map = [
        'Symfony\\Component\\JsonPath\\Tests\\' => "$root/symfony/json-path/Tests/",
        'Symfony\\Component\\JsonPath\\' => "$root/symfony/json-path/",
        'Symfony\\Component\\JsonStreamer\\' => "$root/symfony/json-streamer/",
        'Symfony\\Contracts\\Service\\' => "$root/symfony/service-contracts/",
        'Psr\\Container\\' => "$root/psr/container/src/",
    ];

    spl_autoload_register(static function (string $class) use ($map, $root): void {
        if ('Symfony\\Component\\JsonPath\\JsonCrawler' === $class) {
            // the pinned crawler, renamed, under a recording subclass
            $code = file_get_contents("$root/symfony/json-path/JsonCrawler.php");
            $code = str_replace('final class JsonCrawler implements', 'class RealJsonCrawler implements', $code);
            $code = str_replace('private function', 'protected function', $code);
            eval('?>'.$code);
            eval(<<<'PHP'
                namespace Symfony\Component\JsonPath;

                final class JsonCrawler extends RealJsonCrawler
                {
                    private int $recordedId;

                    public function __construct(mixed $raw, ?\Psr\Container\ContainerInterface $functionsProvider = null, array $functionsMetadata = [])
                    {
                        $this->recordedId = Recorder::$crawlers++;
                        $input = $raw;
                        if (\is_resource($raw)) {
                            $position = ftell($raw);
                            $input = ['stream' => record_string(stream_get_contents($raw, null, 0))];
                            fseek($raw, $position);
                        } elseif (\is_string($raw)) {
                            $input = record_string($raw);
                        } else {
                            $input = ['value' => get_debug_type($raw)];
                        }
                        $functions = null;
                        if (null !== $functionsProvider) {
                            $property = new \ReflectionProperty($functionsProvider, 'functions');
                            $functions = array_keys($property->getValue($functionsProvider));
                        }
                        Recorder::$crawls[] = [
                            'new' => $this->recordedId,
                            'functions' => $functions,
                            'raw' => $input,
                            'metadata' => array_map(static fn (array $m) => [
                                'arity' => $m['arity'] ?? null,
                                'return_type' => isset($m['return_type']) ? $m['return_type']->name : null,
                            ], $functionsMetadata),
                        ];

                        parent::__construct($raw, $functionsProvider, $functionsMetadata);
                    }

                    public function find(string|JsonPath $query): array
                    {
                        $record = ['find' => $this->recordedId, 'query' => record_string((string) $query)];
                        try {
                            $result = parent::find($query);
                            $json = json_encode($result, \JSON_PRESERVE_ZERO_FRACTION | \JSON_UNESCAPED_SLASHES | \JSON_UNESCAPED_UNICODE | \JSON_THROW_ON_ERROR, 100000);
                            $record['result'] = \strlen($json) > MAX_RECORDED_RESULT
                                ? ['count' => \count($result), 'md5' => hash('md5', $json)]
                                : record_value($result);
                            Recorder::$crawls[] = $record;

                            return $result;
                        } catch (\Throwable $e) {
                            $record['error'] = ['class' => $e::class, 'message' => record_string($e->getMessage())];
                            Recorder::$crawls[] = $record;

                            throw $e;
                        }
                    }
                }
                PHP);

            return;
        }

        if ('Symfony\\Component\\JsonPath\\Tokenizer\\JsonPathTokenizer' === $class) {
            // the pinned tokenizer, renamed, under a recording subclass
            $code = file_get_contents("$root/symfony/json-path/Tokenizer/JsonPathTokenizer.php");
            $code = str_replace('final class JsonPathTokenizer', 'class RealJsonPathTokenizer', $code);
            eval('?>'.$code);
            eval(<<<'PHP'
                namespace Symfony\Component\JsonPath\Tokenizer;

                use Symfony\Component\JsonPath\JsonPath;
                use Symfony\Component\JsonPath\Recorder;

                final class JsonPathTokenizer extends RealJsonPathTokenizer
                {
                    public static function tokenize(JsonPath $query): array
                    {
                        if (!Recorder::$recordTokenize) {
                            return parent::tokenize($query);
                        }

                        $record = ['tokenize' => \Symfony\Component\JsonPath\record_string((string) $query)];
                        try {
                            $tokens = parent::tokenize($query);
                            $record['tokens'] = array_map(static fn (JsonPathToken $t) => [$t->type->name, \Symfony\Component\JsonPath\record_string($t->value)], $tokens);
                            Recorder::$crawls[] = $record;

                            return $tokens;
                        } catch (\Throwable $e) {
                            $record['error'] = ['class' => $e::class, 'message' => \Symfony\Component\JsonPath\record_string($e->getMessage())];
                            Recorder::$crawls[] = $record;

                            throw $e;
                        }
                    }
                }
                PHP);

            return;
        }

        foreach ($map as $prefix => $dir) {
            if (str_starts_with($class, $prefix)) {
                $file = $dir.str_replace('\\', '/', substr($class, \strlen($prefix))).'.php';
                if (is_file($file)) {
                    require $file;
                }

                return;
            }
        }
    });

    $tests = [];
    foreach ([
        'Symfony\\Component\\JsonPath\\Tests\\JsonCrawlerTest',
        'Symfony\\Component\\JsonPath\\Tests\\Functions\\CustomFunctionTest',
        'Symfony\\Component\\JsonPath\\Tests\\Tokenizer\\JsonPathTokenizerTest',
    ] as $class) {
        Symfony\Component\JsonPath\Recorder::$recordTokenize = str_ends_with($class, 'TokenizerTest');
        $reflection = new ReflectionClass($class);
        foreach ($reflection->getMethods(ReflectionMethod::IS_PUBLIC) as $method) {
            if (!str_starts_with($method->name, 'test') || $method->isStatic()) {
                continue;
            }

            $datasets = ['' => []];
            foreach ($method->getAttributes(PHPUnit\Framework\Attributes\DataProvider::class) as $attribute) {
                $provider = $attribute->getArguments()[0];
                $datasets = [];
                foreach ($class::$provider() as $name => $arguments) {
                    $datasets[$name] = $arguments;
                }
            }

            if ($rows = $method->getAttributes(PHPUnit\Framework\Attributes\TestWith::class)) {
                $datasets = array_map(static fn (ReflectionAttribute $row): array => $row->getArguments()[0], $rows);
            }

            foreach ($datasets as $name => $arguments) {
                Symfony\Component\JsonPath\Recorder::$crawls = [];
                Symfony\Component\JsonPath\Recorder::$crawlers = 0;
                $test = $reflection->newInstance();
                $thrown = null;
                try {
                    $method->invokeArgs($test, $arguments);
                } catch (PHPUnit\Framework\AssertionFailedError $e) {
                    fwrite(\STDERR, "FAILED {$reflection->getShortName()}::{$method->name} $name: {$e->getMessage()}\n");
                    exit(1);
                } catch (Throwable $e) {
                    $thrown = $e;
                }

                if (null !== $test->expectedException) {
                    $ok = $thrown instanceof $test->expectedException
                        && (null === $test->expectedMessage || str_contains($thrown->getMessage(), $test->expectedMessage))
                        && (null === $test->expectedMessageRegex || preg_match($test->expectedMessageRegex, $thrown->getMessage()));
                    if (!$ok) {
                        fwrite(\STDERR, "FAILED {$reflection->getShortName()}::{$method->name} $name: expected {$test->expectedException}, got ".($thrown ? $thrown::class.': '.$thrown->getMessage() : 'nothing')."\n");
                        exit(1);
                    }
                } elseif (null !== $thrown) {
                    fwrite(\STDERR, "FAILED {$reflection->getShortName()}::{$method->name} $name: ".$thrown::class.': '.$thrown->getMessage()."\n");
                    exit(1);
                }

                $tests[] = [
                    'class' => $reflection->getShortName(),
                    'method' => $method->name,
                    'dataset' => (string) $name,
                    'expected_exception' => null === $test->expectedException ? null : [
                        'class' => $test->expectedException,
                        'message' => $test->expectedMessage,
                        'regex' => $test->expectedMessageRegex,
                    ],
                    'crawls' => Symfony\Component\JsonPath\Recorder::$crawls,
                ];
            }
        }
    }

    echo json_encode($tests, \JSON_UNESCAPED_SLASHES | \JSON_UNESCAPED_UNICODE | \JSON_INVALID_UTF8_SUBSTITUTE | \JSON_THROW_ON_ERROR, 100000), "\n";
}
