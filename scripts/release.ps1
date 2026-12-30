# Makes a release: raises the version, tests, builds the one file people
# download and signs it for the updater.
#
#   powershell -ExecutionPolicy Bypass -File scripts\release.ps1 -Version 1.0.1 -Notes "What is new"
#   ... the same with -Publish: commits, tags, pushes and puts it on GitHub
#
# Needs the private key made by make-keys.ps1, and for -Publish the GitHub
# CLI (gh), signed in. Installed copies find the release within an hour.
# Publishing always includes both architectures, so every latest download
# link and both update feeds work. Use -Arm64 for local builds of both too.
param(
    [Parameter(Mandatory = $true)][ValidatePattern('^\d+\.\d+\.\d+$')][string]$Version,
    [string]$Notes = '',
    [string]$Keys,
    [string]$Gh = 'gh',
    # ARM64's files too (needs Visual Studio's ARM64 build tools)
    [switch]$Arm64,
    [switch]$Publish
)
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot
if (-not $Keys) { $Keys = Join-Path (Split-Path $root) 'PixelPerch-Keys' }
# The owner's Rust; elsewhere the usual one is used.
if (Test-Path 'E:\Rust\cargo\bin') {
    $env:RUSTUP_HOME = 'E:\Rust\rustup'; $env:CARGO_HOME = 'E:\Rust\cargo'
    $env:Path = "E:\Rust\cargo\bin;$env:Path"
    $env:TEMP = Join-Path $root '.tmp'; $env:TMP = $env:TEMP
}
function Step([string]$what, [scriptblock]$do) {
    Write-Host "== $what"
    & $do
    if ($LASTEXITCODE -ne 0) { throw "$what failed" }
}
# A test feed must never end up in a release.
Remove-Item Env:PIXELPERCH_FEED -ErrorAction SilentlyContinue
Push-Location $root
try {
    if ($Publish) {
        if (git status --porcelain) { throw 'There are changes that are not committed' }
        if (git tag --list "v$Version") { throw "v$Version is there already" }
        Step 'GitHub' { & $Gh auth status }
    }
    # Only the package's own version, the first in the file.
    $toml = [IO.File]::ReadAllText("$root\Cargo.toml")
    $new = ([regex]'(?m)^version = "[^"]*"').Replace($toml, "version = `"$Version`"", 1)
    if ($new -ne $toml) { [IO.File]::WriteAllText("$root\Cargo.toml", $new) }
    # The same notes go on top of CHANGELOG.md, which the app shows in
    # Settings, Data & about, What's new (src\settings\notes.rs).
    $log = Join-Path $root 'CHANGELOG.md'
    $changes = ([IO.File]::ReadAllText($log)) -replace "`r`n", "`n"
    if ($changes -notmatch "(?m)^# $([regex]::Escape($Version)) \(") {
        $words = if ($Notes) { $Notes } else { "PixelPerch $Version" }
        $entry = "# $Version ($(Get-Date -Format 'yyyy-MM-dd'))`n`n$(($words -replace "`r`n", "`n").Trim())`n`n"
        $first = ([regex]'(?m)^# \d').Match($changes)
        if (-not $first.Success) { throw 'CHANGELOG.md has no version in it' }
        [IO.File]::WriteAllText($log, $changes.Insert($first.Index, $entry))
    }
    Step 'Tests' { cargo test --quiet }
    . (Join-Path $PSScriptRoot 'small.ps1')
    Step 'Build' { Build-Small x86_64-pc-windows-msvc }
    # x64's files have the names they always had: installed copies fetch those.
    $kinds = @(@{ Name = 'x64'; End = ''; Exe = 'target\x86_64-pc-windows-msvc\release\pixelperch.exe' })
    if ($Arm64 -or $Publish) {
        Step 'Build for ARM64' { Build-Small aarch64-pc-windows-msvc }
        $kinds += @{ Name = 'arm64'; End = '-arm64'; Exe = 'target\aarch64-pc-windows-msvc\release\pixelperch.exe' }
    }

    $dist = Join-Path $root 'dist'
    New-Item -ItemType Directory -Force $dist | Out-Null
    $files = foreach ($kind in $kinds) {
        $setup = Join-Path $dist "PixelPerch-Setup$($kind.End).exe"
        $offer = Join-Path $dist "update$($kind.End).json"
        Copy-Item $kind.Exe $setup -Force
        & (Join-Path $PSScriptRoot 'sign-update.ps1') -File $setup -Version $Version -Out $offer -Keys $Keys | Out-Null
        # The portable copy (#31): the app in a folder of its own. Its settings
        # stay in a data folder beside it, and updates replace it where it is.
        $zip = Join-Path $dist "PixelPerch-portable-$($kind.Name).zip"
        # Use the same companion files and manifest transformation as local builds.
        python scripts\package-ai.py --arch $kind.Name --exe $setup | Out-Host
        if ($LASTEXITCODE -ne 0) { throw "Could not create $zip" }
        $setup, $zip, $offer
    }
    Write-Host "Ready: $($files -join ', ')"

    if (-not $Publish) { return }
    $text = Join-Path $dist 'notes.md'
    [IO.File]::WriteAllText($text, $(if ($Notes) { $Notes } else { "PixelPerch $Version" }))
    Step 'Release links' { python scripts\check-release-links.py --notes $text --assets @files }
    if (git status --porcelain) {
        Step 'Commit' { git commit -q -m "chore: release $Version" -- Cargo.toml Cargo.lock CHANGELOG.md }
    }
    Step 'Tag' { git tag "v$Version" }
    Step 'Push' { git push origin HEAD "v$Version" }
    # All files at once: "latest" must never have one without the others.
    Step 'Release' { & $Gh release create "v$Version" @files --repo NguyenHuuQuyet-PTIT/PixelPerch --title "PixelPerch AI $Version" --notes-file $text --latest }
} finally { Pop-Location }
