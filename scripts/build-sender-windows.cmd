@echo off
rem Build and test the Sender on Windows (ADR 0050), from any prompt: finds Visual Studio's x64 tools (any edition, with
rem the C++ workload), the CUDA toolkit (CUDA_PATH, set by its installer) and CMake (on PATH, else Visual Studio's).
rem   scripts\build-sender-windows.cmd [OpenFX include folder]
rem The OpenFX folder defaults to Resolve's (sender/CMakeLists.txt). Runs the fake-host and guest tests on the GPU and
rem the links-only-system-libraries test, then lists the plugin's DLL imports (KERNEL32.dll only is right).
rem Install afterwards from an admin prompt: cmake --install sender\build\cmake --config Release
setlocal
cd /d "%~dp0.."

set "VSWHERE=%ProgramFiles(x86)%\Microsoft Visual Studio\Installer\vswhere.exe"
if not exist "%VSWHERE%" (echo Visual Studio not found: install Visual Studio 2022 or its Build Tools with the C++ workload & exit /b 1)
for /f "usebackq delims=" %%i in (`"%VSWHERE%" -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath`) do set "VS=%%i"
if not defined VS (echo Visual Studio has no C++ x64 tools: add the "Desktop development with C++" workload & exit /b 1)
call "%VS%\VC\Auxiliary\Build\vcvars64.bat" >nul || exit /b 1

rem A prompt opened before the CUDA installer ran has no CUDA_PATH: take the newest toolkit in its default folder.
if not defined CUDA_PATH for /f "delims=" %%v in ('dir /b /ad /on "%ProgramFiles%\NVIDIA GPU Computing Toolkit\CUDA\v*" 2^>nul') do set "CUDA_PATH=%ProgramFiles%\NVIDIA GPU Computing Toolkit\CUDA\%%v"
if not defined CUDA_PATH (echo No CUDA toolkit found: install it, see scripts\setup-dev-windows.cmd & exit /b 1)
set "PATH=%CUDA_PATH%\bin;%PATH%"
where cmake >nul 2>&1 || set "PATH=%ProgramFiles%\CMake\bin;%PATH%"

set "OFX="
if not "%~1"=="" set "OFX=-DOFX_SDK=%~1"
cmake -S sender -B sender\build\cmake %OFX% || exit /b 1
cmake --build sender\build\cmake --config Release || exit /b 1
ctest --test-dir sender\build\cmake -C Release --output-on-failure || exit /b 1
dumpbin /nologo /dependents sender\build\scopecreep_sender.ofx.bundle\Contents\Win64\scopecreep_sender.ofx
