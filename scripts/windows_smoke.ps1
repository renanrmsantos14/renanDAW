# Copyright (C) 2026 The Suhina contributors
# SPDX-License-Identifier: GPL-3.0-or-later

# Opens the packaged programs on a real Windows, from a folder with a space and accents in its name.
# Usage: windows_smoke.ps1 -Zip renandaw-windows-x86_64.zip -Out FOLDER_FOR_THE_PICTURE
param([Parameter(Mandatory)][string]$Zip, [Parameter(Mandatory)][string]$Out)
$ErrorActionPreference = "Stop"

# From character codes: Windows PowerShell reads a script without a BOM as ANSI.
$root = Join-Path ([IO.Path]::GetTempPath()) ("Instala" + [char]0xE7 + [char]0xE3 + "o de teste")
if (Test-Path $root) { throw "$root exists already" }
Expand-Archive $Zip $root
$app = Join-Path $root "renandaw"
New-Item -ItemType Directory -Force $Out | Out-Null

function Invoke-Program([string]$Name, [int[]]$Codes) {
    $info = New-Object Diagnostics.ProcessStartInfo (Join-Path $app $Name), "--help"
    $info.UseShellExecute = $false
    $info.CreateNoWindow = $true
    $info.RedirectStandardOutput = $true
    $info.RedirectStandardError = $true
    $process = [Diagnostics.Process]::Start($info)
    $stdout = $process.StandardOutput.ReadToEndAsync()
    $stderr = $process.StandardError.ReadToEndAsync()
    if (-not $process.WaitForExit(30000)) { $process.Kill(); throw "$Name --help did not end" }
    $text = $stdout.Result + $stderr.Result
    "{0} --help: code 0x{1:x}, {2} characters" -f $Name, $process.ExitCode, $text.Length
    if ($Codes -notcontains $process.ExitCode) { throw "$Name --help ended with $($process.ExitCode): $text" }
    if ($text -notmatch "(?i)usage") { throw "$Name --help shows no usage: $text" }
}

Invoke-Program "renandaw-cli.exe" 0
Invoke-Program "renandaw-lua-runner.exe" 0, 2
Invoke-Program "renandaw-plugin-host.exe" 0, 2

function Test-App([string[]]$Options) {
    $demo = Join-Path $app "demo\demo.renandaw"
    $arguments = $Options + "`"$demo`""
    $process = Start-Process (Join-Path $app "renandaw.exe") $arguments -PassThru
    $null = $process.Handle  # Kept open, so the exit code can be read afterwards.
    Start-Sleep 15
    $process.Refresh()
    if ($process.HasExited) {
        Write-Host ("renandaw.exe {0}: ended with 0x{1:x}" -f "$Options", $process.ExitCode)
        # Without a graphics card the program ends with an error of its own; an NTSTATUS is a crash.
        if ($process.ExitCode -lt 0) { throw "renandaw.exe $Options crashed" }
        return $false
    }
    $title = $process.MainWindowTitle
    Write-Host "renandaw.exe $Options`: alive after 15 s, window '$title'"
    Add-Type -AssemblyName System.Windows.Forms, System.Drawing
    $screen = [Windows.Forms.Screen]::PrimaryScreen.Bounds
    $picture = New-Object Drawing.Bitmap $screen.Width, $screen.Height
    [Drawing.Graphics]::FromImage($picture).CopyFromScreen($screen.Location, [Drawing.Point]::Empty, $screen.Size)
    $picture.Save((Join-Path $Out "renandaw$($Options -join '').png"))
    $process.Kill()
    $process.WaitForExit()
    return $title -like "demo*renanDAW*"
}

$default = Test-App @()
$glow = Test-App @("--renderer", "glow")
if (-not ($default -or $glow)) { throw "renandaw.exe does not open the demo with either renderer" }
if (-not $default) { Write-Host "::warning::Only the glow renderer opened: this machine may have no graphics card" }
