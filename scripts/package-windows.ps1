# OsaMusiz Windows Packaging Script
# Packages OsaMusiz-Setup.exe, OsaMusiz-Portable.zip, and OsaMusiz-Source.zip into dist-release/

$ErrorActionPreference = "Stop"
$Root = Split-Path -Parent $PSScriptRoot
$OutDir = Join-Path $Root "dist-release"
New-Item -ItemType Directory -Force -Path $OutDir | Out-Null

# 1. Copy NSIS Installer as OsaMusiz-Setup.exe
$NsisDir = Join-Path $Root "desktop\src-tauri\target\release\bundle\nsis"
$SetupExe = Get-ChildItem -Path $NsisDir -Filter "*-setup.exe" -ErrorAction SilentlyContinue | Select-Object -First 1
if ($SetupExe) {
    Copy-Item -Path $SetupExe.FullName -Destination (Join-Path $OutDir "OsaMusiz-Setup.exe") -Force
    Write-Host "Created dist-release\OsaMusiz-Setup.exe"
} else {
    Write-Warning "NSIS installer not found in $NsisDir. Run 'npx tauri build --bundles nsis' first."
}

# 2. Create OsaMusiz-Portable.zip
$MainExe = Join-Path $Root "desktop\src-tauri\target\release\osamusiz.exe"
if (Test-Path $MainExe) {
    $PortableStage = Join-Path $OutDir "portable-stage"
    if (Test-Path $PortableStage) { Remove-Item $PortableStage -Recurse -Force }
    New-Item -ItemType Directory -Force -Path $PortableStage | Out-Null
    Copy-Item -Path $MainExe -Destination (Join-Path $PortableStage "OsaMusiz.exe") -Force
    Copy-Item -Path (Join-Path $Root "README.md") -Destination $PortableStage -Force
    $PortableZip = Join-Path $OutDir "OsaMusiz-Portable.zip"
    if (Test-Path $PortableZip) { Remove-Item $PortableZip -Force }
    Compress-Archive -Path "$PortableStage\*" -DestinationPath $PortableZip -CompressionLevel Optimal
    Remove-Item $PortableStage -Recurse -Force
    Write-Host "Created dist-release\OsaMusiz-Portable.zip"
} else {
    Write-Warning "Release executable not found at $MainExe."
}

# 3. Create OsaMusiz-Source.zip (excluding node_modules, target, dist, dist-release)
$SourceStage = Join-Path $OutDir "source-stage"
if (Test-Path $SourceStage) { Remove-Item $SourceStage -Recurse -Force }
New-Item -ItemType Directory -Force -Path $SourceStage | Out-Null

$ItemsToCopy = @(
    "logo.png",
    "logowithtext.png",
    "README.md",
    "PERFORMANCE_REPORT.md",
    ".github",
    "docs",
    "scripts"
)
foreach ($item in $ItemsToCopy) {
    $src = Join-Path $Root $item
    if (Test-Path $src) {
        Copy-Item -Path $src -Destination (Join-Path $SourceStage $item) -Recurse -Force
    }
}

# Copy desktop without node_modules/dist/target
$DesktopDst = Join-Path $SourceStage "desktop"
New-Item -ItemType Directory -Force -Path $DesktopDst | Out-Null
Get-ChildItem -Path (Join-Path $Root "desktop") -Exclude "node_modules","dist" | ForEach-Object {
    if ($_.Name -eq "src-tauri") {
        $TauriDst = Join-Path $DesktopDst "src-tauri"
        New-Item -ItemType Directory -Force -Path $TauriDst | Out-Null
        Get-ChildItem -Path $_.FullName -Exclude "target","gen" | ForEach-Object {
            Copy-Item -Path $_.FullName -Destination (Join-Path $TauriDst $_.Name) -Recurse -Force
        }
    } else {
        Copy-Item -Path $_.FullName -Destination (Join-Path $DesktopDst $_.Name) -Recurse -Force
    }
}

# Copy server without target/.env
$ServerDst = Join-Path $SourceStage "server"
New-Item -ItemType Directory -Force -Path $ServerDst | Out-Null
Get-ChildItem -Path (Join-Path $Root "server") -Exclude "target",".env" | ForEach-Object {
    Copy-Item -Path $_.FullName -Destination (Join-Path $ServerDst $_.Name) -Recurse -Force
}

$SourceZip = Join-Path $OutDir "OsaMusiz-Source.zip"
if (Test-Path $SourceZip) { Remove-Item $SourceZip -Force }
Compress-Archive -Path "$SourceStage\*" -DestinationPath $SourceZip -CompressionLevel Optimal
Remove-Item $SourceStage -Recurse -Force
Write-Host "Created dist-release\OsaMusiz-Source.zip"
