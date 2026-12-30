# SPDX-License-Identifier: GPL-3.0-only
# Run with PowerShell 5.1 or newer. The default installation is per user.
[CmdletBinding()]
param(
    [string]$From,
    [string]$Release,
    [string]$InstallRoot,
    [switch]$NoPath,
    [switch]$Lantern,
    [switch]$SessionOnly
)

$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
$Version = '0.0.9'
if ($Release) {
    if ($Release -cnotmatch '\A[0-9]+\.[0-9]+\.[0-9]+(-dev)?\z') { throw 'Invalid release version.' }
    $Version = $Release
}
$Base = "https://github.com/ktheindifferent/RustV/releases/download/v$Version"
if ($env:OS -ne 'Windows_NT') { throw 'Use install.sh on Linux or macOS.' }

$Machine = $env:PROCESSOR_ARCHITEW6432
if (-not $Machine) { $Machine = $env:PROCESSOR_ARCHITECTURE }
try { $Machine = [System.Runtime.InteropServices.RuntimeInformation]::OSArchitecture.ToString() }
catch { if (-not $Machine) { throw 'Unable to determine the Windows architecture.' } }
switch ($Machine) {
    'AMD64' { $Arch = 'x86_64' }
    'X64'   { $Arch = 'x86_64' }
    'ARM64' { $Arch = 'arm64' }
    default { throw "Unsupported Windows architecture $Machine." }
}
if (-not $InstallRoot) { $InstallRoot = Join-Path $env:LOCALAPPDATA 'RustV' }
$Parent = [System.IO.Directory]::CreateDirectory($InstallRoot).FullName
$Target = Join-Path $Parent "$Version-windows-$Arch"
$Asset = "rustv-windows-$Arch-portable-sdk.zip"
$Marker = Join-Path $Target '.rustv-install'

# Recently run SDK executables can briefly keep their directory busy.
# Retry just the final rename, without replacing another installation.
function Publish-RustVKit([string]$Source, [string]$Destination) {
    $Delay = 100
    while ($true) {
        try {
            [System.IO.Directory]::Move($Source, $Destination)
            return
        } catch {
            $Cause = $_.Exception.GetBaseException()
            $Code = $Cause.HResult -band 0xffff
            # Access denied, sharing violation or lock violation.
            if (($Cause -isnot [System.IO.IOException] -and
                 $Cause -isnot [System.UnauthorizedAccessException]) -or
                $Code -notin 5, 32, 33 -or $Delay -gt 1600 -or
                (Test-Path -LiteralPath $Destination) -or
                -not (Test-Path -LiteralPath $Source -PathType Container)) {
                throw
            }
            Start-Sleep -Milliseconds $Delay
            $Delay *= 2
        }
    }
}

function Test-RustVInstallation([string]$Directory) {
    foreach ($Name in 'rustv1.exe', 'toolchain\rust\bin\rustc.exe', 'toolchain\rust\bin\cargo.exe', 'site\index.html') {
        if (-not (Test-Path -LiteralPath (Join-Path $Directory $Name) -PathType Leaf)) {
            throw "Incomplete SDK. Missing $Name."
        }
    }
    $Installed = & (Join-Path $Directory 'rustv1.exe') --version
    if ($LASTEXITCODE -ne 0 -or $Installed -ne "rustv $Version") {
        throw 'The SDK failed its compiler version check.'
    }
    foreach ($Name in 'rustc', 'cargo') {
        & (Join-Path $Directory "toolchain\rust\bin\$Name.exe") --version | Out-Null
        if ($LASTEXITCODE -ne 0) { throw "The bundled $Name failed its version check." }
    }
}

function Install-RustVLantern([string]$Directory) {
    if (-not $Lantern) { return }
    $Driver = Join-Path $Directory 'rustv1.exe'
    if ($From) {
        & $Driver sdk add lantern --from $From
    } else {
        & $Driver sdk add lantern
    }
    if ($LASTEXITCODE -ne 0) { throw 'The Lantern component could not be installed.' }
}

