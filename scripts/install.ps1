[CmdletBinding()]
param(
    [switch]$NoOpenSettings,
    [switch]$SkipBuild
)

$ErrorActionPreference = "Stop"

$Root = Split-Path -Parent (Split-Path -Parent $MyInvocation.MyCommand.Path)
$InstallDir = Join-Path $env:LOCALAPPDATA "URIBridge"

Push-Location $Root
try {
    if (-not $SkipBuild) {
        Write-Host "Building URIBridge (release)..."
        cargo build --release
        if ($LASTEXITCODE -ne 0) {
            throw "cargo build --release failed with exit code $LASTEXITCODE"
        }
    }

    $CliSrc = Join-Path $Root "target\release\uribridge.exe"
    $HandlerSrc = Join-Path $Root "target\release\uribridge-handler.exe"

    if (-not (Test-Path $CliSrc) -or -not (Test-Path $HandlerSrc)) {
        throw "Release binaries not found in target\release\. Run without -SkipBuild."
    }

    New-Item -ItemType Directory -Force -Path $InstallDir | Out-Null
    Copy-Item -Force $CliSrc (Join-Path $InstallDir "uribridge.exe")
    Copy-Item -Force $HandlerSrc (Join-Path $InstallDir "uribridge-handler.exe")

    # Add install directory to User PATH if not already present
    $UserPath = [Environment]::GetEnvironmentVariable("Path", "User")
    $PathEntries = @()
    if ($UserPath) {
        $PathEntries = $UserPath -split ";" | Where-Object { $_ -ne "" }
    }
    if ($PathEntries -notcontains $InstallDir) {
        $NewPath = ($PathEntries + $InstallDir) -join ";"
        [Environment]::SetEnvironmentVariable("Path", $NewPath, "User")
        Write-Host "Added $InstallDir to your User PATH (restart your terminal to use 'uribridge')."
    }

    $InstalledCli = Join-Path $InstallDir "uribridge.exe"

    # Initialize default config if missing
    $ConfigPath = Join-Path $env:APPDATA "uribridge\config.json"
    if (-not (Test-Path $ConfigPath)) {
        & $InstalledCli init
    }

    # Register URIBridge as an HTTP/HTTPS handler
    $RegArgs = @("register")
    if ($NoOpenSettings) {
        $RegArgs += "--no-open-settings"
    }
    & $InstalledCli @RegArgs
    if ($LASTEXITCODE -ne 0) {
        throw "uribridge register failed with exit code $LASTEXITCODE"
    }

    Write-Host "Installed URIBridge to $InstallDir"
}
finally {
    Pop-Location
}
