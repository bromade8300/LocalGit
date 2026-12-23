$ErrorActionPreference = 'Stop'
$bin = 'D:\Logiciels\LocalGit'
$sessionId = (Get-Process -Id $PID).SessionId
function Get-SessionProcess($name) {
    Get-Process -Name $name -ErrorAction SilentlyContinue | Where-Object SessionId -eq $sessionId
}
try {
    $service = Get-Service LocalGit
    if ($service.Status -eq 'Stopped' -and !(Get-Process localgit-service -ErrorAction SilentlyContinue)) {
        $env:LOCALGIT_ROOT = Join-Path $env:USERPROFILE 'LocalGit'
        $gitDir = & "$bin\FindGit.ps1"
        if ($gitDir) { $env:Path = "$gitDir;$env:Path" }
        Start-Process "$bin\localgit-service.exe" -ArgumentList '--console' -WorkingDirectory $bin -WindowStyle Hidden
        Start-Sleep -Seconds 1
    }
    & "$bin\localgit-mcp.exe" --ensure | Out-Null
    if ($LASTEXITCODE) { throw 'Serveur LocalGit indisponible' }
    $client = Get-SessionProcess localgit-desktop | Select-Object -First 1
    if (!$client) {
        Start-Process "$bin\localgit-desktop.exe" -WorkingDirectory $bin
    } else {
        Add-Type @"
using System;
using System.Runtime.InteropServices;
public class LocalGitWindow {
    delegate bool Callback(IntPtr h, IntPtr data);
    [DllImport("user32.dll")] static extern bool EnumWindows(Callback callback, IntPtr data);
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
    [DllImport("user32.dll", CharSet=CharSet.Unicode)] static extern int GetWindowText(IntPtr h, System.Text.StringBuilder text, int length);
    [DllImport("user32.dll")] static extern bool ShowWindowAsync(IntPtr h, int cmd);
    [DllImport("user32.dll")] static extern bool SetForegroundWindow(IntPtr h);
    public static void Restore(uint id) {
        EnumWindows(delegate(IntPtr h, IntPtr data) {
            uint pid;
            GetWindowThreadProcessId(h, out pid);
            if (pid != id) return true;
            var title = new System.Text.StringBuilder(256);
            GetWindowText(h, title, title.Capacity);
            if (!title.ToString().StartsWith("LocalGit · Bureau")) return true;
            ShowWindowAsync(h, 9);
            SetForegroundWindow(h);
            return false;
        }, IntPtr.Zero);
    }
}
"@
        [LocalGitWindow]::Restore($client.Id)
    }
} catch {
    (New-Object -ComObject WScript.Shell).Popup($_.Exception.Message,15,'LocalGit',16) | Out-Null
    exit 1
}

