# Installs the sample app, updates it, and removes it, for the user and for
# all users. It changes the computer it runs on: only for CI's.
param([Parameter(Mandatory)] [string] $Setup)
$ErrorActionPreference = 'Stop'
if (-not $env:CI) { throw 'Only on a computer of the CI.' }

$list = 'Software\Microsoft\Windows\CurrentVersion\Uninstall'
$env:TIDY_SAMPLE_LOG = "$env:RUNNER_TEMP\started.txt"

function Assert($what, $ok) {
    if (-not $ok) { throw "not so: $what" }
    Write-Host "ok: $what"
}

# Waits for the program, and compares its exit code.
function Invoke-Setup($program, $options, $code = 0) {
    $process = Start-Process $program $options -PassThru
    if (-not $process.WaitForExit(60000)) { $process.Kill(); throw "$program $options does not end" }
    if ($process.ExitCode -ne $code) {
        if (Test-Path "$env:RUNNER_TEMP\setup.log") { Get-Content "$env:RUNNER_TEMP\setup.log" }
        throw "$program ${options}: $($process.ExitCode), not $code"
    }
}

function Wait-Until($what, [scriptblock] $test) {
    foreach ($i in 1..80) { if (& $test) { break }; Start-Sleep -Milliseconds 250 }
    Assert $what (& $test)
}

foreach ($all in $false, $true) {
    $root = if ($all) { 'HKLM:' } else { 'HKCU:' }
    $who = if ($all) { '/ALLUSERS' } else { '/CURRENTUSER' }
    $folder = if ($all) { "$env:ProgramFiles\Tidy Sample" } else { "$env:LOCALAPPDATA\Programs\Tidy Sample" }
    $menu = [Environment]::GetFolderPath($(if ($all) { 'CommonPrograms' } else { 'Programs' }))
    $program = "$folder\tidy-sample.exe"
    Write-Host "--- $who"
    Remove-Item $env:TIDY_SAMPLE_LOG -ErrorAction SilentlyContinue

    Invoke-Setup $Setup "/VERYSILENT /SUPPRESSMSGBOXES /NORESTART $who /LOG=$env:RUNNER_TEMP\setup.log"
    Assert 'the program is there' (Test-Path $program)
    Assert 'its files too' (Test-Path "$folder\extra\note.txt")
    if (-not $all) { Wait-Until 'it was started' { Test-Path $env:TIDY_SAMPLE_LOG } }
    $shell = New-Object -ComObject WScript.Shell
    Assert 'the Start menu has it' ($shell.CreateShortcut("$menu\Tidy Sample.lnk").TargetPath -eq $program)
    $entry = Get-ItemProperty "$root\$list\TidySample"
    Assert 'Windows lists it' ($entry.DisplayName -eq 'Tidy Sample' -and $entry.DisplayVersion -eq '1.0.0')
    Assert 'the uninstaller has no app in it' `
        ((Get-Item "$folder\uninstall.exe").Length -lt (Get-Item $Setup).Length - 100kb)

    # As if Inno Setup had installed it: that is taken over.
    $inno = "$root\$list\{3B5A0C52-4C0B-4B6E-9A55-6E0B7C1D2F10}_is1"
    Remove-Item "$root\$list\TidySample"
    New-Item $inno | Out-Null
    Set-ItemProperty $inno InstallLocation "$folder\"
    Set-ItemProperty $inno DisplayVersion '0.9.0'
    Set-Content "$folder\unins000.exe" 'old'

    # The app is running, and closes a little later.
    $running = [Threading.Mutex]::new($false, 'TidySample.Running')
    $second = Start-Process $Setup '/VERYSILENT /NOSTART' -PassThru
    Start-Sleep 2
    Assert 'the installer waits for the app' (-not $second.HasExited)
    $running.Dispose()
    Assert 'and goes on' ($second.WaitForExit(60000) -and $second.ExitCode -eq 0)
    Assert 'the old entry is gone' (-not (Test-Path $inno))
    Assert 'the new one is there' (Test-Path "$root\$list\TidySample")
    Assert 'the old uninstaller is gone' (-not (Test-Path "$folder\unins000.exe"))

    Set-Content "$folder\mine.txt" 'mine'
    Invoke-Setup "$folder\uninstall.exe" '/VERYSILENT'
    Assert 'the program is gone' (-not (Test-Path $program))
    Assert 'the entry is gone' (-not (Test-Path "$root\$list\TidySample"))
    Assert 'the shortcut is gone' (-not (Test-Path "$menu\Tidy Sample.lnk"))
    Wait-Until 'the uninstaller is gone' { -not (Test-Path "$folder\uninstall.exe") }
    Start-Sleep 1
    Assert 'the user''s own file is still there' (Test-Path "$folder\mine.txt")
    Remove-Item -Recurse $folder

    Invoke-Setup $Setup "/VERYSILENT /NOSTART $who"
    Invoke-Setup "$folder\uninstall.exe" '/VERYSILENT'
    Wait-Until 'nothing is left' { -not (Test-Path $folder) }
}
