<?php
// symfony/runtime ConsoleApplicationRunner vectors (scripts/record.sh
// runtime-console-application-runner) for
// crates/runtime/tests/data/console_application_runner.json. Upstream
// tests the runner only through its phpt applications.
//
// Each case: [title, default env or null, whether the application
// declares its own --env option, input parameters, exit code, output].
// The application (auto exit off) has one command "show" that writes the
// application's option names and the --env and --no-debug values it
// gets.

require __DIR__.'/lib/upstream_install.php';
upstream_install('symfony/runtime', ['symfony/console']);

use Symfony\Component\Console\Application;
use Symfony\Component\Console\Command\Command;
use Symfony\Component\Console\Input\ArrayInput;
use Symfony\Component\Console\Input\InputInterface;
use Symfony\Component\Console\Input\InputOption;
use Symfony\Component\Console\Output\BufferedOutput;
use Symfony\Component\Console\Output\OutputInterface;
use Symfony\Component\Runtime\Runner\Symfony\ConsoleApplicationRunner;

$cases = [
    ['no default env', null, false, ['command' => 'show']],
    ['default env', 'dev', false, ['command' => 'show']],
    ['env given', 'dev', false, ['command' => 'show', '--env' => 'prod', '--no-debug' => true]],
    ['shortcut given', 'test', false, ['command' => 'show', '-e' => 'prod']],
    ['own env option', 'dev', true, ['command' => 'show']],
];

$out = [];
foreach ($cases as [$title, $defaultEnv, $ownEnv, $parameters]) {
    $application = new Application('app', '1.0');
    $application->setAutoExit(false);
    if ($ownEnv) {
        $application->getDefinition()->addOption(new InputOption('env', null, InputOption::VALUE_OPTIONAL, 'Own env.', 'own'));
    }
    $command = new Command('show');
    $command->setCode(static function (InputInterface $input, OutputInterface $output) use ($application): int {
        $output->writeln(implode(',', array_keys($application->getDefinition()->getOptions())));
        foreach (['env', 'no-debug'] as $name) {
            $output->writeln($name.'='.($input->hasOption($name) ? var_export($input->getOption($name), true) : '-'));
        }

        return 3;
    });
    $application->addCommand($command);

    $output = new BufferedOutput();
    $runner = new ConsoleApplicationRunner($application, $defaultEnv, new ArrayInput($parameters), $output);
    $code = $runner->run();
    $out[] = [$title, $defaultEnv, $ownEnv, $parameters, $code, $output->fetch()];
}

echo json_encode($out, JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES), "\n";
