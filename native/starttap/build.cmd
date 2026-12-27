@echo off
rem builds the test DLL and the loader into the "out" folder
call "C:\Program Files\Microsoft Visual Studio\18\Community\VC\Auxiliary\Build\vcvars64.bat" >nul
rem go to the folder this file is in
cd /d "%~dp0"
rem make the output folder if missing
if not exist out mkdir out
rem the DLL (/MT = needs no extra runtime files)
cl /nologo /std:c++20 /EHsc /MT /O2 /W3 /LD tap.cpp /Fo:out\ /Fe:out\islet_start_tap.dll /link ole32.lib oleaut32.lib runtimeobject.lib windowsapp.lib user32.lib dxguid.lib d2d1.lib
if errorlevel 1 exit /b 1
rem the small loader program
cl /nologo /std:c++20 /EHsc /MT /O2 /W3 inject.cpp /Fo:out\ /Fe:out\inject.exe /link user32.lib dxguid.lib d2d1.lib
rem report a failed build
exit /b %errorlevel%
