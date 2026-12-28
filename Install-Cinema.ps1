<#
.SYNOPSIS
  Build a separate portable Kai Cinema installation from the official 4.8.0 archive.
.EXAMPLE
  .\Install-Cinema.ps1 -Archive "$HOME\Downloads\Stremio-Kai_v4.8.0.7z"
#>
[CmdletBinding()]
param(
    [Parameter(Mandatory = $true)][string]$Archive,
    [string]$Destination = (Join-Path $HOME 'Downloads\Stremio Kai Cinema'),
    [string]$SevenZip = (Join-Path $env:ProgramFiles '7-Zip\7z.exe')
)
$ErrorActionPreference = 'Stop'
$expected = '12781dcc0d6a0f8d937cef17adc81400e501f29b1a29fb8e3dfc6335d6c927c9'
$zip = (Resolve-Path -LiteralPath $Archive).ProviderPath
$target = $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($Destination)
if (Test-Path -LiteralPath $target) { throw 'A pasta de destino já existe. Escolha uma nova com -Destination.' }
if (!(Test-Path -LiteralPath $SevenZip -PathType Leaf)) { throw 'Informe o caminho do 7z.exe com -SevenZip.' }
if ((Get-FileHash -LiteralPath $zip -Algorithm SHA256).Hash -ne $expected) {
    throw 'O arquivo não corresponde ao pacote original 4.8.0 do Kai.'
}
$parent = Split-Path -Parent $target
$stage = Join-Path $parent ('Kai-Install-' + [guid]::NewGuid().ToString('N'))
[void][IO.Directory]::CreateDirectory($stage)
& $SevenZip x -bso0 -bsp0 "-o$stage" -- $zip
if ($LASTEXITCODE -ne 0) { throw "O 7-Zip não conseguiu extrair o pacote em $stage." }
$app = Join-Path $stage 'Stremio Kai'
foreach ($required in 'stremio.exe','python.exe','pythonw.exe','portable_config\mpv\mpv.exe') {
    if (!(Test-Path -LiteralPath (Join-Path $app $required) -PathType Leaf)) { throw "Arquivo ausente no pacote original: $required" }
}
foreach ($subfolder in 'portable_config\webmods', 'portable_config\scripts\predownload') {
    $source = Join-Path $PSScriptRoot $subfolder
    foreach ($item in Get-ChildItem -LiteralPath $source -File -Recurse) {
        if ($item.Extension -notin '.js','.css','.py','.lua','.ps1','.xaml') { continue }
        $relative = $item.FullName.Substring($PSScriptRoot.Length+1)
        $destinationFile = Join-Path $app $relative
        [void][IO.Directory]::CreateDirectory([IO.Path]::GetDirectoryName($destinationFile))
        Copy-Item -LiteralPath $item.FullName -Destination $destinationFile -Force
        if ((Get-FileHash -LiteralPath $item.FullName).Hash -ne (Get-FileHash -LiteralPath $destinationFile).Hash) {
            throw "Falha ao conferir $relative"
        }
    }
}
Copy-Item -LiteralPath (Join-Path $PSScriptRoot 'Assistir offline.cmd') -Destination $app
[IO.Directory]::Move($app, $target)
[IO.Directory]::Delete($stage, $false)
Write-Output (Join-Path $target 'stremio.exe')
