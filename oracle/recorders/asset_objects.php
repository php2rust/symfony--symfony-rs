<?php
// A package, a version strategy and a context that an application writes, in
// the classes of the Asset component (scripts/record.sh asset-objects).
// crates/asset/tests/objects_recorded.rs makes the same objects.
//
//   php asset_objects.php

require '/demo/vendor/autoload.php';

use Symfony\Component\Asset\Context\ContextInterface;
use Symfony\Component\Asset\PackageInterface;
use Symfony\Component\Asset\Packages;
use Symfony\Component\Asset\PathPackage;
use Symfony\Component\Asset\UrlPackage;
use Symfony\Component\Asset\VersionStrategy\VersionStrategyInterface;

final class OwnStrategy implements VersionStrategyInterface
{
    public function getVersion(string $path): string
    {
        return 'v-'.$path;
    }

    public function applyVersion(string $path): string
    {
        return 'missing.css' === $path ? throw new DomainException('No '.$path, 7) : $path.'?'.$this->getVersion($path);
    }
}

final class OwnContext implements ContextInterface
{
    public function getBasePath(): string
    {
        return '/shop';
    }

    public function isSecure(): bool
    {
        return true;
    }
}

final class OwnPackage implements PackageInterface
{
    public function getVersion(string $path): string
    {
        return 'own';
    }

    public function getUrl(string $path): string
    {
        return '/own/'.$path;
    }
}

$packages = new Packages(new PathPackage('assets', new OwnStrategy(), new OwnContext()), [
    'own' => new OwnPackage(),
    'url' => new UrlPackage(['http://a.example', 'https://b.example'], new OwnStrategy(), new OwnContext()),
]);
$recorded = [];
foreach ([['getUrl', 'app.css', null], ['getVersion', 'app.css', null], ['getUrl', 'missing.css', null], ['getUrl', 'app.css', 'own'], ['getVersion', 'app.css', 'own'], ['getUrl', 'app.css', 'url']] as [$method, $path, $package]) {
    try {
        $result = ['gives' => $packages->$method($path, $package)];
    } catch (DomainException $e) {
        $result = ['throws' => $e::class, 'message' => $e->getMessage(), 'code' => $e->getCode()];
    }
    $recorded[] = ['method' => $method, 'path' => $path, 'package' => $package] + $result;
}
echo json_encode($recorded, JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES | JSON_THROW_ON_ERROR), "\n";
