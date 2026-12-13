<?php

// lint:xliff's exact output and exit code (scripts/record.sh
// translation-xliff-lint), for what XliffLintCommandTest checks only in
// part: each XLIFF content under each file name, in each format (txt,
// json, github), normal and verbose, with and without strict file names;
// several files, a directory (one XLIFF file, in a sub-directory, as
// the order of a directory's entries is the system's), a missing file, no file and an unknown
// format. Files are written under the relative directory ../../target/xl,
// which the Rust replay uses too (its tests run in crates/translation),
// so paths and the padding SymfonyStyle adds after them are the same.
// crates/translation/tests/xliff_lint_command_test.rs replays the cases.
//
//   php translation_xliff_lint.php

require __DIR__.'/lib/upstream_install.php';
upstream_install('symfony/translation', ['symfony/console']);

use Symfony\Component\Console\Application;
use Symfony\Component\Console\Output\OutputInterface;
use Symfony\Component\Console\Tester\CommandTester;
use Symfony\Component\Translation\Command\XliffLintCommand;

// XliffLintCommandTest::createFile()
$xliff = static fn (string $source, string $targetLanguage): string => <<<XLIFF
    <?xml version="1.0"?>
    <xliff version="1.2" xmlns="urn:oasis:names:tc:xliff:document:1.2">
        <file source-language="en" target-language="$targetLanguage" datatype="plaintext" original="file.ext">
            <body>
                <trans-unit id="note">
                    <source>$source</source>
                    <target>NOTE</target>
                </trans-unit>
            </body>
        </file>
    </xliff>
    XLIFF;

// name => [file name, content]
$files = [
    'valid' => ['messages.en.xlf', $xliff('note', 'en')],
    'tag_mismatch' => ['messages.en.xlf', $xliff('note <target>', 'en')],
    'language_mismatch' => ['messages.en.xlf', $xliff('note', 'es')],
    'case_insensitive' => ['messages.zh_CN.xlf', $xliff('note', 'zh-cn')],
    'dashes' => ['messages.en-GB.xlf', $xliff('note', 'en-GB')],
    'prefix_en' => ['en.messages.xlf', $xliff('note', 'en')],
    'prefix_es' => ['en.messages.xlf', $xliff('note', 'es')],
    'empty' => ['messages.en.xlf', "  \n"],
    'not_xliff' => ['messages.en.xlf', "<?xml version=\"1.0\"?>\n<root/>\n"],
    'schema_error' => ['messages.en.xlf', str_replace('<target>NOTE</target>', '<target>NOTE</target><unknown/>', $xliff('note', 'en'))],
    'no_target_language' => ['messages.en.xlf', str_replace(' target-language="en"', '', $xliff('note', 'en'))],
    'unclosed' => ['messages.en.xlf', "<?xml version=\"1.0\"?>\n<xliff>\n\n  <file>\n"],
    'not_xml' => ['messages.en.xlf', "just text\n"],
    'xxe' => ['messages.en.xlf', str_replace("<?xml version=\"1.0\"?>\n", "<?xml version=\"1.0\"?>\n<!DOCTYPE xliff [<!ENTITY xxe SYSTEM \"http://127.0.0.1:1/payload.dtd\">]>\n", $xliff('note', 'en'))],
    'version_20' => ['messages.en.xlf', <<<XLIFF
        <?xml version="1.0" encoding="utf-8"?>
        <xliff xmlns="urn:oasis:names:tc:xliff:document:2.0" version="2.0" srcLang="en-US" trgLang="en">
            <file id="messages.en">
                <unit id="note">
                    <segment>
                        <source>note</source>
                        <target>NOTE</target>
                    </segment>
                </unit>
            </file>
        </xliff>
        XLIFF],
];

@mkdir(sys_get_temp_dir().'/a/b', 0777, true);
chdir(sys_get_temp_dir().'/a/b');
$base = '../../target/xl';
$written = [];
foreach ($files as $name => [$fileName, $content]) {
    $written[] = ['dir' => $name, 'name' => $fileName, 'content' => $content];
}
$written[] = ['dir' => 'dir/sub', 'name' => 'messages.en.xliff', 'content' => $files['valid'][1]];
$written[] = ['dir' => 'dir', 'name' => 'skipped.txt', 'content' => 'not xliff'];
foreach ($written as ['dir' => $dir, 'name' => $fileName, 'content' => $content]) {
    @mkdir("$base/$dir", 0777, true);
    file_put_contents("$base/$dir/$fileName", $content);
}

$run = static function (array $input, int $verbosity, bool $strict): array {
    $application = new Application();
    $application->addCommand(new XliffLintCommand(null, null, null, $strict));
    $tester = new CommandTester($application->find('lint:xliff'));
    try {
        $status = $tester->execute($input, ['verbosity' => $verbosity, 'decorated' => false]);
        $result = ['status' => $status, 'display' => $tester->getDisplay(true)];
    } catch (\Throwable $e) {
        $result = ['throws' => $e::class, 'message' => $e->getMessage()];
    }

    return $result;
};

putenv('GITHUB_ACTIONS');
putenv('COLUMNS=80'); // the width SymfonyStyle pads to; the replay sets it too
$verbosities = [OutputInterface::VERBOSITY_NORMAL, OutputInterface::VERBOSITY_VERBOSE];
$cases = [];
foreach ($files as $name => [$fileName]) {
    foreach (['txt', 'json', 'github'] as $format) {
        foreach ($verbosities as $verbosity) {
            foreach ([true, false] as $strict) {
                $input = ['filename' => "BASE/$name/$fileName", '--format' => $format];
                $cases[] = ['input' => $input, 'verbosity' => $verbosity, 'strict' => $strict]
                    + $run(str_replace('BASE', $base, $input), $verbosity, $strict);
            }
        }
    }
}
$more = [
    ['filename' => ['BASE/valid/messages.en.xlf', 'BASE/tag_mismatch/messages.en.xlf', 'BASE/language_mismatch/messages.en.xlf']],
    ['filename' => ['BASE/dir']],
    ['filename' => ['BASE/dir/'], '--format' => 'json'],
    ['filename' => ['BASE/missing.xlf']],
    ['filename' => []],
    ['filename' => ['BASE/valid/messages.en.xlf'], '--format' => 'xml'],
];
foreach ($more as $input) {
    foreach ($verbosities as $verbosity) {
        $replaced = json_decode(str_replace('BASE', $base, json_encode($input, JSON_UNESCAPED_SLASHES)), true);
        $cases[] = ['input' => $input, 'verbosity' => $verbosity, 'strict' => true] + $run($replaced, $verbosity, true);
    }
}

// The same run with GITHUB_ACTIONS set and no --format.
putenv('GITHUB_ACTIONS=1');
$input = ['filename' => ['BASE/tag_mismatch/messages.en.xlf']];
$cases[] = ['input' => $input, 'verbosity' => OutputInterface::VERBOSITY_NORMAL, 'strict' => true, 'github_actions' => true]
    + $run(['filename' => ["$base/tag_mismatch/messages.en.xlf"]], OutputInterface::VERBOSITY_NORMAL, true);
putenv('GITHUB_ACTIONS');

$help = (new XliffLintCommand())->getHelp();
echo json_encode(['help' => $help, 'files' => $written, 'cases' => $cases], JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE | JSON_THROW_ON_ERROR), "\n";
