@echo off
rem Set up a Windows machine to build and test ScopeCreep (spec #235): installs, with winget, whatever of these is
rem missing, and skips what is there. Run from an administrator prompt, since Visual Studio and CUDA install for every user:
rem   Git, the GitHub CLI, Rust (rustup, MSVC toolchain), Visual Studio 2022 Build Tools with the C++ workload, CMake,
rem   the CUDA toolkit, Python 3 and Inno Setup.
rem Needs an NVIDIA GPU with a current driver (nvidia-smi). Resolve Studio and its settings (GPU processing CUDA,
rem External scripting Local) are set by hand: README, "Set up Resolve".
rem Afterwards, open a new prompt (so PATH and CUDA_PATH are set) and run scripts\build-sender-windows.cmd.
setlocal
cd /d "%~dp0.."
set "W=winget install -e --accept-source-agreements --accept-package-agreements --id"

where git >nul 2>&1 || %W% Git.Git
where gh >nul 2>&1 || %W% GitHub.cli
where rustup >nul 2>&1 || %W% Rustlang.Rustup
where python >nul 2>&1 && python -c "import sys" >nul 2>&1 || %W% Python.Python.3.13
where cmake >nul 2>&1 || if not exist "%ProgramFiles%\CMake\bin\cmake.exe" %W% Kitware.CMake

set "VSWHERE=%ProgramFiles(x86)%\Microsoft Visual Studio\Installer\vswhere.exe"
set "VS="
if exist "%VSWHERE%" for /f "usebackq delims=" %%i in (`"%VSWHERE%" -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath`) do set "VS=%%i"
if not defined VS %W% Microsoft.VisualStudio.2022.BuildTools --override "--add Microsoft.VisualStudio.Workload.VCTools --includeRecommended --passive --wait"

if not defined CUDA_PATH if not exist "%ProgramFiles%\NVIDIA GPU Computing Toolkit\CUDA" %W% Nvidia.CUDA

if not exist "%ProgramFiles(x86)%\Inno Setup 6\ISCC.exe" if not exist "%LOCALAPPDATA%\Programs\Inno Setup 6\ISCC.exe" %W% JRSoftware.InnoSetup

where rustup >nul 2>&1 && rustup default stable-msvc >nul
where cargo >nul 2>&1 && bash scripts/install-licence-tools.sh
where cargo >nul 2>&1 && bash scripts/clean-dev.sh --install
git config core.hooksPath .githooks
git config fetch.prune true
where nvidia-smi >nul 2>&1 || echo No nvidia-smi: install a current NVIDIA driver.
echo.
echo Commits must use your GitHub noreply address (CONTRIBUTING.md):
echo   git config --local user.email ^<id^>+^<user^>@users.noreply.github.com
bash scripts/check-identity.sh --current
