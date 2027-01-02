<?php
// Sources and results are base64.
//
// Records php_strip_whitespace() on small PHP files, for crates/validator's
// php::strip_whitespace (Command/DebugCommand.php reads a file's namespace
// and class from its result).
//
//   php oracle/recorders/validator_strip_whitespace.php > crates/validator/tests/data/strip_whitespace.json

$sources = [
    "<?php\n\nnamespace App;\n\n/**\n * This class has the word \"class\" in its description.\n */\nclass Foo\n{\n}\n",
    "<?php\n// namespace Wrong;\n# class Wrong\n#[Attribute(Foo::class)]\nclass  Foo extends Bar {}",
    "<?php\nnamespace /* a */ App /* b */ ;\nclass/* c */Foo {}",
    "<?php class // c\nFoo {}",
    "<?php class // c\n\n  // d\r\n Foo {} // the end",
    "<?php\r\n\r\nfinal class Foo {\r\n  public string \$name = ' two  spaces /* kept */ ';\r\n}\r\n",
    "<?php\n\$a = \"x  {\$b}  // kept\";\n\$c = 1;\n",
    "html  /* kept */ <?php /* gone */ echo  1 ?>\n  text  // kept\n<?= 2 ?>",
    "",
    "no  PHP",
    "<?php /* not closed",
];

$file = tempnam(sys_get_temp_dir(), 'strip');
$cases = [];
foreach ($sources as $source) {
    file_put_contents($file, $source);
    $cases[] = ['source' => base64_encode($source), 'stripped' => base64_encode(php_strip_whitespace($file))];
}
unlink($file);

echo json_encode(['php' => PHP_VERSION, 'cases' => $cases], JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES), "\n";
