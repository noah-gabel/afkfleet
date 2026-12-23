#Requires -Version 7.0
<#
Which Minecraft launchers are installed on this PC? (afkfleet, Plan.md P18.5)

Run it with PowerShell 7:  pwsh -NoProfile -File spikes/s4-launchers/detect.ps1

WHAT IT READS
- The names and the publishers in Windows' list of installed programs (the registry's uninstall entries).
- Which program opens a launcher's links (the registry's entry of a link scheme, such as modrinth://).
  Of that entry it uses the program's file name and nothing else.
- Whether Windows has the Minecraft Launcher's Store package, asked by that one name.
- Whether one named program file exists, at the place its installer puts it. It never opens the file.

WHAT IT NEVER TOUCHES
- Any file inside a launcher's folder or a Minecraft folder: they hold login tokens. It opens none,
  lists none and searches none.
- It writes no file, changes nothing, starts no program, uses no network and needs no administrator.
  (PowerShell itself may send Microsoft its own usage telemetry when it starts; POWERSHELL_TELEMETRY_OPTOUT=1
  in the environment stops that.)

WHAT "FOUND" AND "NO" MEAN
- "no" means no installer's trace: a launcher run from a zip or installed by Scoop leaves none.
- "link scheme" alone can be a leftover: some launchers' schemes stay in the registry after an uninstall.

It prints a table: the launcher, found or not, which kind of evidence says so (never a path), and
whether that launcher can start the game straight into a server. docs/spikes/S4.md has the sources.
#>
Set-StrictMode -Version 3.0

# --- What it asks Windows. detect.tests.ps1 replaces the four functions below with made-up answers. ---

# Name and publisher of every installed program, for this user and for the whole PC.
function Get-UninstallEntry {
    $places = @(
        @([Microsoft.Win32.RegistryHive]::CurrentUser, [Microsoft.Win32.RegistryView]::Registry64),
        @([Microsoft.Win32.RegistryHive]::LocalMachine, [Microsoft.Win32.RegistryView]::Registry64),
        @([Microsoft.Win32.RegistryHive]::LocalMachine, [Microsoft.Win32.RegistryView]::Registry32))
    foreach ($place in $places) {
        $root = [Microsoft.Win32.RegistryKey]::OpenBaseKey($place[0], $place[1])
        $list = $root.OpenSubKey('Software\Microsoft\Windows\CurrentVersion\Uninstall')
        if ($null -ne $list) {
            foreach ($key in $list.GetSubKeyNames()) {
                $entry = $list.OpenSubKey($key)
                if ($null -eq $entry) { continue }
                [pscustomobject]@{ Name = "$($entry.GetValue('DisplayName'))"; Publisher = "$($entry.GetValue('Publisher'))" }
                $entry.Dispose()
            }
            $list.Dispose()
        }
        $root.Dispose()
    }
}

# The file name of the program that opens a scheme's links, or nothing.
function Get-SchemeProgram([string] $Scheme) {
    $key = [Microsoft.Win32.Registry]::ClassesRoot.OpenSubKey("$Scheme\shell\open\command")
    if ($null -eq $key) { return $null }
    $line = "$($key.GetValue(''))"
    $key.Dispose()
    Get-ProgramName $line
}

# Whether this user has a Store package of this family. Windows is asked for this one name only.
function Test-StorePackage([string] $Family) {
    if (-not ('AfkFleetSpike.Packages' -as [type])) {
        Add-Type -Namespace AfkFleetSpike -Name Packages -MemberDefinition @'
[System.Runtime.InteropServices.DllImport("kernel32.dll", CharSet = System.Runtime.InteropServices.CharSet.Unicode, ExactSpelling = true)]
public static extern int GetPackagesByPackageFamily(string family, ref uint count, System.IntPtr names, ref uint length, System.IntPtr buffer);
'@
    }
    $count = [uint32] 0; $length = [uint32] 0
    # Without a buffer it only counts: 122 (the buffer is too small) with a count means there is one.
    $null = [AfkFleetSpike.Packages]::GetPackagesByPackageFamily($Family, [ref] $count, [IntPtr]::Zero, [ref] $length, [IntPtr]::Zero)
    $count -gt 0
}

# Whether one named file exists.
function Test-KnownFile([string] $Path) { Test-Path -LiteralPath $Path -PathType Leaf }

# --- From here on: no question to Windows, only the answers put together. ---

# The program's file name out of a registered command line: "C:\Some folder\app.exe" "%1" -> app.exe
function Get-ProgramName([string] $CommandLine) {
    if ([string]::IsNullOrWhiteSpace($CommandLine)) { return $null }
    $line = $CommandLine.Trim()
    if ($line.StartsWith('"')) {
        $end = $line.IndexOf('"', 1)
        if ($end -lt 0) { return $null }
        $program = $line.Substring(1, $end - 1)
    }
    else {
        $end = $line.IndexOf('.exe', [StringComparison]::OrdinalIgnoreCase)
        if ($end -lt 0) { return $null }
        $program = $line.Substring(0, $end + 4)
    }
    Split-Path -Path $program -Leaf
}

