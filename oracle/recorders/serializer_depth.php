<?php
// Records what symfony/serializer does with deeply nested objects, for
// crates/serializer/tests/depth_test.rs. PHP's call stack is not the
// thread's stack, so the Serializer follows a document as deep as the
// decoder reads it (json_decode() with depth 512: 511 arrays and objects,
// libxml: 256 elements) and writes the objects back. Prints JSON.
//
// Each case is a document made of `open` repeated `levels` times, `inside`,
// and `close` repeated `levels` times, between `before` and `after`. The
// answer is the number of objects in the chain and the document that
// serialize() gives for them, or the exception.
//
// The cases with no class are arrays that the application made, written
// as CSV: no decoder limits their depth, and CsvEncoder::flatten() calls
// itself for each level.
//
// serialize() of the 256 Php74Full objects needs 129 MB (each property
// with no value throws and is caught), more than the default memory_limit
// of 128 MB, so the recorder runs with a higher limit. The other cases
// need 20 MB or less.
//
//   scripts/record.sh serializer-depth

require __DIR__.'/lib/upstream_install.php';

// The test file declares a TestCase subclass next to its fixtures; the
// recorder needs only the fixtures, so PHPUnit is a stand-in that declares
// any class, interface or trait it is asked for.
spl_autoload_register(static function (string $class): void {
    foreach (['PHPUnit\\', 'Symfony\\Bridge\\PhpUnit\\'] as $prefix) {
        if (str_starts_with($class, $prefix)) {
            $pos = strrpos($class, '\\');
            $ns = substr($class, 0, $pos);
            $short = substr($class, $pos + 1);
            $kind = str_ends_with($short, 'Trait') ? 'trait' : (str_ends_with($short, 'Interface') ? 'interface' : 'abstract class');
            eval("namespace $ns; $kind $short {}");

            return;
        }
    }
});

upstream_install('symfony/serializer');

// Declares DummyWithSelfConstructorPromotedParameter.
require_once '/work/upstream/symfony/serializer/Tests/Normalizer/AbstractObjectNormalizerTest.php';

use Symfony\Component\PropertyInfo\Extractor\PhpDocExtractor;
use Symfony\Component\PropertyInfo\Extractor\ReflectionExtractor;
use Symfony\Component\PropertyInfo\PropertyInfoExtractor;
use Symfony\Component\Serializer\Encoder\CsvEncoder;
use Symfony\Component\Serializer\Encoder\JsonEncoder;
use Symfony\Component\Serializer\Encoder\XmlEncoder;
use Symfony\Component\Serializer\Normalizer\ArrayDenormalizer;
use Symfony\Component\Serializer\Normalizer\ObjectNormalizer;
use Symfony\Component\Serializer\Serializer;
use Symfony\Component\Serializer\Tests\Fixtures\Php74Full;
use Symfony\Component\Serializer\Tests\Normalizer\DummyWithSelfConstructorPromotedParameter;

$serializer = new Serializer(
    [
        new ArrayDenormalizer(),
        new ObjectNormalizer(null, null, null, new PropertyInfoExtractor([], [new PhpDocExtractor(), new ReflectionExtractor()])),
    ],
    [new JsonEncoder(), new XmlEncoder(), new CsvEncoder()],
);

$shapes = [
    // An object in a property of its own class: one level of the document
    // for each object. json_decode() reads 511 of them.
    [
        'name' => 'partner',
        'class' => DummyWithSelfConstructorPromotedParameter::class,
        'format' => 'json',
        'before' => '',
        'open' => '{"name":"n","partner":',
        'inside' => '{"name":"n"}',
        'close' => '}',
        'after' => '',
        'levels' => [1, 50, 300, 510, 511],
    ],
    // A list of objects of its own class (`@var Php74Full[]`): two levels
    // of the document for each object.
    [
        'name' => 'collection',
        'class' => Php74Full::class,
        'format' => 'json',
        'before' => '',
        'open' => '{"collection":[',
        'inside' => '{}',
        'close' => ']}',
        'after' => '',
        'levels' => [1, 50, 255, 256],
    ],
    // The same chain of objects in XML: libxml stops at 256 open elements.
    [
        'name' => 'partner in XML',
        'class' => DummyWithSelfConstructorPromotedParameter::class,
        'format' => 'xml',
        'before' => '<?xml version="1.0"?><response><name>n</name>',
        'open' => '<partner><name>n</name>',
        'inside' => '',
        'close' => '</partner>',
        'after' => '</response>',
        'levels' => [1, 50, 253, 254, 255, 256, 300],
    ],
];

function chain(object $object): int
{
    $count = 0;
    while (true) {
        ++$count;
        $next = null;
        if ($object instanceof Php74Full) {
            $next = isset($object->collection) ? ($object->collection[0] ?? null) : null;
        } else {
            $next = $object->partner;
        }
        if (null === $next) {
            return $count;
        }
        $object = $next;
    }
}

function thrown(Throwable $e): array
{
    return ['class' => $e::class, 'message' => $e->getMessage()];
}

$cases = [];
foreach ($shapes as $shape) {
    foreach ($shape['levels'] as $levels) {
        $case = $shape;
        unset($case['levels']);
        $case['levels'] = $levels;
        $document = $shape['before'].str_repeat($shape['open'], $levels).$shape['inside'].str_repeat($shape['close'], $levels).$shape['after'];
        try {
            $object = $serializer->deserialize($document, $shape['class'], $shape['format']);
            $case['objects'] = chain($object);
            try {
                $case['serialized'] = $serializer->serialize($object, $shape['format']);
            } catch (Throwable $e) {
                $case['serialize_exception'] = thrown($e);
            }
        } catch (Throwable $e) {
            $case['exception'] = thrown($e);
        }
        $cases[] = $case;
    }
}

// 512 levels: the deepest header that CsvEncoder::decode() reads again.
foreach ([1, 50, 512, 1000] as $levels) {
    $data = 'x';
    for ($i = 0; $i < $levels; ++$i) {
        $data = ['a' => $data];
    }
    $case = ['name' => 'arrays to CSV', 'format' => 'csv', 'levels' => $levels];
    try {
        $case['serialized'] = $serializer->serialize($data, 'csv');
    } catch (Throwable $e) {
        $case['serialize_exception'] = thrown($e);
    }
    $cases[] = $case;
}

echo json_encode(
    ['php' => \PHP_VERSION, 'libxml' => \LIBXML_DOTTED_VERSION, 'cases' => $cases],
    \JSON_PRETTY_PRINT | \JSON_UNESCAPED_SLASHES | \JSON_THROW_ON_ERROR,
), "\n";
