#Requires -RunAsAdministrator
<#
.SYNOPSIS
Creates a highest-privilege scheduled task for TidyX and a desktop shortcut that starts it without a UAC prompt.
.EXAMPLE
.\tidyx-admin-task.ps1 -ExePath "C:\Program Files\TidyX\tidyx.exe"
#>
param(
    [Parameter(Mandatory)][string]$ExePath,
    [string]$TaskName = "TidyX"
)

$ErrorActionPreference = "Stop"

if (-not (Test-Path -LiteralPath $ExePath -PathType Leaf)) {
    throw "Exe not found: $ExePath"
}
$ExePath = (Resolve-Path -LiteralPath $ExePath).Path

if (Get-ScheduledTask -TaskName $TaskName -ErrorAction SilentlyContinue) {
    Unregister-ScheduledTask -TaskName $TaskName -Confirm:$false
}

$action    = New-ScheduledTaskAction -Execute $ExePath
$principal = New-ScheduledTaskPrincipal -UserId "$env:USERDOMAIN\$env:USERNAME" -LogonType Interactive -RunLevel Highest
Register-ScheduledTask -TaskName $TaskName -Action $action -Principal $principal -Description "Launch TidyX elevated without UAC prompt" | Out-Null

$lnk   = Join-Path ([Environment]::GetFolderPath("Desktop")) "$TaskName (admin).lnk"
$shell = New-Object -ComObject WScript.Shell
$sc    = $shell.CreateShortcut($lnk)
$sc.TargetPath   = "$env:SystemRoot\System32\schtasks.exe"
$sc.Arguments    = "/run /tn `"$TaskName`""
$sc.WindowStyle  = 7
$sc.IconLocation = "$ExePath,0"
$sc.Save()

Write-Host "Task '$TaskName' created. Shortcut: $lnk"
