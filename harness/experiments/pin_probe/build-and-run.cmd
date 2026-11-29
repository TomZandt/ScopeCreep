@echo off
rem Does CUDA pin a view of a paging-file-backed named mapping, the Feed's memory on Windows (ADR 0043, #249)?
rem   harness\experiments\pin_probe\build-and-run.cmd
rem Builds pin_probe.cu with nvcc into target\pin-probe (git-ignored) and runs it: cudaHostRegister at 4 MB and at a 3-slot UHD float ring, an
rem async GPU-to-host copy into the pinned view (its speed shows the memory really is pinned), and a second view of the
rem same mapping that must see the bytes. Ends with RESULT: PASS or FAIL. Result on the reference machine:
rem docs/findings/ (the Windows UHD 50 findings).
setlocal
set "VSWHERE=%ProgramFiles(x86)%\Microsoft Visual Studio\Installer\vswhere.exe"
for /f "usebackq delims=" %%i in (`"%VSWHERE%" -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath`) do set "VS=%%i"
if not defined VS (echo Visual Studio with the C++ workload not found: scripts\setup-dev-windows.cmd & exit /b 1)
call "%VS%\VC\Auxiliary\Build\vcvars64.bat" >nul || exit /b 1
if not defined CUDA_PATH for /f "delims=" %%v in ('dir /b /ad /on "%ProgramFiles%\NVIDIA GPU Computing Toolkit\CUDA\v*" 2^>nul') do set "CUDA_PATH=%ProgramFiles%\NVIDIA GPU Computing Toolkit\CUDA\%%v"
if not defined CUDA_PATH (echo No CUDA toolkit found: scripts\setup-dev-windows.cmd & exit /b 1)
set "OUT=%~dp0..\..\..\target\pin-probe"
if not exist "%OUT%" mkdir "%OUT%"
"%CUDA_PATH%\bin\nvcc.exe" -O2 -cudart static "%~dp0pin_probe.cu" -o "%OUT%\pin_probe.exe" || exit /b 1
"%OUT%\pin_probe.exe"
