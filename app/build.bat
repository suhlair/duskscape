@echo off
rem Rebuilds duskscape.exe from src\main.rs. Close duskscape. first (power button > Close duskscape.), then double-click this.
set "TC=%USERPROFILE%\.rustup\toolchains\stable-x86_64-pc-windows-gnu\lib\rustlib\x86_64-pc-windows-gnu\bin"
set "PATH=%USERPROFILE%\.cargo\bin;%PATH%"
rem Rust's light install has no working dlltool; llvm-dlltool.exe is a copy of its llvm-ar.exe, which does the same job.
if not exist "%TC%\llvm-dlltool.exe" copy "%TC%\llvm-ar.exe" "%TC%\llvm-dlltool.exe" >nul
rem It must also be linked with Rust's own linker (rust-lld); the default one makes an app that crashes on start.
rem (--remap-path-prefix: your Windows user name stays out of the program)
set "RUSTFLAGS=-C dlltool=%TC%\llvm-dlltool.exe -C linker-flavor=ld.lld -C linker=%TC%\rust-lld.exe -C link-self-contained=yes --remap-path-prefix=%USERPROFILE%=~"
cd /d "%~dp0"
cargo build --release || (pause & exit /b 1)
if not exist "..\bin" mkdir "..\bin"
copy /y "target\release\duskscape.exe" "..\bin\duskscape.exe" || (echo Not copied. Close duskscape. first, then try again. & pause & exit /b 1)
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0stamp-icon.ps1" -Exe "..\bin\duskscape.exe" -Ico "..\assets\duskscape.ico" || (pause & exit /b 1)
echo Done.
pause
