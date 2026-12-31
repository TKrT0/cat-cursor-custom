# Build Cat Cursor for Windows (x64) + Portable ZIP + Inno Setup Installer
$ErrorActionPreference = "Stop"

$Root = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
Set-Location $Root

# Auto-locate Windows SDK fxc.exe for GPUI DirectX 11 shader compilation (Windows 10 & 11)
if (-not $env:GPUI_FXC_PATH) {
    $Fxc = Get-ChildItem "C:\Program Files (x86)\Windows Kits\10\bin\*\x64\fxc.exe" -ErrorAction SilentlyContinue |
        Sort-Object FullName -Descending |
        Select-Object -First 1 -ExpandProperty FullName
    if ($Fxc) {
        $env:GPUI_FXC_PATH = $Fxc
        Write-Host "==> Using Windows SDK fxc.exe: $Fxc"
    }
}

Write-Host "==> 1/3 Running catcursor-core unit tests..."
cargo test --release -p catcursor-core

Write-Host "==> 2/4 Building Cat Cursor GPUI Studio & Native Win32 Overlay (release)..."
cargo build --release --workspace

Write-Host "==> 3/4 Building standalone GPUI Setup executable (cat-cursor-setup.exe)..."
cargo build --release --manifest-path "$Root\crates\catcursor-installer\Cargo.toml"

New-Item -ItemType Directory -Force -Path "$Root\dist" | Out-Null

$SetupExe = "$Root\crates\catcursor-installer\target\release\cat-cursor-setup.exe"
if (Test-Path $SetupExe) {
    Copy-Item $SetupExe "$Root\dist\CatCursor-QuickSetup-x64.exe"
}

Write-Host "==> 4/4 Creating Portable ZIP..."
$PortableDir = "$Root\dist\CatCursor-Portable-win-x64"
Remove-Item -Recurse -Force -ErrorAction SilentlyContinue $PortableDir
New-Item -ItemType Directory -Force -Path $PortableDir | Out-Null
Copy-Item "$Root\target\release\cat-cursor.exe" "$PortableDir\cat-cursor.exe"
Copy-Item "$Root\packaging\windows\cat-cursor.ico" "$PortableDir\cat-cursor.ico"
Copy-Item "$Root\LICENSE" "$PortableDir\LICENSE"
Compress-Archive -Force -Path "$PortableDir\*" -DestinationPath "$Root\dist\CatCursor-Portable-win-x64.zip"

$Iscc = Get-Command iscc -ErrorAction SilentlyContinue
if (-not $Iscc) {
    $Candidates = @(
        "C:\Program Files (x86)\Inno Setup 6\ISCC.exe",
        "$env:LOCALAPPDATA\Programs\Inno Setup 6\ISCC.exe"
    )
    foreach ($Candidate in $Candidates) {
        if (Test-Path $Candidate) { $Iscc = $Candidate; break }
    }
}

if ($Iscc) {
    Write-Host "==> Building Inno Setup installer..."
    & $Iscc "$Root\packaging\windows\cat-cursor.iss"
    Write-Host "Installer built in $Root\dist\"
} else {
    Write-Host "Inno Setup (iscc) not found — Portable ZIP created at $Root\dist\CatCursor-Portable-win-x64.zip"
    Write-Host "Install Inno Setup 6 (winget install JRSoftware.InnoSetup) to compile CatCursor-Setup-x64.exe."
}