if (Test-Path -LiteralPath $Target) {
    if (-not (Test-Path -LiteralPath $Marker -PathType Leaf) -or
        (Get-Content -LiteralPath $Marker -Raw).Trim() -ne $Asset) {
        throw "Check the existing directory $Target before installing."
    }
    Test-RustVInstallation $Target
    Install-RustVLantern $Target
} else {
    $Work = Join-Path $Parent ('.install-' + [Guid]::NewGuid().ToString('N'))
    [void][System.IO.Directory]::CreateDirectory($Work)
    try {
        Write-Host "Getting $Asset"
        foreach ($Name in 'SHA256SUMS', $Asset) {
            $Destination = Join-Path $Work $Name
            if ($From) {
                Copy-Item -LiteralPath (Join-Path $From $Name) -Destination $Destination
            } else {
                Invoke-WebRequest -UseBasicParsing -Uri "$Base/$Name" -OutFile $Destination
            }
        }
        $Pattern = '^([0-9a-fA-F]{64}) [ *]' + [regex]::Escape($Asset) + '$'
        $Entries = @(Select-String -LiteralPath (Join-Path $Work 'SHA256SUMS') -Pattern $Pattern)
        if ($Entries.Count -ne 1) { throw "Missing or ambiguous checksum for $Asset." }
        $Zip = Join-Path $Work $Asset
        # The Get-FileHash cmdlet can be missing in Windows PowerShell.
        # Stream even the largest SDKs and release the file before cleanup.
        $Hasher = [System.Security.Cryptography.SHA256]::Create()
        try {
            $Stream = [System.IO.File]::OpenRead($Zip)
            try {
                $Actual = [System.BitConverter]::ToString($Hasher.ComputeHash($Stream)).Replace('-', '')
            } finally {
                $Stream.Dispose()
            }
        } finally {
            $Hasher.Dispose()
        }
        if ($Actual -ne $Entries[0].Matches[0].Groups[1].Value) {
            throw "Checksum mismatch for $Asset."
        }
        $Kit = Join-Path $Work 'kit'
        Add-Type -AssemblyName System.IO.Compression.FileSystem
        [System.IO.Compression.ZipFile]::ExtractToDirectory($Zip, $Kit)
        Test-RustVInstallation $Kit
        Install-RustVLantern $Kit
        Set-Content -LiteralPath (Join-Path $Kit '.rustv-install') -Value $Asset -Encoding ASCII
        Publish-RustVKit $Kit $Target
    } finally {
        Remove-Item -LiteralPath $Work -Recurse -Force
    }
}

function Add-RustVPaths([string]$Existing) {
    if (($Existing -split ';') -notcontains $Target) {
        $Existing = if ($Existing) { "$Target;$Existing" } else { $Target }
    }
    if ($RustPath -ne 'none' -and ($Existing -split ';') -notcontains $RustBin) {
        $Existing = if ($RustPath -eq 'first') { "$RustBin;$Existing" } else { "$Existing;$RustBin" }
    }
    return $Existing
}

$RustBin = Join-Path $Target 'toolchain\rust\bin'
$RustPath = 'none'
foreach ($Tool in 'rustc', 'cargo') {
    $Found = Get-Command "$Tool.exe" -CommandType Application -ErrorAction SilentlyContinue
    if (-not $Found) {
        if ($RustPath -eq 'none') { $RustPath = 'last' }
    } else {
        try {
            & $Found.Source --version 2>&1 | Out-Null
            if ($LASTEXITCODE -ne 0) { $RustPath = 'first' }
        } catch { $RustPath = 'first' }
    }
}
if (-not $NoPath) {
    if (-not $SessionOnly) {
        $Current = [System.Environment]::GetEnvironmentVariable('Path', 'User')
        $Updated = Add-RustVPaths $Current
        if ($Updated -ne $Current) {
            [System.Environment]::SetEnvironmentVariable('Path', $Updated, 'User')
        }
    }
    $env:Path = Add-RustVPaths $env:Path
}
if ($RustPath -eq 'none') {
    Write-Host 'Using your existing rustc and Cargo.'
} elseif ($NoPath) {
    Write-Host "Add $RustBin to PATH to use the included rustc and Cargo."
} else {
    Write-Host "Enabled the included rustc and Cargo in $RustBin."
}
Write-Host "Installed RustV $Version in $Target"
Write-Host "Open $Target\site\index.html to try Lantern offline."
& (Join-Path $Target 'rustv1.exe') --version
