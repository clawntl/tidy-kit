# Installs the sample, and updates it to the one with the new name in both ways
# that updaters call an installer. It changes the computer it runs on: only for
# CI's.
param([Parameter(Mandatory)] [string] $Old, [Parameter(Mandatory)] [string] $New)
$ErrorActionPreference = 'Stop'
if (-not $env:CI) { throw 'Only on a computer of the CI.' }

function Assert($what, $ok) {
    if (-not $ok) { throw "not so: $what" }
    Write-Host "ok: $what"
}

function Invoke-Setup($program, $options) {
    $process = Start-Process $program $options -PassThru
    if (-not $process.WaitForExit(60000)) { $process.Kill(); throw "$program $options does not end" }
    if ($process.ExitCode) { throw "$program ${options}: $($process.ExitCode)" }
}

$list = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall'
$programs = "$env:LOCALAPPDATA\Programs"
$folder = "$programs\Tidy Sample"
$menu = [Environment]::GetFolderPath('Programs')
$desktop = [Environment]::GetFolderPath('Desktop')

foreach ($way in 'tidy-kit', 'Inno Setup') {
    Write-Host "--- as the updater of a version installed with $way"
    Invoke-Setup $Old '--silent --me --no-start --desktop'
    Assert 'the old one is there' (Test-Path "$folder\tidy-sample.exe")
    if ($way -eq 'tidy-kit') {
        Invoke-Setup $New "--silent --me --no-start --log=$env:RUNNER_TEMP\renamed.log"
    } else {
        Remove-Item "$list\TidySample", "$folder\setup.json", "$folder\uninstall.exe"
        $inno = "$list\{3B5A0C52-4C0B-4B6E-9A55-6E0B7C1D2F10}_is1"
        New-Item $inno | Out-Null
        Set-ItemProperty $inno InstallLocation "$folder\"
        Set-Content "$folder\unins000.exe" 'old'
        Invoke-Setup $New "/VERYSILENT /SUPPRESSMSGBOXES /NORESTART /CURRENTUSER /LOG=$env:RUNNER_TEMP\renamed.log"
        Assert 'its entry is gone' (-not (Test-Path $inno))
    }
    Assert 'the new one is in the same folder' (Test-Path "$folder\tidy-renamed.exe")
    Assert 'without the old one' (-not (Test-Path "$folder\tidy-sample.exe"))
    Assert 'there is no second folder' (-not (Test-Path "$programs\Tidy Renamed"))
    $shell = New-Object -ComObject WScript.Shell
    foreach ($place in $menu, $desktop) {
        Assert 'the shortcut has the new name' `
            ($shell.CreateShortcut("$place\Tidy Renamed.lnk").TargetPath -eq "$folder\tidy-renamed.exe")
        Assert 'and only that' (-not (Test-Path "$place\Tidy Sample.lnk"))
    }
    Assert 'Windows lists the new name' ((Get-ItemProperty "$list\TidySample").DisplayName -eq 'Tidy Renamed')
    New-Item "$env:APPDATA\TidyRenamed" -ItemType Directory -Force | Out-Null

    Invoke-Setup "$folder\uninstall.exe" '--silent'
    Assert 'the entry is gone' (-not (Test-Path "$list\TidySample"))
    Assert 'the settings are gone' (-not (Test-Path "$env:APPDATA\TidyRenamed"))
    Assert 'the shortcuts are gone' (-not (Test-Path "$menu\Tidy Renamed.lnk") -and -not (Test-Path "$desktop\Tidy Renamed.lnk"))
    foreach ($i in 1..80) { if (-not (Test-Path $folder)) { break }; Start-Sleep -Milliseconds 250 }
    Assert 'the folder is gone' (-not (Test-Path $folder))
}
