# .\connect-claude.ps1 -Exe C:\Apps\PixelPerch\pixelperch.exe
# Add -PowerShell when Claude Code uses PowerShell instead of Git Bash.
# Add -WhatIf to preview. Use -Disconnect with the same executable path to undo.
[CmdletBinding(SupportsShouldProcess)]
param(
    [Parameter(Mandatory)][string]$Exe,
    [switch]$PowerShell,
    [switch]$Disconnect
)
$ErrorActionPreference = 'Stop'

# PowerShell also treats curly double quotes as string delimiters. Refuse
# those and expansions. Nothing in settings.json is ever run by this script.
if ($Exe -notmatch '\A[A-Za-z]:[\\/][^:\x00-\x1f"$\x60\u201c-\u201e]*\z' -or
    [IO.Path]::GetFileName($Exe) -ine 'pixelperch.exe') {
    throw 'Use a full local path to pixelperch.exe without quotes, dollar signs or backticks.'
}
$Exe = [IO.Path]::GetFullPath($Exe)
if (-not $Disconnect -and -not [IO.File]::Exists($Exe)) { throw 'Cannot find pixelperch.exe.' }
$command = '"' + $Exe.Replace('\', '/') + '" --claude-quota'

$folder = if ($env:CLAUDE_CONFIG_DIR) {
    $env:CLAUDE_CONFIG_DIR
} else {
    [IO.Path]::Combine($env:USERPROFILE, '.claude')
}
if ($folder -notmatch '\A[A-Za-z]:[\\/][^:]*\z') { throw 'Claude settings need an absolute local directory.' }
$folder = [IO.Path]::GetFullPath($folder)
$file = [IO.Path]::Combine($folder, 'settings.json')
$utf8 = [Text.UTF8Encoding]::new($false, $true)

function Read-ClaudeSettings([string]$Text) {
    try {
        if ($Text -match '\A\s*\{') {
            $settings = ConvertFrom-Json -InputObject $Text -ErrorAction Stop
            if ($settings -is [PSCustomObject]) { return $settings }
        }
    } catch { }
    throw 'Expected a JSON object in Claude settings. No changes were made.'
}

$exists = [IO.File]::Exists($file)
$source = if ($exists) { [IO.File]::ReadAllText($file, $utf8) } else { '{}' }
$settings = Read-ClaudeSettings $source
$current = $settings.PSObject.Properties['statusLine']
if ($null -ne $current) {
    $line = $current.Value
    if ($line -isnot [PSCustomObject] -or @($line.PSObject.Properties).Count -ne 2 -or
        $line.type -cne 'command' -or $line.command -isnot [string] -or
        $line.command -cnotin @($command, "& $command")) {
        throw 'A different statusLine is configured. PixelPerch left it untouched.'
    }
    if (-not $Disconnect) {
        Write-Output 'This copy of PixelPerch is already connected. Disconnect before changing shells.'
        return
    }
} elseif ($Disconnect) {
    return
}

# Edit only our property. Re-serializing all of the user's JSON can change
# date-like strings, large numbers, escaping, indentation and nested settings.
if ($Disconnect) {
    $type = '"type"\s*:\s*"command"'
    $cmd = '"command"\s*:\s*"(?:[^"\\]|\\.)*"'
    $pattern = '"statusLine"\s*:\s*\{\s*(?:' + $type + '\s*,\s*' + $cmd + '|' + $cmd + '\s*,\s*' + $type + ')\s*\}'
    $found = [regex]::Matches($source, $pattern)
    if ($found.Count -ne 1) { throw 'Cannot safely identify the statusLine in settings.json.' }
    $before = $source.Substring(0, $found[0].Index)
    $after = $source.Substring($found[0].Index + $found[0].Length)
    if ($after -match '^\s*,') { $after = $after -replace '^\s*,', '' }
    else { $before = $before -replace ',\s*$', '' }
    $updated = $before + $after
    $action = 'Disconnect the PixelPerch status line'
} else {
    if ($PowerShell) { $command = "& $command" }
    $line = [ordered]@{ type = 'command'; command = $command } | ConvertTo-Json -Compress
    $comma = if ($source -match '\A\s*\{\s*\}\s*\z') { '' } else { ',' }
    $updated = $source.Insert($source.IndexOf('{') + 1, '"statusLine":' + $line + $comma)
    $action = 'Connect the PixelPerch status line'
}
$check = Read-ClaudeSettings $updated
if (($Disconnect -and $null -ne $check.PSObject.Properties['statusLine']) -or
    (-not $Disconnect -and $check.statusLine.command -cne $command)) {
    throw 'Cannot safely edit the status line. No changes were made.'
}
if (-not $PSCmdlet.ShouldProcess($file, $action)) { return }

# The temporary file and the backup stay beside the original, under the same user.
[void][IO.Directory]::CreateDirectory($folder)
$suffix = [Guid]::NewGuid().ToString('N')
$temp = "$file.pixelperch-$suffix.tmp"
try {
    [IO.File]::WriteAllText($temp, $updated, $utf8)
    if ($exists) {
        if (-not [string]::Equals([IO.File]::ReadAllText($file, $utf8), $source, [StringComparison]::Ordinal)) {
            throw 'Claude settings changed during setup. Try again.'
        }
        $backup = "$file.pixelperch-$suffix.bak"
        [IO.File]::Replace($temp, $file, $backup)
        Write-Output "Previous settings saved in $backup"
    } else {
        [IO.File]::Move($temp, $file)
    }
} finally {
    if ([IO.File]::Exists($temp)) { [IO.File]::Delete($temp) }
}
Write-Output 'Claude settings updated. Restart Claude Code to pick up the change.'
