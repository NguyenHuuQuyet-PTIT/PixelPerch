# Register one unpacked extension for this Windows user. No administrator needed.
# .\connect-quota.ps1 -Exe C:\Apps\PixelPerch\pixelperch.exe -ExtensionId <ID>
# .\connect-quota.ps1 -Exe C:\Apps\PixelPerch\pixelperch.exe -Disconnect
# Use -WhatIf to preview. Disconnect before moving the app or changing the ID.
[CmdletBinding(SupportsShouldProcess)]
param(
    [Parameter(Mandatory)][string]$Exe,
    [string]$ExtensionId,
    [switch]$Disconnect
)
$ErrorActionPreference = 'Stop'
if ((-not $Disconnect -or $PSBoundParameters.ContainsKey('ExtensionId')) -and
    $ExtensionId -cnotmatch '\A[a-p]{32}\z') {
    throw 'Copy the 32 lowercase letters of the PixelPerch extension ID from your browser.'
}
if ($Exe -notmatch '\A[A-Za-z]:[\\/][^:]*\z' -or [IO.Path]::GetFileName($Exe) -ine 'pixelperch.exe') {
    throw 'Use the full local path to pixelperch.exe.'
}
$Exe = [IO.Path]::GetFullPath($Exe)
if (-not $Disconnect -and -not [IO.File]::Exists($Exe)) { throw 'Cannot find pixelperch.exe.' }

$name = 'com.pixelperch.quota'
$manifest = [IO.Path]::Combine([IO.Path]::GetDirectoryName($Exe), "$name.json")
$origin = "chrome-extension://$ExtensionId/"
$description = 'PixelPerch quota'
$browsers = 'Google\Chrome', 'Microsoft\Edge', 'BraveSoftware\Brave-Browser'
$keys = $browsers | ForEach-Object { "Software\$_\NativeMessagingHosts\$name" }
$exists = [IO.File]::Exists($manifest)
if ($exists) {
    try { $old = [IO.File]::ReadAllText($manifest) | ConvertFrom-Json }
    catch { throw 'Could not read the existing native messaging manifest. No changes were made.' }
    if ($old -isnot [PSCustomObject] -or @($old.PSObject.Properties).Count -ne 5 -or
        $old.name -cne $name -or $old.path -ine $Exe -or $old.type -cne 'stdio' -or
        $old.description -cne $description -or @($old.allowed_origins).Count -ne 1 -or
        $old.allowed_origins[0] -cnotmatch '\Achrome-extension://[a-p]{32}/\z') {
        throw 'The existing manifest does not belong to this PixelPerch installation.'
    }
    if ($ExtensionId -and $old.allowed_origins[0] -cne $origin) {
        throw 'This copy is linked to a different extension ID. Disconnect it first.'
    }
}

$action = if ($Disconnect) { 'Unregister' } else { "Register $origin with" }
if (-not $PSCmdlet.ShouldProcess($manifest, "$action Chrome, Edge and Brave for this user")) { return }

$user = [Microsoft.Win32.Registry]::CurrentUser
if ($Disconnect) {
    foreach ($key in $keys) {
        $entry = $user.OpenSubKey($key, $true)
        if ($null -eq $entry) { continue }
        try {
            if ($entry.GetValue('', $null, 'DoNotExpandEnvironmentNames') -ine $manifest) { continue }
            $entry.DeleteValue('', $false)
            $empty = $entry.ValueCount -eq 0 -and $entry.SubKeyCount -eq 0
        } finally { $entry.Dispose() }
        if ($empty) { $user.DeleteSubKey($key, $false) }
    }
    if ($exists) { [IO.File]::Delete($manifest) }
    return
}

# Check all three registrations before writing any of them.
foreach ($key in $keys) {
    $entry = $user.OpenSubKey($key)
    if ($null -eq $entry) { continue }
    try {
        $previous = $entry.GetValue('', $null, 'DoNotExpandEnvironmentNames')
        if ($null -ne $previous -and $previous -ine $manifest) {
            throw "Another host is registered at HKCU\$key. Disconnect that installation first."
        }
    } finally { $entry.Dispose() }
}
if (-not $exists) {
    $json = [ordered]@{
        name = $name
        description = $description
        path = $Exe
        type = 'stdio'
        allowed_origins = @($origin)
    } | ConvertTo-Json
    $bytes = [Text.Encoding]::UTF8.GetBytes($json)
    $file = [IO.File]::Open($manifest, 'CreateNew', 'Write', 'None')
    try { $file.Write($bytes, 0, $bytes.Length) } finally { $file.Dispose() }
}
foreach ($key in $keys) {
    $entry = $user.CreateSubKey($key)
    try { $entry.SetValue('', $manifest, 'String') } finally { $entry.Dispose() }
}
Write-Output 'PixelPerch quota is connected for this user.'
