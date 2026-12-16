# Builds the installer for a release, signed for the updater, and writes the
# latest.json that goes into the GitHub release next to it.
#
# The signing key is not in the repository. This looks for it in a folder of
# your own, as two files: updater.key and updater.key.password.
#
#   powershell -ExecutionPolicy Bypass -File scripts\release.ps1
#   powershell -ExecutionPolicy Bypass -File scripts\release.ps1 -KeyFolder D:\keys\glint

param(
    [string]$KeyFolder = (Join-Path $env:USERPROFILE '.glint-release'),
    [string]$Notes = ''
)

$ErrorActionPreference = 'Stop'

$root = Split-Path $PSScriptRoot -Parent
$version = (Get-Content (Join-Path $root 'src-tauri\tauri.conf.json') -Raw | ConvertFrom-Json).version
$key = Join-Path $KeyFolder 'updater.key'
$password = Join-Path $KeyFolder 'updater.key.password'
if (-not (Test-Path $key) -or -not (Test-Path $password)) {
    throw "No signing key in $KeyFolder. Without it the updater will not accept the build."
}

$env:TAURI_SIGNING_PRIVATE_KEY = (Get-Content $key -Raw).Trim()
$env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD = (Get-Content $password -Raw).Trim()
Push-Location $root
try {
    npx tauri build --config src-tauri/tauri.release.conf.json
    if ($LASTEXITCODE -ne 0) { throw 'The build failed.' }
}
finally {
    Pop-Location
    Remove-Item Env:TAURI_SIGNING_PRIVATE_KEY, Env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD -ErrorAction SilentlyContinue
}

$bundle = Join-Path $root 'src-tauri\target\release\bundle\nsis'
$setup = "Glint_${version}_x64-setup.exe"
$signature = Join-Path $bundle "$setup.sig"
if (-not (Test-Path $signature)) { throw "The build left no signature at $signature." }

$latest = [ordered]@{
    version   = $version
    notes     = $Notes
    pub_date  = (Get-Date).ToUniversalTime().ToString('yyyy-MM-ddTHH:mm:ssZ')
    platforms = [ordered]@{
        'windows-x86_64' = [ordered]@{
            signature = (Get-Content $signature -Raw).Trim()
            url       = "https://github.com/FlinnZee/glint/releases/download/v$version/$setup"
        }
    }
}
# not Set-Content: Windows PowerShell would put a byte order mark in front
[IO.File]::WriteAllText((Join-Path $bundle 'latest.json'), ($latest | ConvertTo-Json -Depth 5))

$hash = (Get-FileHash (Join-Path $bundle $setup) -Algorithm SHA256).Hash.ToLower()
Write-Host ''
Write-Host "Glint $version"
Write-Host "  $bundle"
Write-Host "    $setup"
Write-Host "    $setup.sig"
Write-Host '    latest.json'
Write-Host "  SHA-256  $hash"
