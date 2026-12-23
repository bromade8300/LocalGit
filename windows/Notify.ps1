$ErrorActionPreference='Stop'
[Windows.UI.Notifications.ToastNotificationManager, Windows.UI.Notifications, ContentType=WindowsRuntime] | Out-Null
[Windows.Data.Xml.Dom.XmlDocument, Windows.Data.Xml.Dom.XmlDocument, ContentType=WindowsRuntime] | Out-Null
$notifier=[Windows.UI.Notifications.ToastNotificationManager]::CreateToastNotifier('fr.localgit.desktop')
$seen=@{}
$profilePath=Join-Path $env:LOCALAPPDATA 'LocalGit'
if(Test-Path (Join-Path $PSScriptRoot 'use-portable-profile')) { $profilePath += '-Portable' }
$nextCheck=Get-Date
while($true){
    try{
        $session=Get-Content -LiteralPath (Join-Path $profilePath 'session')
        $port=[int]$session[0]
        $headers=@{Authorization=$session[1]}
        $state=Invoke-RestMethod -Uri "http://127.0.0.1:$port/v1/state" -Headers $headers -TimeoutSec 3 -MaximumRedirection 0
        foreach($request in $state.pending){
            $id=[long]$request.id
            if($seen[$id]){continue}
            $op=[Security.SecurityElement]::Escape($request.operation)
            $xml=New-Object Windows.Data.Xml.Dom.XmlDocument
            $xml.LoadXml("<toast activationType='protocol' launch='localgit://review/$id'><visual><binding template='ToastGeneric'><text>LocalGit · demande $id</text><text>$op · Examiner les changements dans le bureau</text></binding></visual></toast>")
            $notifier.Show([Windows.UI.Notifications.ToastNotification]::new($xml))
            $seen[$id]=$true
        }
        if((Get-Date) -ge $nextCheck){
            $nextCheck=(Get-Date).AddHours(12)
            if(Test-Path (Join-Path $PSScriptRoot 'update-source.json')){& (Join-Path $PSScriptRoot 'Update.ps1')}
        }
    }catch{
        # Reconnect after session rotation without logging the local authorization header.
        Start-Sleep -Seconds 10
    }
    Start-Sleep -Seconds 5
}
