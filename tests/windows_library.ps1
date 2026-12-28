# No live downloads, WebView, MPV or visible windows. Run under Windows PowerShell -STA.
$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot '..\portable_config\scripts\predownload\Library.ps1')

function Assert-KaiCondition {
    param([bool]$Ok, [string]$Message)
    if (!$Ok) { throw $Message }
}

$folder = Join-Path ([IO.Path]::GetTempPath()) ('kai-fixture-' + [guid]::NewGuid().ToString('N'))
[void][IO.Directory]::CreateDirectory($folder)
$created = @()
try {
    $window = New-KaiLibrary $folder 'Videos|*.mp4;*.mkv'
    $view = $window.Tag
    Assert-KaiCondition ($view.List.Items.Count -eq 0 -and !$view.Play.IsEnabled) 'Empty list must disable playback.'
    foreach ($name in 'Ação & Aventura [123456abcdef-2].mkv','Cinema.mp4.part','Zero.mp4','Ignore.exe','Ignore.txt.part') {
        $file = Join-Path $folder $name
        $created += $file
        [IO.File]::WriteAllText($file, $(if ($name -ne 'Zero.mp4') { 'sample' }))
    }
    Read-KaiFolder $view
    Assert-KaiCondition ($view.List.Items.Count -eq 3) 'Library should list only videos and partial videos.'
    Assert-KaiCondition ($view.List.SelectedItem.Title -eq 'Ação & Aventura') 'Expected first playable title without suffix.'
    Assert-KaiCondition $view.Play.IsEnabled 'Playback should be enabled.'
    $view.Search.Text = 'ACAO'
    Assert-KaiCondition ($view.List.Items.Count -eq 1 -and $view.Play.IsEnabled) 'Case and accent normalization failed.'
    $view.Search.Text = 'Cinema'
    Assert-KaiCondition ($view.List.Items.Count -eq 1 -and !$view.Play.IsEnabled) 'Partial file was playable.'
    Open-KaiSelection $view
    Assert-KaiCondition (!$view.Result -and $view.Summary.Text.Contains('retomar')) 'Missing resume hint.'
    $view.Search.Text = 'not found'
    Assert-KaiCondition ($view.Empty.Visibility -eq 'Visible' -and !$view.Play.IsEnabled) 'Search empty state.'
    $view.Search.Text = ''
    [IO.File]::Delete($created[0])
    Open-KaiSelection $view
    Assert-KaiCondition (!$view.Result -and $view.List.Items.Count -eq 2) 'A missing file was selected.'
    $target = Join-Path $folder 'Cinema.mp4'
    $created += $target
    [IO.File]::Move($created[1], $target)
    Read-KaiFolder $view
    $view.Search.Text = 'Cinema'
    Assert-KaiCondition $view.Play.IsEnabled 'Completed download not playable.'
    Open-KaiSelection $view
    Assert-KaiCondition ($view.Result -eq $target) 'Unexpected selected path.'
    Write-Output 'PASS offline library, accent-insensitive search, partial files, completion and missing media'
} finally {
    foreach ($item in $created) { [IO.File]::Delete($item) }
    [IO.Directory]::Delete($folder, $false)
}
