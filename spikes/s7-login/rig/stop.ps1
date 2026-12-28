# Stops the tool while its bot is in the world (run.sh): with Ctrl-C, or by killing it. A key press goes
# to every program of a console, so this runs in a hidden console of its own:
#   stop.ps1 <ctrl-c | kill> <the tool> <the file for its output>, and its arguments in S7_ARGUMENTS:
# PowerShell would take a word that begins with a dash for its own.
param([string] $How, [string] $Tool, [string] $Out)
Add-Type -Name Keys -Namespace Rig -MemberDefinition @'
[DllImport("kernel32.dll")] public static extern bool GenerateConsoleCtrlEvent(uint what, uint group);
[DllImport("kernel32.dll")] public static extern bool SetConsoleCtrlHandler(System.IntPtr handler, bool add);
'@
$start = [System.Diagnostics.ProcessStartInfo]::new($Tool, $env:S7_ARGUMENTS)
$start.UseShellExecute = $false
$start.RedirectStandardInput = $true
$start.RedirectStandardOutput = $true
$start.StandardOutputEncoding = [System.Text.Encoding]::UTF8
# A program can be told to ignore Ctrl-C, and what it starts inherits that. The shell that runs these
# tests may be such a one; a terminal isn't.
[void] [Rig.Keys]::SetConsoleCtrlHandler([IntPtr]::Zero, $false)
$run = [System.Diagnostics.Process]::Start($start)
$run.StandardInput.WriteLine('yes')
$run.StandardInput.Flush()
$text = [System.Text.StringBuilder]::new()
while ($null -ne ($line = $run.StandardOutput.ReadLine())) {
    [void] $text.AppendLine($line)
    if ($line -like '*The bot is in the world*') {
        Start-Sleep -Seconds 4
        [void] $text.AppendLine(">>> $How")
        if ($How -eq 'kill') {
            # The one process this script started, by its own handle.
            $run.Kill()
        } else {
            # This script would end with it, too.
            [void] [Rig.Keys]::SetConsoleCtrlHandler([IntPtr]::Zero, $true)
            [void] [Rig.Keys]::GenerateConsoleCtrlEvent(0, 0)
        }
    }
}
$run.WaitForExit()
[void] $text.AppendLine("exit $($run.ExitCode)")
Set-Content -Path $Out -Value $text.ToString() -NoNewline
