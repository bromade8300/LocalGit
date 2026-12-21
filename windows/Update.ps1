[CmdletBinding()]
param([switch]$Install)
$ErrorActionPreference='Stop'
$config=Get-Content -LiteralPath (Join-Path $PSScriptRoot 'update-source.json') -Raw | ConvertFrom-Json
$uri=[uri]$config.uri
if($uri.Scheme -ne 'https' -or !$config.publicKey){throw 'Source HTTPS et clé publique RSA obligatoires.'}
$dir=Join-Path $env:LOCALAPPDATA 'LocalGit\updates'
New-Item -ItemType Directory -Path $dir -Force | Out-Null
$payload=Join-Path $dir 'LocalGit.zip'
$signature="$payload.sig"
if(!$Install){
    Invoke-WebRequest -UseBasicParsing -Uri $uri -OutFile $payload -MaximumRedirection 0
    Invoke-WebRequest -UseBasicParsing -Uri ($uri.AbsoluteUri+'.sig') -OutFile $signature -MaximumRedirection 0
}
$rsa=[Security.Cryptography.RSACryptoServiceProvider]::new()
try{
    $rsa.PersistKeyInCsp=$false
    $rsa.FromXmlString($config.publicKey)
    $bytes=[IO.File]::ReadAllBytes($payload)
    if(!$rsa.VerifyData($bytes,'SHA256',[IO.File]::ReadAllBytes($signature))){throw 'Signature de mise à jour invalide.'}
}finally{$rsa.Dispose()}
if(!$Install){Write-Output 'Mise à jour vérifiée. Installation non autorisée.';return}
if((Read-Host 'Installer cette version et redémarrer le service ? Saisir INSTALLER') -cne 'INSTALLER'){return}
if(Get-Process -Name localgit-desktop,localgit-mcp -ErrorAction SilentlyContinue){throw 'Fermer le bureau et les clients MCP.'}
$staging=Join-Path $PSScriptRoot ([guid]::NewGuid().ToString())
New-Item -ItemType Directory -Path $staging | Out-Null
$archive=Join-Path $staging 'update.zip'
[IO.File]::WriteAllBytes($archive,$bytes)
Expand-Archive -LiteralPath $archive -DestinationPath $staging
& (Join-Path $staging 'Install.ps1') -VerifyOnly
Stop-Service -Name LocalGit
(Get-Service -Name LocalGit).WaitForStatus('Stopped',[TimeSpan]::FromMinutes(5))
& (Join-Path $staging 'Install.ps1') -Update
