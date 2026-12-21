param([switch]$Background)
$ErrorActionPreference = 'Stop'
$env:LOCALGIT_PORTABLE = '1'
if (!(Get-Command git.exe -ErrorAction SilentlyContinue)) {
    $folder = & "$PSScriptRoot\FindGit.ps1"
    if (!$folder) { throw 'Git introuvable' }
    $env:Path = "$folder;$env:Path"
}
& "$PSScriptRoot\localgit-mcp.exe" --ensure
if ($LASTEXITCODE) { throw 'Service LocalGit indisponible' }
if ($Background) {
    & "$PSScriptRoot\Notify.ps1"
} else {
    Start-Process -FilePath "$PSScriptRoot\localgit-desktop.exe" -WorkingDirectory $PSScriptRoot
}
