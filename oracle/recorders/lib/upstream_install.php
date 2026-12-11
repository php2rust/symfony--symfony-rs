<?php
// A Composer install made of the pinned checkouts in upstream/: the root
// package (an upstream/ directory name, e.g. symfony/asset-mapper) with its
// require-dev, and what they require, recursively, as `composer install`
// in that package's own repository gives it. Registers an autoloader for
// their psr-4 and classmap entries, loads their autoload files, and
// declares Composer\InstalledVersions over them (dev-only packages are
// those only the root's require-dev reaches).
//
// Recorders call upstream_install('symfony/asset-mapper') before loading
// any class. A recorder that stands for an application gives its own
// require-dev list instead of the root package's
// (upstream_install('symfony/framework-bundle', ['symfony/form'])).

function upstream_install(string $root, ?array $requireDev = null): array
{
    $dirs = [];
    foreach (glob('/work/upstream/*/*/composer.json') as $json) {
        $c = json_decode(file_get_contents($json), true, 512, JSON_THROW_ON_ERROR);
        $dirs[$c['name'] ?? basename(dirname($json, 2)).'/'.basename(dirname($json))] = dirname($json);
    }
    $composer = static fn (string $name): array => json_decode(file_get_contents($dirs[$name].'/composer.json'), true, 512, JSON_THROW_ON_ERROR);
    $closure = static function (array $pending) use ($dirs, $composer): array {
        $kept = [];
        while ($pending) {
            $name = array_shift($pending);
            if (isset($kept[$name]) || !isset($dirs[$name])) {
                continue;
            }
            $kept[$name] = true;
            $c = $composer($name);
            foreach (array_keys($c['require'] ?? []) as $required) {
                $pending[] = $required;
            }
            // A package that provides or replaces another counts as it.
            foreach (array_keys(($c['provide'] ?? []) + ($c['replace'] ?? [])) as $provided) {
                $kept[$provided] ??= true;
            }
        }

        return $kept;
    };
    $rootComposer = $composer($root);
    $noDev = $closure([$root]);
    $all = $closure(array_merge([$root], $requireDev ?? array_keys($rootComposer['require-dev'] ?? [])));

    $maps = [];
    $classmap = [];
    foreach ($all as $name => $_) {
        if (!isset($dirs[$name])) {
            continue;
        }
        $dir = $dirs[$name];
        $c = $composer($name);
        foreach ($c['autoload']['psr-4'] ?? [] as $prefix => $paths) {
            foreach ((array) $paths as $path) {
                $maps[] = [$prefix, rtrim($dir.'/'.$path, '/').'/'];
            }
        }
        foreach ($c['autoload']['classmap'] ?? [] as $path) {
            $path = $dir.'/'.$path;
            $files = is_file($path) ? [$path] : new RecursiveIteratorIterator(new RecursiveDirectoryIterator($path, FilesystemIterator::SKIP_DOTS));
            foreach ($files as $file) {
                if (str_ends_with($file, '.php') && preg_match('/^\s*(?:final\s+|abstract\s+)?(?:class|interface|trait|enum)\s+(\w+)/m', file_get_contents($file), $m)
                    && preg_match('/^namespace\s+([^;]+);/m', file_get_contents($file), $ns)) {
                    $classmap[$ns[1].'\\'.$m[1]] = (string) $file;
                }
            }
        }
    }
    usort($maps, static fn ($a, $b) => strlen($b[0]) <=> strlen($a[0]));
    spl_autoload_register(static function (string $class) use ($maps, $classmap): void {
        if (isset($classmap[$class])) {
            require $classmap[$class];

            return;
        }
        foreach ($maps as [$prefix, $dir]) {
            if (str_starts_with($class, $prefix)) {
                $file = $dir.str_replace('\\', '/', substr($class, strlen($prefix))).'.php';
                if (is_file($file)) {
                    require $file;

                    return;
                }
            }
        }
    });

    $versions = [];
    foreach ($all as $name => $_) {
        $versions[$name] = [
            'dev_requirement' => !isset($noDev[$name]),
            'version' => upstream_version($name),
        ];
    }
    $GLOBALS['upstream_install'] = ['root' => $root, 'versions' => $versions];
    eval(<<<'PHP'
        namespace Composer;

        class InstalledVersions
        {
            public static function isInstalled(string $packageName, bool $includeDevRequirements = true): bool
            {
                $package = $GLOBALS['upstream_install']['versions'][$packageName] ?? null;

                return null !== $package && ($includeDevRequirements || !$package['dev_requirement']);
            }

            public static function getRootPackage(): array
            {
                return ['name' => $GLOBALS['upstream_install']['root']];
            }

            public static function getVersion(string $packageName): ?string
            {
                return $GLOBALS['upstream_install']['versions'][$packageName]['version'] ?? null;
            }

            public static function getPrettyVersion(string $packageName): ?string
            {
                return self::getVersion($packageName);
            }

            public static function getInstalledPackages(): array
            {
                return array_keys($GLOBALS['upstream_install']['versions']);
            }
        }
        PHP);

    foreach ($all as $name => $_) {
        if (isset($dirs[$name])) {
            foreach ($composer($name)['autoload']['files'] ?? [] as $file) {
                require_once $dirs[$name].'/'.$file;
            }
        }
    }

    return $versions;
}

/**
 * The normalized version of a checkout, from its pin (parity/packages.tsv,
 * else upstream.tsv's tag): v8.1.10 and 8.1.10 give 8.1.10.0.
 */
function upstream_version(string $name): ?string
{
    static $pins;
    if (null === $pins) {
        $pins = [];
        foreach (['/work/parity/packages.tsv' => 1, '/work/upstream.tsv' => 2] as $file => $column) {
            foreach (file($file, FILE_IGNORE_NEW_LINES) as $line) {
                if ('' === $line || '#' === $line[0]) {
                    continue;
                }
                $fields = explode("\t", $line);
                $pins[$fields[0]] ??= $fields[$column] ?? '';
            }
        }
    }
    if (!preg_match('/^v?(\d+)\.(\d+)\.(\d+)$/', $pins[$name] ?? '', $m)) {
        return null;
    }

    return "$m[1].$m[2].$m[3].0";
}
