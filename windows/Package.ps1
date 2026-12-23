[CmdletBinding()]
param()
$ErrorActionPreference='Stop'
$root=Split-Path -Parent $PSScriptRoot
$target=Join-Path $root 'target'
$bundle=Join-Path $target ('package-'+[guid]::NewGuid().ToString())
New-Item -ItemType Directory -Path $bundle | Out-Null
foreach($name in 'service','desktop','mcp'){
    Copy-Item -LiteralPath (Join-Path $target "release\localgit-$name.exe") -Destination $bundle
}
foreach($file in 'Bureau.cmd','Install.ps1','Notify.ps1','Update.ps1','FindGit.ps1'){
    Copy-Item -LiteralPath (Join-Path $PSScriptRoot $file) -Destination $bundle
}
$hashes=@{}
Get-ChildItem -LiteralPath $bundle -File | ForEach-Object {$hashes[$_.Name]=(Get-FileHash -LiteralPath $_.FullName).Hash}
$hashes | ConvertTo-Json | Set-Content -Encoding UTF8 -LiteralPath (Join-Path $bundle 'sha256.json')
& (Join-Path $bundle 'Install.ps1') -VerifyOnly
$zip=Join-Path $target 'LocalGit-Windows-x64.zip'
Compress-Archive -Path "$bundle\*" -DestinationPath $zip -Force
Get-Item -LiteralPath $zip | Select-Object FullName,Length
Get-FileHash -LiteralPath $zip
