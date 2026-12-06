@echo off
rem Thuthi Presenter: Silvester-Countdown testen. "Mitternacht" ist 2 Minuten nach dem Start.
rem Danach die App normal ueber START.bat oder omni-presenter.exe starten.
cd /d "%~dp0"
set THUTHI_SILVESTER_TEST=120
start "" "%~dp0omni-presenter.exe"
