#Requires -Version 7.0
<#
Tests of detect.ps1, in plain PowerShell: pwsh -NoProfile -File spikes/s4-launchers/detect.tests.ps1

They never ask this PC anything. detect.ps1 asks Windows through four functions; the tests replace
all four with made-up answers. The names below are the ones the launchers' installers write (from
their source or their winget manifest, see docs/spikes/S4.md), typed here again on purpose: a test
that took them from detect.ps1's own table would only compare the table with itself.
#>
Set-StrictMode -Version 3.0
$ErrorActionPreference = 'Stop'
$script:Under = Join-Path $PSScriptRoot 'detect.ps1'
. $script:Under

# --- the made-up PC ---
$script:Uninstall = @(); $script:Schemes = @{}; $script:Stores = @(); $script:Files = @()
function Get-UninstallEntry { $script:Uninstall }
function Get-SchemeProgram([string] $Scheme) { $script:Schemes[$Scheme] }
function Test-StorePackage([string] $Family) { $script:Stores -contains $Family }
function Test-KnownFile([string] $Path) { [bool]($script:Files | Where-Object { $Path.EndsWith($_) }) }
function Reset-Pc { $script:Uninstall = @(); $script:Schemes = @{}; $script:Stores = @(); $script:Files = @() }
function New-Entry([string] $Name, [string] $Publisher) { [pscustomobject]@{ Name = $Name; Publisher = $Publisher } }

$script:Failed = 0; $script:Passed = 0
function Assert-Equal([string] $What, $Expected, $Actual) {
    $e = @($Expected) -join ' | '; $a = @($Actual) -join ' | '
    if ($e -ceq $a) { $script:Passed++; return }
    $script:Failed++
    Write-Host "FAIL $What`n     expected: $e`n     actual:   $a"
}
function Get-FoundName { @(Find-Launcher | Where-Object Found -eq 'yes' | ForEach-Object Launcher) }

# Launcher, what it's found by, and how the made-up PC shows it.
$alone = @(
    @('Minecraft Launcher (Store)', 'Store package', { $script:Stores = @('Microsoft.4297127D64EC6_8wekyb3d8bbwe') }),
    @('Minecraft Launcher (classic)', 'uninstall entry', { $script:Uninstall = @(New-Entry 'Minecraft Launcher' 'Mojang') }),
    @('Minecraft Launcher (classic)', 'known file', { $script:Files = @('\Minecraft Launcher\MinecraftLauncher.exe') }),
    @('Prism Launcher', 'uninstall entry', { $script:Uninstall = @(New-Entry 'Prism Launcher' 'Prism Launcher Contributors') }),
    @('Prism Launcher', 'link scheme', { $script:Schemes = @{ prismlauncher = 'prismlauncher.exe' } }),
    @('Prism Launcher', 'known file', { $script:Files = @('\Programs\PrismLauncher\prismlauncher.exe') }),
    @('Modrinth App', 'uninstall entry', { $script:Uninstall = @(New-Entry 'Modrinth App' 'ModrinthApp') }),
    @('Modrinth App', 'link scheme', { $script:Schemes = @{ modrinth = 'Modrinth App.exe' } }),
    @('Modrinth App', 'known file', { $script:Files = @('\Modrinth App\Modrinth App.exe') }),
    @('NoRisk Launcher', 'uninstall entry', { $script:Uninstall = @(New-Entry 'NoRisk Launcher' 'norisk') }),
    @('NoRisk Launcher', 'link scheme', { $script:Schemes = @{ norisk = 'noriskclient-launcher-v3.exe' } }),
    @('NoRisk Launcher', 'known file', { $script:Files = @('\NoRisk Launcher\noriskclient-launcher-v3.exe') }),
    @('Lunar Client', 'uninstall entry', { $script:Uninstall = @(New-Entry 'Uninstall Lunar Client' 'Moonsworth LLC') }),
    @('Lunar Client', 'link scheme', { $script:Schemes = @{ lunarclient = 'Lunar Client.exe' } }),
    @('ATLauncher', 'uninstall entry', { $script:Uninstall = @(New-Entry 'ATLauncher Setup' 'ATLauncher') }),
    @('ATLauncher', 'known file', { $script:Files = @('\ATLauncher\ATLauncher.exe') }),
    @('Laby Client (LabyMod)', 'uninstall entry', { $script:Uninstall = @(New-Entry 'LabyMod Launcher 3.1.0' 'LabyMedia GmbH') }),
    @('Laby Client (LabyMod)', 'link scheme', { $script:Schemes = @{ labymod = 'LabyModLauncher.exe' } }),
    @('CurseForge', 'uninstall entry', { $script:Uninstall = @(New-Entry 'CurseForge 1.281.2-26994' 'Overwolf') }),
    @('CurseForge', 'link scheme', { $script:Schemes = @{ curseforge = 'CurseForge.exe' } }),
    @('GDLauncher', 'uninstall entry', { $script:Uninstall = @(New-Entry 'GDLauncher 2.0.41' 'GorillaDevs Inc.') }),
    @('GDLauncher', 'link scheme', { $script:Schemes = @{ gdlauncher = 'GDLauncher.exe' } }),
    @('Dawn (was Feather)', 'uninstall entry', { $script:Uninstall = @(New-Entry 'Dawn 1.0.0' 'InPvP Inc.') }),
    @('Dawn (was Feather)', 'uninstall entry', { $script:Uninstall = @(New-Entry 'Feather Launcher 1.6.0' 'Digital Ingot, Inc.') }),
    @('Badlion Client', 'uninstall entry', { $script:Uninstall = @(New-Entry 'Badlion Client 4.5.4' 'Badlion') }),
    @('FTB App', 'link scheme', { $script:Schemes = @{ ftb = 'FTB Electron App.exe' } })
)

