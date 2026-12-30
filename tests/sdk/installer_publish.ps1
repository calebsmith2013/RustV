# SPDX-License-Identifier: GPL-3.0-only
# Exercise the real rename on a temporary kit. Script only the failures
# that depend on precise Windows file handle timing.
param([string]$Installer, [string]$Work)

$ErrorActionPreference = 'Stop'
$Tokens = $null
$ParseErrors = $null
$Script = [System.Management.Automation.Language.Parser]::ParseFile(
    $Installer, [ref]$Tokens, [ref]$ParseErrors)
if ($ParseErrors) { throw $ParseErrors[0] }
$Definition = $Script.Find({
    param($Node)
    $Node -is [System.Management.Automation.Language.FunctionDefinitionAst] -and
        $Node.Name -eq 'Publish-RustVKit'
}, $false)
$Move = '[System.IO.Directory]::Move($Source, $Destination)'
if (-not $Definition.Extent.Text.Contains($Move)) { throw 'Missing final rename' }
$Body = $Definition.Extent.Text.Replace($Move, 'Invoke-TestRename $Source $Destination')
. ([scriptblock]::Create($Body))

function Start-Sleep([int]$Milliseconds) {
    $script:Delays += $Milliseconds
}

function Invoke-TestRename([string]$Source, [string]$Destination) {
    $script:Attempts++
    if ($Case -eq 'busy' -and $script:Attempts -le 3) {
        if ($script:Attempts -eq 1) {
            throw [System.UnauthorizedAccessException]::new('busy')
        }
        $Code = if ($script:Attempts -eq 2) { 32 } else { 33 }
        throw [System.IO.IOException]::new('locked', (-2147024896 + $Code))
    }
    if ($Case -eq 'permanent' -or $Case -eq 'race') {
        if ($Case -eq 'race') {
            [void][System.IO.Directory]::CreateDirectory($Destination)
            [System.IO.File]::WriteAllText((Join-Path $Destination 'existing'), 'keep')
        }
        throw [System.UnauthorizedAccessException]::new('denied')
    }
    if ($Case -eq 'other') { throw [System.IO.IOException]::new('other', -2147024894) }
    [System.IO.Directory]::Move($Source, $Destination)
}

foreach ($Case in 'ok', 'busy', 'permanent', 'other', 'race', 'missing') {
    $Source = Join-Path $Work "$Case staged"
    $Destination = Join-Path $Work "$Case installed"
    if ($Case -ne 'missing') {
        [void][System.IO.Directory]::CreateDirectory($Source)
        [System.IO.File]::WriteAllText((Join-Path $Source 'marker'), 'verified')
    }
    $script:Attempts = 0
    $script:Delays = @()
    $Failure = $null
    try { Publish-RustVKit $Source $Destination }
    catch { $Failure = $_.Exception.GetBaseException() }
    $Expected = switch ($Case) { 'busy' { 4 } 'permanent' { 6 } default { 1 } }
    if ($script:Attempts -ne $Expected) { throw "$Case tried $script:Attempts times" }
    if ($script:Delays.Count -ne $Expected - 1) { throw "Unexpected waits for $Case" }
    if ($Case -eq 'permanent' -and ($script:Delays -join ',') -ne '100,200,400,800,1600') {
        throw 'Unexpected retry schedule'
    }
    if ($Case -in 'ok', 'busy') {
        if ($Failure) { throw $Failure }
        if ((Test-Path -LiteralPath $Source) -or
            [System.IO.File]::ReadAllText((Join-Path $Destination 'marker')) -ne 'verified') {
            throw "Incomplete rename for $Case"
        }
    } else {
        if (-not $Failure) { throw "$Case unexpectedly succeeded" }
        if ($Case -ne 'missing' -and -not (Test-Path -LiteralPath (Join-Path $Source 'marker'))) {
            throw "Lost staging directory for $Case"
        }
        if ($Case -eq 'race') {
            if ([System.IO.File]::ReadAllText((Join-Path $Destination 'existing')) -ne 'keep') {
                throw 'Replaced an existing destination'
            }
        } elseif (Test-Path -LiteralPath $Destination) { throw "Unexpected destination for $Case" }
    }
}
