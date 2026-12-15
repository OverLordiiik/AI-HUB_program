@echo off
chcp 65001 >nul
cd /d "%~dp0"
echo Сборка AI Hub... (первый раз может занять несколько минут)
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
