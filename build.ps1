param([string]$SolidCraftSource = '')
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
$package = Join-Path $root 'studio-showcase'
Push-Location $root
try {
    & rustup target add wasm32-unknown-unknown; Check-Native 'rustup target add'
    $metadata = & cargo metadata --no-deps --locked --format-version 1; Check-Native 'cargo metadata'
    $manifest = Get-Content -Raw -Encoding UTF8 'studio-showcase/plugin.json' | ConvertFrom-Json
    $workshop = Get-Content -Raw -Encoding UTF8 'solidcraft-workshop.json' | ConvertFrom-Json
    $version = ($metadata | ConvertFrom-Json).packages[0].version
    $zip = "studio-showcase-$version.zip"
    $workshopPackages = @($workshop.files | Where-Object { $_.role -eq 'package' })
    if ($manifest.version -ne $version -or $workshop.version -ne $version -or $workshopPackages.Count -ne 1 -or $workshopPackages[0].asset -ne $zip) {
        throw 'Cargo, plugin manifest, Workshop version and package asset must agree.'
    }
    & cargo build --locked --release --target wasm32-unknown-unknown; Check-Native 'cargo build'
    $core = 'target/wasm32-unknown-unknown/release/solidcraft_studio_showcase.wasm'
    # Match the official SDK world; wit-bindgen has already embedded component metadata.
    $component = Join-Path $package 'studio-showcase.wasm'
    & wasm-tools component new $core -o $component; Check-Native 'component new'
    & wasm-tools validate $component; Check-Native 'validate'
    & (Join-Path $root 'repack.ps1') -ProjectRoot $root
    & solidcraft-cli --plugin-limits 'plugin-limits.json' plugin check $zip --json; Check-Native 'plugin check'
    $hash = (Get-FileHash -LiteralPath $zip -Algorithm SHA256).Hash.ToLowerInvariant()
    $rustTool = & rustc --version; Check-Native 'rustc version'
    $wasmTool = & wasm-tools --version; Check-Native 'wasm-tools version'
    $cliTool = & solidcraft-cli --version; Check-Native 'CLI version'
    @($rustTool, $wasmTool, $cliTool, "SHA-256  $hash  $zip") | Set-Content -Encoding ASCII 'release-receipt.txt'
    Write-Host "SHA-256: $hash"
} finally {
    Pop-Location
}
