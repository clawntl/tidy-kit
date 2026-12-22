# Installs the system sample, updates it, and removes it. It changes the
# computer it runs on: only for CI's.
param([Parameter(Mandatory)] [string] $Setup)
$ErrorActionPreference = 'Stop'
if (-not $env:CI) { throw 'Only on a computer of the CI.' }

function Assert($what, $ok) {
    if (-not $ok) { throw "not so: $what" }
    Write-Host "ok: $what"
}

function Invoke-Setup($program, $options, $code = 0) {
    $process = Start-Process $program $options -PassThru
    if (-not $process.WaitForExit(60000)) { $process.Kill(); throw "$program $options does not end" }
    if ($process.ExitCode -ne $code) {
        if (Test-Path "$env:RUNNER_TEMP\setup.log") { Get-Content "$env:RUNNER_TEMP\setup.log" }
        throw "$program ${options}: $($process.ExitCode), not $code"
    }
}

$folder = "$env:ProgramFiles\Tidy System Sample"
$files = "$env:windir\System32\tidy-sample-part.dll", "$env:windir\SysWOW64\tidy-sample-part.dll"
$home64 = 'HKLM:\Software\TidyVendor\Sample'
$home32 = 'HKLM:\Software\WOW6432Node\TidyVendor\Sample'
$other = 'HKLM:\Software\Microsoft\Windows\CurrentVersion\Uninstall\TidyOther'
$log = "--log=$env:RUNNER_TEMP\setup.log"
# Where the sample writes its options.
$calls = "$env:RUNNER_TEMP\calls.txt"
[Environment]::SetEnvironmentVariable('TIDY_SAMPLE_CALLS', $calls)

Invoke-Setup $Setup "--silent --me $log" 1
Assert 'it is for all users only' (-not (Test-Path $folder))

New-Item $other | Out-Null
Set-ItemProperty $other DisplayName 'Tidy Other 10'
Invoke-Setup $Setup "--silent --no-start $log" 1
Assert 'the other program stops it' (-not (Test-Path $folder) -and -not (Test-Path $files[0]))
Assert 'and stays' (Test-Path $other)

Set-Content $files[0] 'theirs'
Invoke-Setup $Setup "--silent --no-start --replace $log" 1
Assert 'a file of another program stays' ((Get-Content $files[0]) -eq 'theirs')
Remove-Item $files[0]

Set-Content $calls $null
Invoke-Setup $Setup "--silent --no-start --replace-settings $log"
Assert 'the remover was called' ((Get-Content $calls) -contains '--remove --settings')
Assert 'the files are there' ((Test-Path $files[0]) -and (Test-Path $files[1]))
Assert 'each in its folder' ((Get-Content $files[1]) -match '32-bit')
Assert 'the values are there' ((Get-ItemProperty $home64).Home -eq $folder -and (Get-ItemProperty $home32).Version -eq '1.0')
Remove-Item $other

# An update, while a program uses one of the files.
$held = [IO.File]::Open($files[0], 'Open', 'Read', 'Read, Delete')
Set-Content $calls $null
Invoke-Setup $Setup "--silent --no-start $log"
Assert 'the program was told to quit' ((Get-Content $calls) -contains '--quit')
Assert 'the file is there' (Test-Path $files[0])
$held.Dispose()

# Somebody else uses the key too.
Set-ItemProperty $home32 Theirs 'x'
Set-Content $calls $null
Invoke-Setup "$folder\uninstall.exe" '--silent'
Assert 'it could clean up' ((Get-Content $calls) -contains '--remove')
Assert 'the files are gone' (-not (Test-Path $files[0]) -and -not (Test-Path $files[1]))
Assert 'the key is gone, and the one above' (-not (Test-Path 'HKLM:\Software\TidyVendor'))
Assert 'a value of others stays' ((Get-ItemProperty $home32).Theirs -eq 'x')
Assert 'without ours' (-not (Get-ItemProperty $home32).Version)
Remove-Item 'HKLM:\Software\WOW6432Node\TidyVendor' -Recurse
