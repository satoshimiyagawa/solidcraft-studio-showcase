param([string]$ProjectRoot = $PSScriptRoot)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.IO.Compression
Add-Type -AssemblyName System.IO.Compression.FileSystem
$root = (Resolve-Path -LiteralPath $ProjectRoot).Path
$package = Join-Path $root 'studio-showcase'
$manifest = Get-Content -Raw -Encoding UTF8 -LiteralPath (Join-Path $package 'plugin.json') | ConvertFrom-Json
$zip = Join-Path $root "studio-showcase-$($manifest.version).zip"
$temp = "$zip.$([Guid]::NewGuid().ToString('N')).tmp"
$noticeRoot = Join-Path $root 'third-party'
$lockFile = Join-Path $root 'Cargo.lock'
$expected = (Get-Content -Raw -LiteralPath (Join-Path $noticeRoot 'Cargo.lock.sha256')).Trim()
$lockBytes = [Text.Encoding]::UTF8.GetBytes(([IO.File]::ReadAllText($lockFile) -replace "`r`n", "`n"))
$sha = [Security.Cryptography.SHA256]::Create()
try { $actual = [BitConverter]::ToString($sha.ComputeHash($lockBytes)).Replace('-', '') }
finally { $sha.Dispose() }
if ($actual -ne $expected) { throw 'Cargo.lock changed. Refresh the dependency notices before packaging.' }
$files = [ordered]@{
    'plugin.json' = Join-Path $package 'plugin.json'
    'studio-showcase.wasm' = Join-Path $package 'studio-showcase.wasm'
    'LICENSE' = Join-Path $root 'LICENSE'
}
foreach ($notice in (Get-ChildItem -LiteralPath $noticeRoot -Recurse -File | Sort-Object FullName)) {
    $entry = $notice.FullName.Substring($root.Length + 1).Replace('\', '/')
    $files.Add($entry, $notice.FullName)
}
$names = $files.Keys
foreach ($name in $names) {
    $path = $files[$name]
    if (!(Test-Path -LiteralPath $path -PathType Leaf)) { throw "Missing build output: $path. Run build.ps1 first." }
}
try {
    $archive = [IO.Compression.ZipFile]::Open($temp, [IO.Compression.ZipArchiveMode]::Create)
    try {
        foreach ($name in $names) {
            $entryName = 'studio-showcase/' + $name
            [IO.Compression.ZipFileExtensions]::CreateEntryFromFile($archive, $files[$name], $entryName, [IO.Compression.CompressionLevel]::Optimal) | Out-Null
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
            if ($null -eq $entry -or $entry.Length -ne (Get-Item -LiteralPath $files[$name]).Length) { throw "ZIP verification failed: $name" }
        }
    } finally { $check.Dispose() }
    if ([IO.File]::Exists($zip)) {
        $backup = "$temp.bak"
        [IO.File]::Replace($temp, $zip, $backup)
        [IO.File]::Delete($backup)
    } else {
        [IO.File]::Move($temp, $zip)
    }
    Write-Host "Verified $($names.Count) ZIP entries, including the license and third-party notices."
    Write-Host "Install package: $zip"
} finally { if (Test-Path -LiteralPath $temp) { Remove-Item -LiteralPath $temp -Force } }