# Nothing installed: nothing is found, and every launcher still has its row.
Reset-Pc
$rows = @(Find-Launcher)
Assert-Equal 'nothing installed: nothing is found' @() (Get-FoundName)
Assert-Equal 'nothing installed: every launcher has a row' `
    (@($alone | ForEach-Object { $_[0] }) + 'MultiMC' | Sort-Object -Unique) @($rows | ForEach-Object Launcher | Sort-Object)
Assert-Equal 'nothing installed: no evidence is claimed' @() @($rows | Where-Object { $_.FoundBy } | ForEach-Object Launcher)

# MultiMC is a zip without an installer: the script must say it can't tell, never "no".
Assert-Equal "MultiMC can't be told" "can't tell" @($rows | Where-Object Launcher -eq 'MultiMC' | ForEach-Object Found)

# Each launcher alone, by each kind of evidence: only that one is found, by that evidence.
foreach ($case in $alone) {
    Reset-Pc; & $case[2]
    Assert-Equal "$($case[0]) alone, by $($case[1])" @("$($case[0]) by $($case[1])") `
        @(Find-Launcher | Where-Object Found -eq 'yes' | ForEach-Object { "$($_.Launcher) by $($_.FoundBy)" })
}

# Everything installed at once.
Reset-Pc
$un = @(); $sc = @{}; $st = @(); $fi = @()
foreach ($case in $alone) {
    Reset-Pc; & $case[2]
    $un += $script:Uninstall; $st += $script:Stores; $fi += $script:Files
    foreach ($k in $script:Schemes.Keys) { $sc[$k] = $script:Schemes[$k] }
}
$script:Uninstall = $un; $script:Schemes = $sc; $script:Stores = $st; $script:Files = $fi
Assert-Equal 'everything installed: all are found' @($alone | ForEach-Object { $_[0] } | Sort-Object -Unique) @(Get-FoundName | Sort-Object)
Assert-Equal 'everything installed: evidence is joined, in a fixed order' 'uninstall entry, link scheme, known file' `
    @(Find-Launcher | Where-Object Launcher -eq 'Prism Launcher' | ForEach-Object FoundBy)

# The traps.
Reset-Pc; $script:Schemes = @{ modrinth = 'prismlauncher.exe'; curseforge = 'prismlauncher.exe'; prismlauncher = 'prismlauncher.exe' }
Assert-Equal "Prism holds Modrinth's and CurseForge's schemes: only Prism is found" @('Prism Launcher') (Get-FoundName)
Reset-Pc; $script:Schemes = @{ gdlauncher = 'GDLauncher.exe'; modrinth = 'GDLauncher.exe'; curseforge = 'GDLauncher.exe' }
Assert-Equal "GDLauncher holds them: only GDLauncher is found" @('GDLauncher') (Get-FoundName)
Reset-Pc; $script:Uninstall = @(New-Entry 'Dawn Launcher' 'Someone Else')
Assert-Equal "an unrelated program named Dawn Launcher isn't the Minecraft one" @() (Get-FoundName)
Reset-Pc; $script:Uninstall = @((New-Entry 'Minecraft Launcher Helper' 'Someone'), (New-Entry 'Minecraft Launcher' 'Someone'))
Assert-Equal "a program that only shares the official launcher's name isn't it" @() (Get-FoundName)
Reset-Pc; $script:Uninstall = @((New-Entry '' ''), (New-Entry 'Java 25' 'Oracle'))
Assert-Equal 'entries without a name do no harm' @() (Get-FoundName)

# The direct start: what docs/spikes/S4.md says, launcher by launcher.
Reset-Pc
$direct = @(Find-Launcher | Where-Object { $_.StraightIntoServer.StartsWith('yes') } | ForEach-Object Launcher | Sort-Object)
Assert-Equal 'the launchers with a direct start' @('Lunar Client', 'Modrinth App', 'MultiMC', 'NoRisk Launcher', 'Prism Launcher') $direct

# The printed text: a row each, and never a path. (A check against the real user name was taken out:
# it asked this PC something, and a user called "App" or "Client" made it fail.)
$script:Uninstall = $un; $script:Schemes = $sc; $script:Stores = $st; $script:Files = $fi
$text = @(Format-Result @(Find-Launcher)) -join "`n"
Assert-Equal 'the text names every launcher' @() @(Find-Launcher | Where-Object { -not $text.Contains($_.Launcher) } | ForEach-Object Launcher)
Assert-Equal 'the text holds no path' $false ($text -match '[A-Za-z]:\\|\\')