# One launcher and how it shows. Name and Publisher are patterns of its uninstall entry. SchemeProgram
# is set where several launchers register the same scheme: Prism and GDLauncher register modrinth:// and
# curseforge:// for themselves, so the scheme alone says nothing about the Modrinth App or CurseForge.
function New-Launcher([string] $Launcher, [string] $Direct, [string] $Name, [string] $Publisher, [string] $Scheme,
    [string] $SchemeProgram, [string] $File, [string] $Store) {
    [pscustomobject]@{ Launcher = $Launcher; Direct = $Direct; Name = $Name; Publisher = $Publisher; Scheme = $Scheme
        SchemeProgram = $SchemeProgram; File = $File; Store = $Store }
}

function Get-LauncherList {
    $local = "$env:LOCALAPPDATA"; $roaming = "$env:APPDATA"; $x86 = "${env:ProgramFiles(x86)}"
    New-Launcher -Launcher 'Prism Launcher' -Direct "yes, with the instance's folder name" `
        -Name '^Prism Launcher' -Scheme 'prismlauncher' -SchemeProgram 'prismlauncher.exe' -File "$local\Programs\PrismLauncher\prismlauncher.exe"
    New-Launcher -Launcher 'NoRisk Launcher' -Direct 'yes, a game version is enough (from 0.6.22)' `
        -Name '^NoRisk ?(Launcher|Client)' -Scheme 'norisk' -File "$local\NoRisk Launcher\noriskclient-launcher-v3.exe"
    New-Launcher -Launcher 'Modrinth App' -Direct "yes, with the instance's ID (from 0.15.0)" `
        -Name '^Modrinth App' -Scheme 'modrinth' -SchemeProgram 'Modrinth App.exe' -File "$local\Modrinth App\Modrinth App.exe"
    New-Launcher -Launcher 'Lunar Client' -Direct 'yes, in the version chosen in Lunar' `
        -Name '^(Uninstall )?Lunar Client' -Scheme 'lunarclient'
    New-Launcher -Launcher 'MultiMC' -Direct "yes, with the instance's folder name"
    New-Launcher -Launcher 'ATLauncher' -Direct 'only to an address saved in the instance' `
        -Name '^ATLauncher' -File "$roaming\ATLauncher\ATLauncher.exe"
    New-Launcher -Launcher 'Laby Client (LabyMod)' -Direct 'not confirmed: starts a version' `
        -Name '^Laby(Mod| Client)?( Launcher)?\b' -Publisher '^Laby' -Scheme 'labymod'
    New-Launcher -Launcher 'Minecraft Launcher (Store)' -Direct 'no' -Store 'Microsoft.4297127D64EC6_8wekyb3d8bbwe'
    New-Launcher -Launcher 'Minecraft Launcher (classic)' -Direct 'no' `
        -Name '^Minecraft Launcher$' -Publisher '^(Mojang|Microsoft)' -File "$x86\Minecraft Launcher\MinecraftLauncher.exe"
    New-Launcher -Launcher 'CurseForge' -Direct 'no: starts a profile' `
        -Name '^CurseForge' -Scheme 'curseforge' -SchemeProgram 'CurseForge.exe'
    New-Launcher -Launcher 'FTB App' -Direct 'no: starts an instance' -Name '^FTB (Electron )?App' -Scheme 'ftb'
    New-Launcher -Launcher 'GDLauncher' -Direct 'no' -Name '^GDLauncher' -Scheme 'gdlauncher'
    New-Launcher -Launcher 'Dawn (was Feather)' -Direct 'no way documented' `
        -Name '^(Dawn|Feather Launcher)\b' -Publisher '^(InPvP|Digital Ingot)'
    New-Launcher -Launcher 'Badlion Client' -Direct 'no: discontinued' -Name '^Badlion Client'
}

function Find-Launcher {
    $entries = @(Get-UninstallEntry)
    foreach ($one in Get-LauncherList) {
        $by = @()
        if ($one.Store -and (Test-StorePackage $one.Store)) { $by += 'Store package' }
        if ($one.Name -and @($entries | Where-Object { $_.Name -match $one.Name -and $_.Publisher -match $one.Publisher }).Count) { $by += 'uninstall entry' }
        if ($one.Scheme) {
            $program = Get-SchemeProgram $one.Scheme
            if ($program -and (-not $one.SchemeProgram -or $program -eq $one.SchemeProgram)) { $by += 'link scheme' }
        }
        if ($one.File -and (Test-KnownFile $one.File)) { $by += 'known file' }
        # Without anything to look for (MultiMC is a zip that leaves no trace), "no" would be a guess.
        $askable = $one.Store -or $one.Name -or $one.Scheme -or $one.File
        [pscustomobject]@{
            Launcher = $one.Launcher
            Found = if ($by.Count) { 'yes' } elseif ($askable) { 'no' } else { "can't tell" }
            FoundBy = $by -join ', '
            StraightIntoServer = $one.Direct
        }
    }
}

function Format-Result([object[]] $Rows) {
    $table = $Rows | Format-Table -AutoSize -Property Launcher, Found, @{ Label = 'Found by'; Expression = { $_.FoundBy } },
        @{ Label = 'Straight into a server'; Expression = { $_.StraightIntoServer } } | Out-String -Width 160
    Write-Output $table.TrimEnd()
    Write-Output "`n$(@($Rows | Where-Object Found -eq 'yes').Count) found. 'no' means no installer's trace: a launcher run from a zip leaves none, and MultiMC never does."
}

if ($MyInvocation.InvocationName -ne '.') { Format-Result @(Find-Launcher) }
