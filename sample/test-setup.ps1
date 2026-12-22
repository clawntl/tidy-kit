# Installs the sample app, updates it, and removes it, for the user and for
# all users. It changes the computer it runs on: only for CI's.
param([Parameter(Mandatory)] [string] $Setup)
$ErrorActionPreference = 'Stop'
if (-not $env:CI) { throw 'Only on a computer of the CI.' }

$list = 'Software\Microsoft\Windows\CurrentVersion\Uninstall'
$user = [Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()
$admin = $user.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)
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
    $who = if ($all) { '--everyone' } else { '--me' }
    $folder = if ($all) { "$env:ProgramFiles\Tidy Sample" } else { "$env:LOCALAPPDATA\Programs\Tidy Sample" }
    $menu = [Environment]::GetFolderPath($(if ($all) { 'CommonPrograms' } else { 'Programs' }))
    $program = "$folder\tidy-sample.exe"
    Write-Host "--- $who"
    Remove-Item $env:TIDY_SAMPLE_LOG -ErrorAction SilentlyContinue

    Invoke-Setup $Setup "--silent $who --log=$env:RUNNER_TEMP\setup.log"
    Assert 'the program is there' (Test-Path $program)
    Assert 'its files too' (Test-Path "$folder\extra\note.txt")
    # An administrator's installer lets Explorer start the app, so that it is
    # not one too: then it does not know where to write this file.
    if ($admin) { Write-Host 'not checked: whether it was started' }
    elseif (-not $all) { Wait-Until 'it was started' { Test-Path $env:TIDY_SAMPLE_LOG } }
    $shell = New-Object -ComObject WScript.Shell
    Assert 'the Start menu has it' ($shell.CreateShortcut("$menu\Tidy Sample.lnk").TargetPath -eq $program)
    $entry = Get-ItemProperty "$root\$list\TidySample"
    Assert 'Windows lists it' ($entry.DisplayName -eq 'Tidy Sample' -and $entry.DisplayVersion -eq '1.0.0')
    # The packed sample has 70 kB.
    Assert 'the uninstaller has no app in it' `
        ((Get-Item "$folder\uninstall.exe").Length -lt (Get-Item $Setup).Length - 40kb)

    # As if Inno Setup had installed it: that is taken over.
    $inno = "$root\$list\{3B5A0C52-4C0B-4B6E-9A55-6E0B7C1D2F10}_is1"
    Remove-Item "$root\$list\TidySample"
    New-Item $inno | Out-Null
    Set-ItemProperty $inno InstallLocation "$folder\"
    Set-ItemProperty $inno DisplayVersion '0.9.0'
    Set-Content "$folder\unins000.exe" 'old'

    # The app is running, and closes a little later.
    $running = [Threading.Mutex]::new($false, 'TidySample.Running')
    $second = Start-Process $Setup '--silent --no-start' -PassThru
    Start-Sleep 2
    Assert 'the installer waits for the app' (-not $second.HasExited)
    $running.Dispose()
    Assert 'and goes on' ($second.WaitForExit(60000) -and $second.ExitCode -eq 0)
    Assert 'the old entry is gone' (-not (Test-Path $inno))
    Assert 'the new one is there' (Test-Path "$root\$list\TidySample")
    Assert 'the old uninstaller is gone' (-not (Test-Path "$folder\unins000.exe"))

    $target = if ($all) { 'Machine' } else { 'User' }
    function In-Path { [Environment]::GetEnvironmentVariable('Path', $target) -split ';' -contains $folder }
    Assert 'its folder is in PATH' (In-Path)
    $before = [Environment]::GetEnvironmentVariable('Path', $target)

    # What the app and its user leave behind.
    Set-Content "$folder\mine.txt" 'mine'
    foreach ($base in $env:APPDATA, $env:LOCALAPPDATA) {
        New-Item "$base\TidySample\deep" -ItemType Directory | Out-Null
        Set-Content "$base\TidySample\deep\settings.json" '{}'
    }
    New-Item 'HKCU:\Software\TidySample\Window' -Force | Out-Null
    $run = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
    if (-not (Test-Path $run)) { New-Item $run -Force | Out-Null }
    Set-ItemProperty $run TidySample "`"$program`" --tray"
    Set-ItemProperty $run Other 'C:\other.exe'

    Invoke-Setup "$folder\uninstall.exe" '--nonsense --silent' 1
    Assert 'an unknown option does nothing' (Test-Path $program)
    Invoke-Setup "$folder\uninstall.exe" '--silent'
    Assert 'the entry is gone' (-not (Test-Path "$root\$list\TidySample"))
    Assert 'the shortcut is gone' (-not (Test-Path "$menu\Tidy Sample.lnk"))
    Assert 'its folder is not in PATH' (-not (In-Path))
    $after = [Environment]::GetEnvironmentVariable('Path', $target)
    Assert 'the rest of PATH is' ("$after;$folder".TrimStart(';') -eq $before)
    Assert 'the settings are gone' (-not (Test-Path "$env:APPDATA\TidySample") -and -not (Test-Path "$env:LOCALAPPDATA\TidySample"))
    Assert 'the registry key is gone' (-not (Test-Path 'HKCU:\Software\TidySample'))
    $values = (Get-Item $run).Property
    Assert 'only its own start entry is gone' ($values -notcontains 'TidySample' -and $values -contains 'Other')
    Remove-ItemProperty $run Other
    Wait-Until 'the folder is gone, with everything in it' { -not (Test-Path $folder) }
}
