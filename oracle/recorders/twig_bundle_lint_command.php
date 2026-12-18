<?php
// symfony/twig-bundle Command/LintCommand vectors (scripts/record.sh
// twig-bundle-lint-command) for
// crates/twig-bundle/tests/data/lint_command.json: getHelp(), the
// display and status of linting a bundle path ("@AppBundle/views",
// which the kernel locates in a directory with one valid template), and
// what linting a bundle path without an application throws.

require __DIR__.'/lib/upstream_install.php';
upstream_install('symfony/twig-bundle', ['symfony/framework-bundle', 'symfony/console', 'symfony/finder']);

use Symfony\Bundle\FrameworkBundle\Console\Application;
use Symfony\Bundle\TwigBundle\Command\LintCommand;
use Symfony\Component\Config\Loader\LoaderInterface;
use Symfony\Component\Console\Tester\CommandTester;
use Symfony\Component\HttpKernel\Kernel;
use Twig\Environment;
use Twig\Loader\FilesystemLoader;

$dir = sys_get_temp_dir().'/twig_bundle_lint_'.getmypid();
@mkdir($dir);
file_put_contents($dir.'/index.html.twig', '{{ foo }}');

$kernel = new class('test', false, $dir) extends Kernel {
    public function __construct(string $env, bool $debug, private string $dir)
    {
        parent::__construct($env, $debug);
    }

    public function registerBundles(): iterable
    {
        return [];
    }

    public function registerContainerConfiguration(LoaderInterface $loader): void
    {
    }

    public function locateResource(string $name): string
    {
        return '@AppBundle/views' === $name ? $this->dir : throw new \InvalidArgumentException('no '.$name);
    }
};

$twig = new Environment(new FilesystemLoader());

$command = new LintCommand($twig);
$help = $command->getHelp();

$command->setApplication(new Application($kernel));
$tester = new CommandTester($command);
$status = $tester->execute(['filename' => ['@AppBundle/views']], ['decorated' => false]);
$display = $tester->getDisplay(true);

$orphan = new CommandTester(new LintCommand($twig));
try {
    $orphan->execute(['filename' => ['@AppBundle/views']], ['decorated' => false]);
    $thrown = null;
} catch (\Throwable $e) {
    $thrown = [$e::class, $e->getMessage()];
}

unlink($dir.'/index.html.twig');
rmdir($dir);

echo json_encode(['help' => $help, 'status' => $status, 'display' => $display, 'no_application' => $thrown], JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES), "\n";
