<?php
// `cache:warmup` run through FrameworkBundle's console Application on a
// booted micro kernel (the test environment, debug off), as vectors for
// crates/framework-bundle/tests/data/cache_warmup.json (scripts/record.sh
// framework-bundle-cache-warmup): the exit code and the output, with and
// without --no-optional-warmers.

require __DIR__.'/lib/upstream_install.php';
upstream_install('symfony/framework-bundle');

use Symfony\Bundle\FrameworkBundle\Console\Application;
use Symfony\Bundle\FrameworkBundle\FrameworkBundle;
use Symfony\Bundle\FrameworkBundle\Kernel\MicroKernelTrait;
use Symfony\Component\Console\Input\ArrayInput;
use Symfony\Component\Console\Output\BufferedOutput;
use Symfony\Component\DependencyInjection\ContainerBuilder;
use Symfony\Component\HttpKernel\Kernel;

final class WarmupKernel extends Kernel
{
    use MicroKernelTrait;

    public function __construct(private string $dir)
    {
        parent::__construct('test', false);
    }

    public function registerBundles(): iterable
    {
        yield new FrameworkBundle();
    }

    public function getProjectDir(): string
    {
        return $this->dir;
    }

    public function getCacheDir(): string
    {
        return $this->dir.'/cache';
    }

    public function getLogDir(): string
    {
        return $this->dir.'/log';
    }

    protected function configureContainer(ContainerBuilder $c): void
    {
        $c->register('logger', \Psr\Log\NullLogger::class);
        $c->loadFromExtension('framework', ['secret' => '$ecret']);
    }
}

$out = [];
foreach ([[], ['--no-optional-warmers' => true]] as $options) {
    $dir = sys_get_temp_dir().'/warmup-'.bin2hex(random_bytes(4));
    $kernel = new WarmupKernel($dir);
    $application = new Application($kernel);
    $application->setAutoExit(false);
    $output = new BufferedOutput();
    $code = $application->run(new ArrayInput(['command' => 'cache:warmup'] + $options), $output);
    $out[] = ['options' => array_keys($options), 'code' => $code, 'output' => $output->fetch()];
}
echo json_encode($out, JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES | JSON_THROW_ON_ERROR), "\n";
