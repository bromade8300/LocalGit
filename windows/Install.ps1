#Requires -Version 5.1
[CmdletBinding()]
param(
    [string]$Root = (Join-Path $env:USERPROFILE 'LocalGit'),
    [switch]$VerifyOnly,
    [switch]$Update
)
$ErrorActionPreference = 'Stop'
$identity = [Security.Principal.WindowsIdentity]::GetCurrent()
$principal = [Security.Principal.WindowsPrincipal]::new($identity)
$bin = Join-Path $env:ProgramFiles 'LocalGit'
$files = 'localgit-service.exe','localgit-desktop.exe','localgit-mcp.exe','Notify.ps1','Update.ps1','Bureau.cmd'
$manifest = Get-Content -LiteralPath (Join-Path $PSScriptRoot 'sha256.json') -Raw | ConvertFrom-Json
foreach($file in $files){
    $path = Join-Path $PSScriptRoot $file
    if((Get-FileHash -LiteralPath $path -Algorithm SHA256).Hash -ne $manifest.$file){throw "Fichier incorrect : $file"}
}
if($VerifyOnly){Write-Output 'LocalGit : intégrité du paquet vérifiée.';return}
if(-not $principal.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)){throw 'Ouvrir PowerShell avec élévation sous le compte utilisateur cible.'}
if($identity.IsSystem -or $identity.IsAnonymous){throw 'Compte interactif requis.'}
$existing = Get-Service -Name LocalGit -ErrorAction SilentlyContinue
if($existing -and !$Update){throw 'Service déjà installé. Utiliser Update.ps1.'}
if($Update){
    if(!$existing -or $existing.Status -ne 'Stopped'){throw 'Arrêter le service après la fin des opérations.'}
    if(Get-Process -Name localgit-desktop,localgit-mcp -ErrorAction SilentlyContinue){throw 'Fermer le bureau et les adaptateurs MCP avant mise à jour.'}
}else{
    $credential = Get-Credential -UserName $identity.Name -Message 'Compte Windows pour LocalGit. Le droit Ouvrir une session en tant que service est requis.'
    if(!$credential -or $credential.UserName -ne $identity.Name){throw 'Utiliser le même compte pour le service et le bureau.'}
    $Root = [IO.Path]::GetFullPath($Root)
    if($Root -notmatch '^[A-Za-z]:\\' -or $Root.Length -le 3){throw 'Choisir un dossier local sous un volume Windows.'}
    New-Item -ItemType Directory -Path $Root -Force | Out-Null
}
New-Item -ItemType Directory -Path $bin -Force | Out-Null
foreach($file in $files){Copy-Item -LiteralPath (Join-Path $PSScriptRoot $file) -Destination (Join-Path $bin $file) -Force}
if(!$Update){
    $cmd = '"'+(Join-Path $bin 'localgit-service.exe')+'" --root "'+$Root.TrimEnd('\')+'"'
    New-Service -Name LocalGit -BinaryPathName $cmd -StartupType Automatic -Credential $credential -DisplayName 'LocalGit' | Out-Null
    $sddl = (& "$env:SystemRoot\System32\sc.exe" sdshow LocalGit | Where-Object {$_ -match '^D:'}) -join ''
    if($LASTEXITCODE -ne 0 -or !$sddl){throw 'Descripteur du service inaccessible.'}
    $entry = '(A;;CCLCRP;;;'+$identity.User.Value+')'
    $parts = $sddl -split '(?=S:)'
    $acl = $parts[0]+$entry+($parts | Select-Object -Skip 1)
    & "$env:SystemRoot\System32\sc.exe" sdset LocalGit $acl
    if($LASTEXITCODE -ne 0){throw 'Droit de démarrage du service non accordé.'}
}
Start-Service -Name LocalGit
$protocol = 'HKCU:\Software\Classes\localgit'
New-Item -Path "$protocol\shell\open\command" -Force | Out-Null
Set-Item -Path $protocol -Value 'URL:LocalGit'
New-ItemProperty -Path $protocol -Name 'URL Protocol' -Value '' -Force | Out-Null
Set-Item -Path "$protocol\shell\open\command" -Value ('"'+(Join-Path $bin 'localgit-desktop.exe')+'" "%1"')
$app = 'HKCU:\Software\Classes\AppUserModelId\fr.localgit.desktop'
New-Item -Path $app -Force | Out-Null
New-ItemProperty -Path $app -Name DisplayName -Value 'LocalGit' -Force | Out-Null
$watcher = 'powershell.exe -NoProfile -WindowStyle Hidden -File "'+(Join-Path $bin 'Notify.ps1')+'"'
New-ItemProperty -Path 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run' -Name LocalGitNotifications -Value $watcher -Force | Out-Null
$shell=New-Object -ComObject WScript.Shell
$link=$shell.CreateShortcut((Join-Path ([Environment]::GetFolderPath('Programs')) 'LocalGit.lnk'))
$link.TargetPath=Join-Path $bin 'Bureau.cmd'
$link.WorkingDirectory=$bin
$link.Save()
Write-Output 'Service LocalGit démarré. Notifications actives à la prochaine ouverture de session.'
