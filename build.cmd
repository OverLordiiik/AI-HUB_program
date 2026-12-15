@echo off
chcp 65001 >nul
setlocal
cd /d "%~dp0"
echo ============================================
echo   AI Hub: сборка программы
echo ============================================
echo Всё нужное (Visual Studio Build Tools, Rust, WebView2 и библиотеки)
echo поставится само, если его ещё нет на этом компьютере.
echo Первый запуск может занять 10-30 минут и скачать несколько гигабайт.
echo.

set "PATH=%PATH%;%USERPROFILE%\.cargo\bin"

rem ---------- 1. Visual Studio Build Tools (нужны Rust для сборки) ----------
call :find_vs
if defined VSOK goto vs_done
echo [1/4] Ставлю Visual Studio Build Tools. Это самая долгая часть, ждите.
echo       Если Windows спросит разрешение, нажмите "Да".
where winget >nul 2>&1
if errorlevel 1 goto vs_manual
winget install --id Microsoft.VisualStudio.2022.BuildTools -e --accept-package-agreements --accept-source-agreements --override "--passive --wait --norestart --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended"
call :find_vs
if defined VSOK goto vs_done
:vs_manual
echo.
echo Не получилось поставить Visual Studio Build Tools автоматически.
echo Скачайте и поставьте вручную: https://visualstudio.microsoft.com/visual-cpp-build-tools/
echo При установке отметьте пункт "Разработка классических приложений на C++".
echo После этого запустите build.cmd ещё раз.
pause
exit /b 1
:vs_done
echo [1/4] Visual Studio Build Tools: есть.

rem ---------- 2. Rust ----------
where cargo >nul 2>&1
if not errorlevel 1 goto rust_done
echo [2/4] Ставлю Rust...
powershell -NoProfile -ExecutionPolicy Bypass -Command "[Net.ServicePointManager]::SecurityProtocol=[Net.SecurityProtocolType]::Tls12; Invoke-WebRequest -UseBasicParsing https://win.rustup.rs/x86_64 -OutFile '%TEMP%\rustup-init.exe'"
if errorlevel 1 goto rust_fail
"%TEMP%\rustup-init.exe" -y --default-toolchain stable --profile minimal
set "PATH=%PATH%;%USERPROFILE%\.cargo\bin"
where cargo >nul 2>&1
if not errorlevel 1 goto rust_done
:rust_fail
echo.
echo Не получилось поставить Rust автоматически (проверьте интернет).
echo Скачайте и запустите rustup-init.exe вручную: https://rustup.rs
echo После этого запустите build.cmd ещё раз.
pause
exit /b 1
:rust_done
echo [2/4] Rust: есть.

rem ---------- 3. WebView2 (нужен самой программе для показа сайтов) ----------
reg query "HKLM\SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}" /v pv >nul 2>&1
if not errorlevel 1 goto wv_done
reg query "HKCU\Software\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}" /v pv >nul 2>&1
if not errorlevel 1 goto wv_done
echo [3/4] Ставлю WebView2 Runtime...
where winget >nul 2>&1
if errorlevel 1 goto wv_skip
winget install --id Microsoft.EdgeWebView2Runtime -e --accept-package-agreements --accept-source-agreements
goto wv_done
:wv_skip
echo WebView2 не найден, а winget недоступен. Если программа не запустится,
echo скачайте WebView2 Runtime: https://developer.microsoft.com/microsoft-edge/webview2/
:wv_done
echo [3/4] WebView2: проверено.

rem ---------- 4. Библиотеки и сборка ----------
echo [4/4] Скачиваю библиотеки и собираю программу. Подробности пишутся в log.txt.
cargo build --release > log.txt 2>&1
if errorlevel 1 (
    echo.
    echo ОШИБКА сборки. Пришлите файл log.txt Клоду.
    pause
    exit /b 1
)
if not exist dist mkdir dist
copy /y target\release\ai-hub.exe "dist\AI Hub.exe" >nul
echo.
echo Готово! Программа лежит в папке dist: "AI Hub.exe"
pause
exit /b 0

:find_vs
set "VSOK="
set "VSW=%ProgramFiles(x86)%\Microsoft Visual Studio\Installer\vswhere.exe"
if not exist "%VSW%" exit /b 0
for /f "usebackq delims=" %%i in (`"%VSW%" -products * -latest -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath`) do set "VSOK=%%i"
exit /b 0
