# Build the standalone client. The original Kai installation is read-only.
[CmdletBinding()]
param(
    [string]$Kai = (Join-Path $HOME 'Downloads\Stremio Kai Cinema'),
    [string]$Destination = (Join-Path $HOME 'Downloads\Kai Native')
)
$ErrorActionPreference = 'Stop'
$target = $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($Destination)
if (Test-Path -LiteralPath $target) {throw 'Destino existente. Use uma pasta nova.'}
$source = (Resolve-Path -LiteralPath $Kai).ProviderPath
$package = @{
    'stremio-runtime.exe' = '215180104150568025CC41BA9B234B8F6C6AD4C7F75F2E55A97DE85CFB545060'
    'server.js' = 'FCC4C5E620EFFDA04C9E1D29A76AA087EC86FD08A747CDCBDCCC5BB8F0EC4818'
    'portable_config\mpv\mpv.exe' = '3AED9083A37DE3ADEBE9EC52F5221EE7EDF528F26CAE88069C9B9D7C42BCAA5A'
}
foreach ($name in $package.Keys) {
    if ((Get-FileHash -LiteralPath (Join-Path $source $name)).Hash -ne $package[$name]) {
        throw "Componente diferente da base Kai 4.8.0 verificada. Confira $name"
    }
}
& cargo build --release --locked --manifest-path (Join-Path $PSScriptRoot 'Cargo.toml') --target-dir (Join-Path $PSScriptRoot 'target')
if ($LASTEXITCODE) {throw 'Falha ao compilar o cliente.'}
$stage = Join-Path (Split-Path -Parent $target) ('kai-stage-' + [guid]::NewGuid().ToString('N'))
[void][IO.Directory]::CreateDirectory($stage)
foreach ($name in $package.Keys) {
    $dst = Join-Path $stage (Split-Path $name -Leaf)
    Copy-Item -LiteralPath (Join-Path $source $name) -Destination $dst
    if ((Get-FileHash -LiteralPath $dst).Hash -ne $package[$name]) {throw "Falha na copia de $name"}
}
foreach ($file in @('target\release\kai-native.exe','engine.cjs','player.lua','README.md','STREMIO-CORE-LICENSE.md','FONTS-LICENSE.txt','RUIDO-LICENSE.txt','..\LICENSE.md')) {
    Copy-Item -LiteralPath (Join-Path $PSScriptRoot $file) -Destination $stage
}
[IO.Directory]::Move($stage,$target)
Write-Output (Join-Path $target 'kai-native.exe')
