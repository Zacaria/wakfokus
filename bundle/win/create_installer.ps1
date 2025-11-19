param(
    [string]$OutputDir = "dist\windows"
)

$ErrorActionPreference = "Stop"

$InstallerDir = Join-Path $OutputDir "WakFocus"
Remove-Item -Recurse -Force $InstallerDir -ErrorAction SilentlyContinue
New-Item -ItemType Directory -Path $InstallerDir | Out-Null

Copy-Item -Path "..\target\release\wakfocus-desktop.exe" -Destination $InstallerDir
Copy-Item -Recurse -Path "..\assets" -Destination $InstallerDir

"Installer staged at $InstallerDir" | Write-Host
