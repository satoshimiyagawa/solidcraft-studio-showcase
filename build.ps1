param(
    [string]$SolidCraftSource = '',
    [ValidateSet('en', 'ja', 'zh-CN')][string]$UiLanguage = 'en'
)
$ErrorActionPreference = 'Stop'
function Check-Native([string]$step) { if ($LASTEXITCODE -ne 0) { throw "$step failed ($LASTEXITCODE)" } }
$root = $PSScriptRoot
foreach ($tool in @('cargo','rustup','wasm-tools','solidcraft-cli')) { Get-Command $tool -ErrorAction Stop | Out-Null }
$version = (& solidcraft-cli --version | Out-String).Trim(); Check-Native 'CLI version'
if ($version -notmatch '\b0\.55\.0\b') { throw "Use SolidCraft CLI 0.55.0, found $version" }
$witDir = Join-Path $root 'wit'; New-Item -ItemType Directory -Force -Path $witDir | Out-Null
if ($SolidCraftSource) {
    $source = Get-Content -Raw -LiteralPath (Join-Path $SolidCraftSource 'crates/craft-plugin/wit/plugin.wit')
} else {
    $source = (Invoke-WebRequest -UseBasicParsing -Uri 'https://raw.githubusercontent.com/tangency-labs/solidcraft/v0.55.0/crates/craft-plugin/wit/plugin.wit').Content
}
$pkg = [regex]::Match($source, '(?m)^package craft:plugin@0\.2\.0;')
if (!$pkg.Success) { throw 'WIT package mismatch' }
$interfaces = foreach ($name in @('types','commands','log','control','files','clock','entry')) {
    $m = [regex]::Match($source, '(?ms)^interface ' + [regex]::Escape($name) + ' \{.*?^\}')
    if (!$m.Success) { throw "Missing WIT interface $name" }; $m.Value
}
# Additive official host-budget interface; pinned to the same SDK version.
$hostWitDir = Join-Path $witDir 'deps/host'
New-Item -ItemType Directory -Force -Path $hostWitDir | Out-Null
if ($SolidCraftSource) {
    $hostWit = Get-Content -Raw -LiteralPath (Join-Path $SolidCraftSource 'crates/craft-plugin/wit-host/plugin.wit')
} else {
    $hostWit = (Invoke-WebRequest -UseBasicParsing -Uri 'https://raw.githubusercontent.com/tangency-labs/solidcraft/v0.55.0/crates/craft-plugin/wit-host/plugin.wit').Content
}
if ($hostWit -notmatch '(?m)^package craft:host@0\.1\.0;') { throw 'Host WIT package mismatch' }
[IO.File]::WriteAllText((Join-Path $hostWitDir 'plugin.wit'), $hostWit, (New-Object System.Text.UTF8Encoding($false)))
$world = @'
world command-plugin {
    import commands;
    import log;
    import control;
    import files;
    import clock;
    import craft:host/limits@0.1.0;
    export entry;
}
'@
$wit = ((@($pkg.Value) + @($interfaces) + @($world)) -join "`n`n") -replace '(?<=\bseries)-(?=[1-8]\b)', ''
[IO.File]::WriteAllText((Join-Path $witDir 'plugin.wit'), $wit, (New-Object System.Text.UTF8Encoding($false)))
$packageParent = if ($UiLanguage -eq 'en') { $root } else { Join-Path $root "localized/$UiLanguage" }
$package = Join-Path $packageParent 'studio-showcase'
if ($UiLanguage -ne 'en') {
    New-Item -ItemType Directory -Force -Path $package | Out-Null
    $manifest = Get-Content -Raw -Encoding UTF8 -LiteralPath (Join-Path $root 'studio-showcase/plugin.json') | ConvertFrom-Json
    $catalog = Get-Content -Raw -Encoding UTF8 -LiteralPath (Join-Path $root 'locales/manifest.json') | ConvertFrom-Json
    function Translate-ManifestNode($node) {
        if ($node -is [PSCustomObject]) {
            foreach ($property in $node.PSObject.Properties) {
                if ($property.Name -in @('title', 'description') -and $property.Value -is [string]) {
                    $translation = $catalog.PSObject.Properties[$property.Value]
                    if ($null -eq $translation -or [string]::IsNullOrWhiteSpace($translation.Value.$UiLanguage)) {
                        throw "Missing $UiLanguage translation: $($property.Value)"
                    }
                    $property.Value = $translation.Value.$UiLanguage
                } else {
                    Translate-ManifestNode $property.Value
                }
            }
        } elseif ($node -is [array]) {
            foreach ($item in $node) { Translate-ManifestNode $item }
        }
    }
    Translate-ManifestNode $manifest
    [IO.File]::WriteAllText((Join-Path $package 'plugin.json'), ($manifest | ConvertTo-Json -Depth 100 -Compress), (New-Object System.Text.UTF8Encoding($false)))
}
$previousLanguage = $env:STUDIO_SHOWCASE_UI_LANGUAGE
Push-Location $root
try {
    $env:STUDIO_SHOWCASE_UI_LANGUAGE = $UiLanguage
    & rustup target add wasm32-unknown-unknown; Check-Native 'rustup target add'
    if (!(Test-Path 'Cargo.lock')) { & cargo generate-lockfile; Check-Native 'cargo generate-lockfile' }
    & cargo build --locked --release --target wasm32-unknown-unknown; Check-Native 'cargo build'
    $core = 'target/wasm32-unknown-unknown/release/solidcraft_studio_showcase.wasm'
    # Match the official SDK world; wit-bindgen has already embedded component metadata.
    $component = Join-Path $package 'studio-showcase.wasm'
    & wasm-tools component new $core -o $component; Check-Native 'component new'
    & wasm-tools validate $component; Check-Native 'validate'
    & solidcraft-cli --plugin-limits 'plugin-limits.json' plugin check $package --json; Check-Native 'plugin check'
    & (Join-Path $root 'repack.ps1') -ProjectRoot $packageParent
} finally {
    $env:STUDIO_SHOWCASE_UI_LANGUAGE = $previousLanguage
    Pop-Location
}
