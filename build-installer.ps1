$ErrorActionPreference = "Stop"

$ProjectRoot = $PSScriptRoot
Push-Location $ProjectRoot
try {
    Write-Host "[1/3] Building release binary: superframe-hub..." -ForegroundColor Cyan
    cargo build --release --bin superframe-hub
    if ($LASTEXITCODE -ne 0) {
        throw "cargo build --release --bin superframe-hub failed with exit code $LASTEXITCODE"
    }

    Write-Host "[2/3] Building standalone installer: SuperFrame-Hub-Setup..." -ForegroundColor Cyan
    cargo build --release --features installer-bundle --bin SuperFrame-Hub-Setup
    if ($LASTEXITCODE -ne 0) {
        throw "cargo build --release --features installer-bundle --bin SuperFrame-Hub-Setup failed with exit code $LASTEXITCODE"
    }

    Write-Host "[3/3] Packaging installer to dist\..." -ForegroundColor Cyan
    $DistDir = Join-Path $ProjectRoot "dist"
    if (-not (Test-Path $DistDir)) {
        New-Item -ItemType Directory -Path $DistDir -Force | Out-Null
    }

    $CargoToml = Get-Content -Path (Join-Path $ProjectRoot "Cargo.toml") -Raw
    if ($CargoToml -match '(?m)^version\s*=\s*"([^"]+)"') {
        $Version = $Matches[1]
    } else {
        throw "Could not parse version from Cargo.toml"
    }

    $SourceExe = Join-Path $ProjectRoot "target\release\SuperFrame-Hub-Setup.exe"
    $DestExe = Join-Path $DistDir "SuperFrame-Hub-Setup-$Version.exe"
    Copy-Item -Path $SourceExe -Destination $DestExe -Force

    $Item = Get-Item -Path $DestExe
    $SizeMB = [math]::Round($Item.Length / 1MB, 2)
    $Hash = (Get-FileHash -Algorithm SHA256 -Path $DestExe).Hash.ToLower()
    Write-Host ""
    Write-Host "Build complete:" -ForegroundColor Green
    Write-Host "  Output: $DestExe"
    Write-Host "  Size:   $($Item.Length) bytes ($SizeMB MB)"
    Write-Host "  SHA256: $Hash"
}
finally {
    Pop-Location
}
