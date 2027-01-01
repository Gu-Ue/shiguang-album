@echo off
setlocal
cd /d "%~dp0" || exit /b 1
py -3.11 -I -c "import tkinter,struct;assert struct.calcsize('P')==8" 2>nul
if not errorlevel 1 (
  py -3.11 -I setup_album.py
  goto end
)
python -I -c "import tkinter,struct,sys;assert sys.version_info[:2]==(3,11) and struct.calcsize('P')==8" 2>nul
if not errorlevel 1 (
  python -I setup_album.py
  goto end
)
echo Please install Python 3.11 x64 with Tk and the Windows launcher, then retry.
echo https://www.python.org/downloads/release/python-3119/
pause
exit /b 1
:end
if errorlevel 1 (
  pause
  exit /b 1
)
