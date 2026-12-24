@echo off
rem Double-cliquez ce fichier pour ouvrir le moniteur systeme RustyTask.
chcp 65001 >nul
"%~dp0rustytask.exe" monitor %*
echo.
echo Appuyez sur une touche pour fermer...
pause >nul
