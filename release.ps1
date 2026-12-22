# Builds Sigil and publishes it as a GitHub release that running copies can update to.
# Raise `version` in Cargo.toml first. -NoPublish only makes the files in .\dist.
param([string]$Notes = '', [switch]$NoPublish)
$ErrorActionPreference = 'Stop'
Set-Location $PSScriptRoot

$version = [regex]::Match((Get-Content Cargo.toml -Raw), '(?m)^version\s*=\s*"(\d+\.\d+\.\d+)"').Groups[1].Value
$repo = [regex]::Match((Get-Content src\updater.rs -Raw), 'const REPO: &str = "([^"]+)"').Groups[1].Value
if (-not $version -or -not $repo) { throw 'Version or repository not found.' }

cargo build --release
if ($LASTEXITCODE) { throw 'Build failed.' }
$target = (cargo metadata --format-version 1 --no-deps | ConvertFrom-Json).target_directory

New-Item -ItemType Directory -Force dist | Out-Null
$exe = Join-Path $PSScriptRoot 'dist\Sigil.exe'
$json = Join-Path $PSScriptRoot 'dist\latest.json'
Copy-Item (Join-Path $target 'release\Sigil.exe') $exe -Force
$manifest = [ordered]@{
    version = $version
    notes   = $Notes
    size    = (Get-Item $exe).Length
    sha256  = (Get-FileHash $exe -Algorithm SHA256).Hash
} | ConvertTo-Json
[IO.File]::WriteAllText($json, $manifest)   # UTF-8 without BOM
Write-Host "Sigil $version is ready in dist."

if (-not $NoPublish) {
    gh release create "v$version" $exe $json --repo $repo --title "Sigil $version" --notes "$Notes"
    if ($LASTEXITCODE) { throw 'Publishing failed.' }
}
