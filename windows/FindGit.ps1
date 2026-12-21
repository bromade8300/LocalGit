$folders = @(
    "$env:ProgramFiles\Git\cmd"
    "$env:LOCALAPPDATA\Programs\Git\cmd"
    Get-AppxPackage -Name 'OpenAI.CodexPrimaryRuntime*' |
        Sort-Object Version -Descending |
        ForEach-Object { Join-Path $_.InstallLocation 'dependencies\native\git\cmd' }
)
foreach ($folder in $folders) {
    if (Test-Path -LiteralPath (Join-Path $folder 'git.exe') -PathType Leaf) {
        $folder
        break
    }
}
