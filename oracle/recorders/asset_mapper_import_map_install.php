<?php
// The output of importmap:install (scripts/record.sh
// asset-mapper-import-map-install) for
// crates/asset-mapper/tests/data/import_map_install.json: CommandTester's
// status and display, and the files it downloaded, on a scratch
// importmap.php and a MockHttpClient that serves each package's +esm file
// (the cases: nothing to download, one package, two packages).

ini_set('display_errors', 'stderr');
error_reporting(E_ALL);
require __DIR__.'/lib/upstream_install.php';
upstream_install('symfony/asset-mapper', ['symfony/console', 'symfony/http-client', 'symfony/filesystem']);

use Symfony\Component\AssetMapper\Command\ImportMapInstallCommand;
use Symfony\Component\AssetMapper\ImportMap\ImportMapConfigReader;
use Symfony\Component\AssetMapper\ImportMap\RemotePackageDownloader;
use Symfony\Component\AssetMapper\ImportMap\RemotePackageStorage;
use Symfony\Component\AssetMapper\ImportMap\Resolver\JsDelivrEsmResolver;
use Symfony\Component\Console\Tester\CommandTester;
use Symfony\Component\HttpClient\MockHttpClient;
use Symfony\Component\HttpClient\Response\MockResponse;

$install = static function (array $entries): array {
    $dir = sys_get_temp_dir().'/am-install-'.bin2hex(random_bytes(4));
    mkdir($dir.'/assets/vendor', 0777, true);
    file_put_contents($dir.'/importmap.php', '<?php return '.var_export($entries, true).';');
    $storage = new RemotePackageStorage($dir.'/assets/vendor');
    $reader = new ImportMapConfigReader($dir.'/importmap.php', $storage);
    $client = new MockHttpClient(static fn (string $method, string $url) => new MockResponse(
        'export default "'.$url.'";',
        ['response_headers' => ['content-type' => 'application/javascript']],
    ));
    $downloader = new RemotePackageDownloader($storage, $reader, new JsDelivrEsmResolver($client));

    $tester = new CommandTester(new ImportMapInstallCommand($downloader, $dir));
    $status = $tester->execute([]);
    $files = [];
    foreach (new RecursiveIteratorIterator(new RecursiveDirectoryIterator($dir.'/assets/vendor', FilesystemIterator::SKIP_DOTS)) as $file) {
        $files[substr($file->getPathname(), strlen($dir) + 1)] = file_get_contents($file->getPathname());
    }
    ksort($files);

    return ['status' => $status, 'display' => $tester->getDisplay(true), 'files' => $files];
};

$out = [
    'nothing' => $install(['app' => ['path' => './assets/app.js', 'entrypoint' => true]]),
    'one package' => $install(['app' => ['path' => './assets/app.js', 'entrypoint' => true], 'lodash' => ['version' => '4.17.21']]),
    'two packages' => $install(['lodash' => ['version' => '4.17.21'], 'json5' => ['version' => '1.0.0']]),
];

echo json_encode($out, JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE | JSON_THROW_ON_ERROR), "\n";
