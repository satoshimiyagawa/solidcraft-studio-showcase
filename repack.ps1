param([string]$ProjectRoot = $PSScriptRoot)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.IO.Compression
Add-Type -AssemblyName System.IO.Compression.FileSystem
$root = (Resolve-Path -LiteralPath $ProjectRoot).Path
$package = Join-Path $root 'studio-showcase'
$manifest = Get-Content -Raw -Encoding UTF8 -LiteralPath (Join-Path $package 'plugin.json') | ConvertFrom-Json
$zip = Join-Path $root "studio-showcase-$($manifest.version).zip"
$temp = "$zip.$([Guid]::NewGuid().ToString('N')).tmp"
$names = @('plugin.json','studio-showcase.wasm')
foreach ($name in $names) {
    $path = Join-Path $package $name
    if (!(Test-Path -LiteralPath $path -PathType Leaf)) { throw "Missing build output: $path. Run build.ps1 first." }
}
try {
    $archive = [IO.Compression.ZipFile]::Open($temp, [IO.Compression.ZipArchiveMode]::Create)
    try {
        foreach ($name in $names) {
            $entryName = 'studio-showcase/' + $name
            [IO.Compression.ZipFileExtensions]::CreateEntryFromFile($archive, (Join-Path $package $name), $entryName, [IO.Compression.CompressionLevel]::Optimal) | Out-Null
        }
    } finally { $archive.Dispose() }
    $check = [IO.Compression.ZipFile]::OpenRead($temp)
    try {
        if ($check.Entries.Count -ne $names.Count) { throw 'Unexpected ZIP entry count.' }
        foreach ($entry in $check.Entries) {
            if ($entry.FullName.Contains('\')) { throw "Unsafe ZIP entry: $($entry.FullName)" }
        }
        foreach ($name in $names) {
            $entry = $check.GetEntry('studio-showcase/' + $name)
            if ($null -eq $entry -or $entry.Length -ne (Get-Item -LiteralPath (Join-Path $package $name)).Length) { throw "ZIP verification failed: $name" }
        }
    } finally { $check.Dispose() }
    if ([IO.File]::Exists($zip)) {
        $backup = "$temp.bak"
        [IO.File]::Replace($temp, $zip, $backup)
        [IO.File]::Delete($backup)
    } else {
        [IO.File]::Move($temp, $zip)
    }
    Write-Host 'Verified ZIP entries:'
    foreach ($name in $names) { Write-Host "  studio-showcase/$name" }
    Write-Host "Install package: $zip"
} finally { if (Test-Path -LiteralPath $temp) { Remove-Item -LiteralPath $temp -Force } }
