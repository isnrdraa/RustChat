$ErrorActionPreference = "Stop"

$ScriptDir = Split-Path -Parent $MyInvocation.MyCommand.Path
$RootDir = (Resolve-Path (Join-Path $ScriptDir "..\..")).Path
Push-Location $RootDir

try {
    $CargoToml = Get-Content (Join-Path $RootDir "Cargo.toml")
    $VersionLine = $CargoToml | Where-Object { $_ -match '^version\s*=\s*"([^"]+)"' } | Select-Object -First 1
    if (-not $VersionLine -or $VersionLine -notmatch '"([^"]+)"') {
        throw "Could not parse version from Cargo.toml"
    }
    $Version = $Matches[1]

    Write-Host "Building release binary for RustChat $Version..."
    cargo build --release
    if ($LASTEXITCODE -ne 0) {
        throw "cargo build --release failed with exit code $LASTEXITCODE"
    }

    $MakensisCmd = Get-Command makensis -ErrorAction SilentlyContinue
    if ($MakensisCmd) {
        $Makensis = $MakensisCmd.Source
    } elseif (Test-Path "C:\Program Files (x86)\NSIS\makensis.exe") {
        $Makensis = "C:\Program Files (x86)\NSIS\makensis.exe"
    } elseif (Test-Path "C:\Program Files\NSIS\makensis.exe") {
        $Makensis = "C:\Program Files\NSIS\makensis.exe"
    } else {
        throw "makensis.exe not found. Install NSIS or ensure makensis is on PATH."
    }

    $OutFile = Join-Path $RootDir "target\rustchat_${Version}_x64-setup.exe"
    Write-Host "Building NSIS installer: $OutFile"
    & $Makensis "/DVERSION=$Version" "/DOUTFILE=$OutFile" (Join-Path $ScriptDir "installer.nsi")
    if ($LASTEXITCODE -ne 0) {
        throw "makensis failed with exit code $LASTEXITCODE"
    }

    Write-Host "Created installer: $OutFile"
}
finally {
    Pop-Location
}
