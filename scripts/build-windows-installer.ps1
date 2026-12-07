$ErrorActionPreference = "Stop"

# Build JumpServer Windows release installer:
#   - dist/installer-windows-latest.zip

$RootDir = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path
$DistDir = Join-Path $RootDir "dist"
$StageDir = Join-Path $DistDir "windows-stage"
$BundleDir = Join-Path $StageDir "JumpServer-Windows-Installer"
$ZipPath = Join-Path $DistDir "installer-windows-latest.zip"

Write-Host "==> [1/2] Building Windows release binaries (jump-server.exe & jump-server-cli.exe)..."
cargo build --manifest-path (Join-Path $RootDir "Cargo.toml") --release -p jump-server -p jump-server-cli

Write-Host "==> [2/2] Packaging installer-windows-latest.zip..."
if (Test-Path $StageDir) { Remove-Item -Recurse -Force $StageDir }
if (Test-Path $ZipPath) { Remove-Item -Force $ZipPath }
New-Item -ItemType Directory -Force -Path $BundleDir | Out-Null

Copy-Item (Join-Path $RootDir "target\release\jump-server.exe") (Join-Path $BundleDir "jump-server.exe")
Copy-Item (Join-Path $RootDir "target\release\jump-server-cli.exe") (Join-Path $BundleDir "jump-server-cli.exe")

$InstallScript = @'
$ErrorActionPreference = "Stop"
$SrcDir = Split-Path -Parent $MyInvocation.MyCommand.Path
$InstallDir = Join-Path $env:LOCALAPPDATA "Programs\JumpServer"

Write-Host "=========================================="
Write-Host "  Installing JumpServer for Windows"
Write-Host "=========================================="

New-Item -ItemType Directory -Force -Path $InstallDir | Out-Null
Copy-Item (Join-Path $SrcDir "jump-server.exe") (Join-Path $InstallDir "jump-server.exe") -Force
Copy-Item (Join-Path $SrcDir "jump-server-cli.exe") (Join-Path $InstallDir "jump-server-cli.exe") -Force

# Add to User PATH if not present
$UserPath = [Environment]::GetEnvironmentVariable("Path", "User")
if (-not $UserPath) { $UserPath = "" }
if ($UserPath -notlike "*$InstallDir*") {
    $NewPath = if ($UserPath.Trim() -eq "") { $InstallDir } else { "$UserPath;$InstallDir" }
    [Environment]::SetEnvironmentVariable("Path", $NewPath, "User")
    Write-Host "-> Added $InstallDir to User PATH"
}

# Create Start Menu & Desktop shortcuts
$WshShell = New-Object -ComObject WScript.Shell
$StartMenuDir = Join-Path $env:APPDATA "Microsoft\Windows\Start Menu\Programs"
foreach ($TargetLink in @(
    (Join-Path $StartMenuDir "JumpServer.lnk"),
    (Join-Path ([Environment]::GetFolderPath("Desktop")) "JumpServer.lnk")
)) {
    $Shortcut = $WshShell.CreateShortcut($TargetLink)
    $Shortcut.TargetPath = Join-Path $InstallDir "jump-server.exe"
    $Shortcut.WorkingDirectory = $InstallDir
    $Shortcut.Description = "JumpServer - SSH Hosts & Port Forwarding Manager"
    $Shortcut.Save()
}

Write-Host "-> Done! Launching JumpServer..."
Start-Process (Join-Path $InstallDir "jump-server.exe")
'@

Set-Content -Path (Join-Path $BundleDir "Install-JumpServer.ps1") -Value $InstallScript -Encoding UTF8

$ReadmeText = @"
JumpServer — Huong dan cai dat tren Windows 10/11
=================================================

Cach 1 (Tu dong - Khuyen nghi):
  Chuot phai vao file "Install-JumpServer.ps1" -> chon "Run with PowerShell".
  (Hoac mo PowerShell tai thu muc nay va chay: powershell -ExecutionPolicy Bypass -File .\Install-JumpServer.ps1)

Cach 2 (Portable - Khong can cai):
  Nhan dup truc tiep vao file "jump-server.exe" de chay ngay.
"@
Set-Content -Path (Join-Path $BundleDir "README-INSTALL.txt") -Value $ReadmeText -Encoding UTF8

Compress-Archive -Path $BundleDir -DestinationPath $ZipPath -Force
Remove-Item -Recurse -Force $StageDir

Write-Host "Build succeeded: $ZipPath"
Get-Item $ZipPath | Select-Object Name, Length
