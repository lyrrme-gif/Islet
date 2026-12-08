@echo off
rem Starts Lyrr's-Notch: runs the dev server and opens the page in your browser.
rem Close this window (or press Ctrl+C in it) to stop the server.

rem Go to the folder this file is in (%~dp0 = the folder of this .bat); /d also switches the drive if needed.
cd /d "%~dp0"

rem If the tools were never downloaded (no node_modules folder), download them first.
if not exist node_modules (
  rem Tell the user what is happening, because this can take a minute.
  echo First run: installing the tools with npm install...
  rem Download everything listed in package.json.
  call npm install
  rem If the download failed, stop here so the error stays visible.
  if errorlevel 1 goto fail
)

rem Tell the user the server is starting.
echo Starting Lyrr's-Notch at http://localhost:5173 ...

rem If the first argument is "noopen" (used for testing), start the server without opening the browser.
if /i "%~1"=="noopen" goto noopen

rem Start the Vite server; --open makes it open the page in the default browser by itself.
call npm run dev -- --open
rem The server only returns here when it stops; leave the script.
goto end

rem Label for the "noopen" case.
:noopen
rem Same as above, but without --open.
call npm run dev
rem Leave the script.
goto end

rem Label for the error case.
:fail
rem Say what went wrong.
echo Something failed. Read the messages above.
rem Keep the window open so the messages can be read.
pause
rem Leave with an error code.
exit /b 1

rem Label for the normal end.
:end