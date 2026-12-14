<?php
// Records stream reader files that symfony/json-streamer's tests only
// `require` (StreamReaderGeneratorTest::
// testStreamedNameWithTrailingBackslashProducesValidPhp): PHP generates
// each file, requires it and checks that it gives a callable; the file is
// recorded so that the Rust generator can be compared with it byte for
// byte. The Rust port does not run PHP files.
//
//   scripts/record.sh json-streamer-generated

require __DIR__.'/lib/upstream_install.php';

upstream_install('symfony/json-streamer');

use Symfony\Component\JsonStreamer\Mapping\PropertyMetadata;
use Symfony\Component\JsonStreamer\Mapping\PropertyMetadataLoaderInterface;
use Symfony\Component\JsonStreamer\Read\StreamReaderGenerator;
use Symfony\Component\JsonStreamer\Tests\Fixtures\Model\ClassicDummy;
use Symfony\Component\JsonStreamer\Tests\ServiceContainer;
use Symfony\Component\TypeInfo\Type;

$loader = new class implements PropertyMetadataLoaderInterface {
    public function load(string $className, array $options = [], array $context = []): array
    {
        return ['name\\' => new PropertyMetadata('id', Type::int())];
    }
};

$dir = sys_get_temp_dir().'/json_streamer_generated';
$generator = new StreamReaderGenerator($loader, new ServiceContainer(), $dir);
$out = [];
foreach (['string' => false, 'stream' => true] as $key => $decodeFromStream) {
    $path = $generator->generate(Type::object(ClassicDummy::class), $decodeFromStream);
    if (!is_callable(require $path)) {
        throw new RuntimeException($path.' does not give a callable.');
    }
    $out['trailing_backslash'][$key] = file_get_contents($path);
}
echo json_encode($out, JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES | JSON_THROW_ON_ERROR), "\n";
