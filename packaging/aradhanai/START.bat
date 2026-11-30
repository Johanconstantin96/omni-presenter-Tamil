@echo off
rem Thuthi Presenter portable: startet das Programm immer aus diesem Ordner,
rem damit Datenbank (omni-presenter.db) und Medien hier bleiben.
cd /d "%~dp0"
start "" "%~dp0omni-presenter.exe"
