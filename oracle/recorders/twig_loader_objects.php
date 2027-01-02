<?php
// A template loader of an application's own class that decorates the file
// loader, a chain of loaders, and the methods of the loaders
// (scripts/record.sh twig-loader-objects). {dir} is the directory of the
// templates. crates/twig-bridge/tests/loader_objects_recorded.rs has the
// same loader and the same files.
// Output: crates/twig-bridge/tests/data/loader_objects.json

require '/demo/vendor/autoload.php';

use Twig\Environment;
use Twig\Loader\ArrayLoader;
use Twig\Loader\ChainLoader;
use Twig\Loader\FilesystemLoader;
use Twig\Loader\LoaderInterface;
use Twig\Source;

final class ThemeLoader implements LoaderInterface
{
    private const THEME = [
        'title.twig' => 'Theme {{ x }}',
        'themed_base.twig' => "{% extends 'base.twig' %}{% block body %}theme {{ parent() }}{% endblock %}",
        'bad.twig' => "line\n{{ missing.name }}",
    ];

    public function __construct(private LoaderInterface $decorated)
    {
    }

    public function getSourceContext(string $name): Source
    {
        if ('broken.twig' === $name) {
            throw new DomainException('No templates today.', 7);
        }

        return isset(self::THEME[$name]) ? new Source(self::THEME[$name], $name, '/theme/'.$name) : $this->decorated->getSourceContext($name);
    }

    public function getCacheKey(string $name): string
    {
        return isset(self::THEME[$name]) ? 'theme:'.$name : ('broken.twig' === $name ? 'broken' : $this->decorated->getCacheKey($name));
    }

    public function isFresh(string $name, int $time): bool
    {
        return isset(self::THEME[$name]) ? $time > 100 : $this->decorated->isFresh($name, $time);
    }

    public function exists(string $name): bool
    {
        return isset(self::THEME[$name]) || 'broken.twig' === $name || $this->decorated->exists($name);
    }
}

$dir = sys_get_temp_dir().'/twig_loader_objects';
$files = [
    'title.twig' => 'File {{ x }}',
    'base.twig' => '[{% block body %}base{% endblock %}]',
    'page.twig' => "{{ include('title.twig') }}, {{ include('only_file.twig') }}, {{ include(['no.twig', 'title.twig']) }}",
    'only_file.twig' => 'only {{ x }}',
    'source.twig' => "{{ source('title.twig') }}|{{ source('no.twig', true) }}",
];
foreach ($files as $name => $code) {
    @mkdir($dir, recursive: true);
    file_put_contents($dir.'/'.$name, $code);
}
$file = new FilesystemLoader($dir);
$array = new ArrayLoader(['title.twig' => 'Array {{ x }}', 'only_array.twig' => 'only in the array']);
$loaders = [
    'own' => new ThemeLoader($file),
    'chain' => new ChainLoader([$array, new ThemeLoader($file)]),
    'array' => $array,
    'file' => $file,
];
$attempt = static function (callable $call) use ($dir): array {
    try {
        $gives = $call();
        if ($gives instanceof Source) {
            $gives = [$gives->getCode(), $gives->getName(), str_replace($dir, '{dir}', $gives->getPath())];
        }

        return ['gives' => is_string($gives) ? str_replace($dir, '{dir}', $gives) : $gives];
    } catch (Throwable $e) {
        return ['class' => $e::class, 'message' => str_replace($dir, '{dir}', $e->getMessage())];
    }
};
$results = ['rendered' => [], 'called' => []];
foreach (['own', 'chain'] as $loader) {
    foreach (['title', 'page', 'themed_base', 'source', 'only_array', 'bad', 'broken', 'no'] as $name) {
        $twig = new Environment($loaders[$loader], ['strict_variables' => true]);
        $results['rendered'][$loader.'.'.$name] = $attempt(static fn () => $twig->render($name.'.twig', ['x' => '<i>']));
    }
}
foreach ($loaders as $loader => $object) {
    foreach (['title', 'only_file', 'no'] as $name) {
        $name .= '.twig';
        $results['called'][$loader.'.'.$name] = [
            'getSourceContext' => $attempt(static fn () => $object->getSourceContext($name)),
            'getCacheKey' => $attempt(static fn () => $object->getCacheKey($name)),
            'isFresh' => $attempt(static fn () => $object->isFresh($name, 50)),
            'exists' => $attempt(static fn () => $object->exists($name)),
        ];
    }
}
echo json_encode($results, \JSON_PRETTY_PRINT | \JSON_UNESCAPED_SLASHES | \JSON_THROW_ON_ERROR), "\n";
