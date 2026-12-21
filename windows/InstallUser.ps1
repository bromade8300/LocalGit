$ErrorActionPreference = 'Stop'
if (Get-Service LocalGit -ErrorAction SilentlyContinue) { throw 'Service Windows deja installe' }
$source = Join-Path $PSScriptRoot '..\target\delivery'
$hash = & "$PSScriptRoot\BuildHash.ps1"
if ($hash -ne (Get-Content "$source\build.sha256" -Raw).Trim()) { throw 'Relancer build.cmd' }
$bin = Join-Path $env:LOCALAPPDATA 'Programs\LocalGit'
New-Item -ItemType Directory -Path $bin -Force | Out-Null
foreach ($file in 'localgit-service.exe','localgit-desktop.exe','localgit-mcp.exe','Notify.ps1','FindGit.ps1','LaunchUser.ps1') {
    $from = if ($file.EndsWith('.exe')) { Join-Path $source $file } else { Join-Path $PSScriptRoot $file }
    $to = Join-Path $bin $file
    $expected = (Get-FileHash -LiteralPath $from).Hash
    if ((Test-Path -LiteralPath $to) -and (Get-FileHash -LiteralPath $to).Hash -eq $expected) { continue }
    Copy-Item -LiteralPath $from -Destination $to -Force
    if ((Get-FileHash -LiteralPath $to).Hash -ne $expected) { throw $file }
}
$ps = "$env:SystemRoot\System32\WindowsPowerShell\v1.0\powershell.exe"
$arguments = '-NoProfile -WindowStyle Hidden -File "' + $bin + '\LaunchUser.ps1"'
$shell = New-Object -ComObject WScript.Shell
$link = $shell.CreateShortcut((Join-Path ([Environment]::GetFolderPath('Programs')) 'LocalGit.lnk'))
$link.TargetPath = $ps
$link.Arguments = $arguments
$link.IconLocation = "$bin\localgit-desktop.exe,0"
$link.WorkingDirectory = $bin
$link.Save()
$startup = $shell.CreateShortcut((Join-Path ([Environment]::GetFolderPath('Startup')) 'LocalGit.lnk'))
$startup.TargetPath = $ps
$startup.Arguments = "$arguments -Background"
$startup.WorkingDirectory = $bin
$startup.IconLocation = "$bin\localgit-desktop.exe,0"
$startup.WindowStyle = 7
$startup.Save()
$protocol = 'HKCU:\Software\Classes\localgit'
New-Item -Path "$protocol\shell\open\command" -Force | Out-Null
Set-Item -Path $protocol -Value 'URL:LocalGit'
New-ItemProperty -Path $protocol -Name 'URL Protocol' -Value '' -Force | Out-Null
Set-Item -Path "$protocol\shell\open\command" -Value ('"'+$bin+'\localgit-desktop.exe" "%1"')
$app = 'HKCU:\Software\Classes\AppUserModelId\fr.localgit.desktop'
New-Item -Path $app -Force | Out-Null
New-ItemProperty -Path $app -Name DisplayName -Value 'LocalGit' -Force | Out-Null
Write-Output $bin
