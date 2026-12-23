@echo off
rem The Windows form of the "php" stand-in next to this file: "php -r CODE"
rem for the PHP code of ProcessHelperTest. PHP itself never runs.
rem
rem Upstream: none
if not "%~1"=="-r" exit 255
if "%~2"=="echo 42;" (
    <nul set /p "=42"
    exit 0
)
if "%~2"=="echo '<info>42</info>';" (
    <nul set /p "=<info>42</info>"
    exit 0
)
if "%~2"=="fwrite(STDERR, 'error message');usleep(50000);fwrite(STDOUT, 'out message');exit(252);" goto error
if "%~2"=="fwrite(STDERR, 'error message');usleep(500000);fwrite(STDOUT, 'out message');exit(252);" goto error
rem A parse error ("syntax error"): PHP exits with 255.
exit 255

:error
<nul set /p "=error message" >&2
ping -n 2 127.0.0.1 >nul
<nul set /p "=out message"
exit 252
