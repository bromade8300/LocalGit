$ErrorActionPreference = 'Stop'
Set-Location -LiteralPath "$PSScriptRoot\.."
$inputs = 'Cargo.toml','Cargo.lock','package.json','package-lock.json','index.html','vite.config.ts','build.cmd',
          'src','public','client','desktop','service','mcp'
$files = Get-ChildItem -LiteralPath $inputs -File -Recurse |
    Where-Object { $_.FullName -notlike "$PWD\desktop\gen\*" } |
    Sort-Object FullName
$sha = [Security.Cryptography.SHA256]::Create()
$lines = foreach ($file in $files) {
    $hash = [BitConverter]::ToString($sha.ComputeHash([IO.File]::ReadAllBytes($file.FullName)))
    "$hash $($file.FullName.Substring($PWD.Path.Length))"
}

try {
    $bytes = [Text.Encoding]::UTF8.GetBytes(($lines -join "`n"))
    [BitConverter]::ToString($sha.ComputeHash($bytes)).Replace('-', '')
} finally {
    $sha.Dispose()
}

