@echo off
chcp 65001 >nul
cd /d "%~dp0"
where node >nul 2>nul || (echo Node.js est introuvable. Installe la version LTS depuis https://nodejs.org puis relance. & pause & exit /b 1)
node outils\carte.mjs --publier %*
pause
