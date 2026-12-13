<?php
// A secrets vault that SodiumVault (PHP's sodium extension) writes, for
// crates/framework-bundle/tests/data/sodium_vault.json
// (scripts/record.sh framework-bundle-sodium-vault): the files of
// generateKeys() and seal() of a few secrets in a "prod" vault, by base
// name, and what list(true) gives back. The Rust vault reads these files
// and writes files of the same shape (the date line aside).

require __DIR__.'/lib/upstream_install.php';
upstream_install('symfony/framework-bundle', ['symfony/string']);

use Symfony\Bundle\FrameworkBundle\Secrets\SodiumVault;

$dir = sys_get_temp_dir().'/sf_secrets_oracle/prod';
$vault = new SodiumVault($dir);
$vault->generateKeys();
$secrets = ['FOO' => "plain\ntext", 'BAR' => '', 'baz_2' => "\x00\xff'\"\\%", 'a10' => 'ten', 'a9' => 'nine'];
foreach ($secrets as $name => $value) {
    $vault->seal($name, $value);
}

$files = [];
foreach (glob($dir.'/*') as $file) {
    $files[basename($file)] = base64_encode(file_get_contents($file));
}
ksort($files);

$revealed = [];
foreach ((new SodiumVault($dir))->list(true) as $name => $value) {
    $revealed[] = [$name, base64_encode($value)];
}

echo json_encode([
    'php' => PHP_VERSION,
    'sodium' => SODIUM_LIBRARY_VERSION,
    'files' => $files,
    'list' => $revealed,
    'derived' => (string) (new SodiumVault($dir, null, 'SECRET'))->loadEnvVars()['SECRET'],
], JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES), "\n";