# How a scheme's command line is reduced to its program's file name.
foreach ($c in @(
        @('"C:\Apps\Modrinth App\Modrinth App.exe" "%1"', 'Modrinth App.exe'),
        @('C:\Apps\some folder\tool.exe --url %1', 'tool.exe'), @('', $null), @('"unclosed', $null), @('rundll32 url.dll', $null))) {
    Assert-Equal "the program of <$($c[0])>" $c[1] (Get-ProgramName $c[0])
}

# What the script may do at all: read its own code, and refuse anything that isn't on these lists.
$errors = $null
$ast = [System.Management.Automation.Language.Parser]::ParseFile($script:Under, [ref] $null, [ref] $errors)
Assert-Equal 'detect.ps1 parses' 0 @($errors).Count
$own = $ast.FindAll({ $args[0] -is [System.Management.Automation.Language.FunctionDefinitionAst] }, $true) | ForEach-Object Name
$allowed = @($own) + 'Set-StrictMode', 'Test-Path', 'Add-Type', 'Where-Object', 'ForEach-Object', 'Join-Path', 'Split-Path', 'Format-Table', 'Out-String', 'Write-Output'
$used = $ast.FindAll({ $args[0] -is [System.Management.Automation.Language.CommandAst] }, $true) | ForEach-Object { $_.GetCommandName() ?? $_.Extent.Text }
Assert-Equal 'it calls nothing that writes, starts a program or reaches the network' @() @($used | Where-Object { $_ -notin $allowed } | Sort-Object -Unique)
$methods = $ast.FindAll({ $args[0] -is [System.Management.Automation.Language.InvokeMemberExpressionAst] }, $true) | ForEach-Object { "$($_.Member)" }
$readers = 'OpenBaseKey', 'OpenSubKey', 'GetSubKeyNames', 'GetValue', 'Dispose', 'GetPackagesByPackageFamily', 'IsNullOrWhiteSpace', 'IndexOf', 'Substring', 'StartsWith', 'TrimEnd', 'Trim'
Assert-Equal 'its .NET calls only read' @() @($methods | Where-Object { $_ -notin $readers } | Sort-Object -Unique)
Assert-Equal 'it redirects nothing into a file' 0 @($ast.FindAll({ $args[0] -is [System.Management.Automation.Language.FileRedirectionAst] }, $true)).Count

Write-Host "$script:Passed passed, $script:Failed failed"
exit ([int]($script:Failed -gt 0))
