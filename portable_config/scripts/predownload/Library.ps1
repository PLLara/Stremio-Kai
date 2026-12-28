# Native offline library for Windows PowerShell 5.1. The WebView never gets the file list.
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName PresentationFramework

function Get-KaiDownloads {
    param([string]$Directory, [string[]]$Types)
    $culture = [Globalization.CultureInfo]::GetCultureInfo('pt-BR')
    foreach ($file in Get-ChildItem -LiteralPath $Directory -File | Sort-Object LastWriteTimeUtc -Descending) {
        $partial = $file.Extension -eq '.part'
        $name = if ($partial) { $file.BaseName } else { $file.Name }
        $extension = [IO.Path]::GetExtension($name).TrimStart('.')
        if ($extension -notin $Types) { continue }
        $label = [IO.Path]::GetFileNameWithoutExtension($name) -replace ' \[[0-9a-f]{12}-\d+\]$', ''
        $size = if ($file.Length -ge 1GB) {
            ($file.Length / 1GB).ToString('N1', $culture) + ' GB'
        } else {
            ($file.Length / 1MB).ToString('N1', $culture) + ' MB'
        }
        [pscustomobject]@{
            Title = $label
            Details = $size + '   ·   ' + $extension.ToUpperInvariant() + '   ·   ' + $file.LastWriteTime.ToString('dd/MM/yyyy')
            Incomplete = $partial -or $file.Length -eq 0
            Path = $file.FullName
        }
    }
}

function Update-KaiSelection {
    param($View)
    $item = $View.List.SelectedItem
    $View.Play.IsEnabled = $null -ne $item -and !$item.Incomplete
    if ($item -and $item.Incomplete) {
        $View.Summary.Text = 'Para retomar, abra o mesmo vídeo no Kai e selecione Baixar.'
    } else {
        $View.Summary.Text = $View.CountLabel
    }
}

function Update-KaiFilms {
    param($View)
    $previous = $View.List.SelectedItem.Path -replace '\.part$', ''
    $query = $View.Search.Text.Trim()
    $compare = [Globalization.CultureInfo]::GetCultureInfo('pt-BR').CompareInfo
    $options = [Globalization.CompareOptions]'IgnoreCase,IgnoreNonSpace'
    $matchesFound = @($View.Items | Where-Object { $compare.IndexOf($_.Title, $query, $options) -ge 0 })
    $count = $matchesFound.Length
    $incomplete = @($matchesFound | Where-Object { $_.Incomplete }).Count
    $ready = $count - $incomplete
    $View.CountLabel = if ($ready -eq 1) { '1 vídeo pronto' } else { "$ready vídeos prontos" }
    if ($incomplete) {
        $View.CountLabel += if ($incomplete -eq 1) { ' e 1 incompleto' } else { " e $incomplete incompletos" }
    }
    $View.List.ItemsSource = $matchesFound
    $View.Empty.Visibility = if ($count) { 'Collapsed' } else { 'Visible' }
    if (!$count) {
        $View.Empty.Text = if ($query) { 'Nenhum vídeo encontrado. Tente outro título.' } else {
            'Seus downloads vão aparecer aqui. Para começar, abra um torrent no player do Kai e escolha Baixar.'
        }
    } else {
        $pick = $matchesFound | Where-Object { ($_.Path -replace '\.part$', '') -eq $previous } | Select-Object -First 1
        if (!$pick) { $pick = $matchesFound | Where-Object { !$_.Incomplete } | Select-Object -First 1 }
        if (!$pick) { $pick = $matchesFound[0] }
        $View.List.SelectedItem = $pick
    }
    Update-KaiSelection $View
}

function Read-KaiFolder {
    param($View)
    try {
        $View.Items = @(Get-KaiDownloads $View.Directory $View.Types)
        Update-KaiFilms $View
        $View.Refresh.IsEnabled = $View.Window.IsActive -and ($View.Items.Incomplete -contains $true)
    } catch [IO.IOException], [UnauthorizedAccessException] {
        $View.Refresh.Stop()
        $View.Summary.Text = 'Pasta indisponível. Pressione F5 para tentar novamente.'
    }
}

function Open-KaiSelection {
    param($View)
    $item = $View.List.SelectedItem
    if (!$item -or $item.Incomplete) { return }
    if (!(Test-Path -LiteralPath $item.Path -PathType Leaf)) {
        Read-KaiFolder $View
        $View.Summary.Text = 'O arquivo mudou de lugar. Escolha outro vídeo.'
        return
    }
    $View.Result = $item.Path
    $View.Window.Close()
}

function New-KaiLibrary {
    param([string]$Directory, [string]$Filter)
    $xml = [IO.File]::ReadAllText((Join-Path $PSScriptRoot 'Library.xaml'))
    $window = [Windows.Markup.XamlReader]::Parse($xml)
    $view = @{
        Window = $window
        Search = $window.FindName('Search')
        Play = $window.FindName('Play')
        Summary = $window.FindName('Summary')
        Empty = $window.FindName('EmptyState')
        List = $window.FindName('Films')
        Directory = $Directory
        Filter = $Filter
        Types = ($Filter.Split('|')[1].Replace('*.', '') -split ';')
    }
    $window.Tag = $view
    # Only refresh while a partial download is visible in the active window.
    $view.Refresh = New-Object Windows.Threading.DispatcherTimer
    $view.Refresh.Tag = $view
    $view.Refresh.Interval = [TimeSpan]::FromSeconds(5)
    $view.Refresh.Add_Tick({ Read-KaiFolder $this.Tag })
    $window.Add_Deactivated({ $this.Tag.Refresh.Stop() })
    $window.Add_Closed({ $this.Tag.Refresh.Stop() })
    $window.Width = [Math]::Min($window.Width, [Windows.SystemParameters]::WorkArea.Width)
    $window.Height = [Math]::Min($window.Height, [Windows.SystemParameters]::WorkArea.Height)
    $view.Search.Add_TextChanged({ Update-KaiFilms ([Windows.Window]::GetWindow($this).Tag) })
    $view.List.Add_SelectionChanged({ Update-KaiSelection ([Windows.Window]::GetWindow($this).Tag) })
    $view.Play.Add_Click({ Open-KaiSelection ([Windows.Window]::GetWindow($this).Tag) })
    $view.List.Add_MouseDoubleClick({
        param($sender, $event)
        $row = [Windows.Controls.ItemsControl]::ContainerFromElement($sender, $event.OriginalSource)
        if ($row -is [Windows.Controls.ListBoxItem]) { Open-KaiSelection ([Windows.Window]::GetWindow($sender).Tag) }
    })
    $window.FindName('Browse').Add_Click({
        $owner = [Windows.Window]::GetWindow($this)
        $dialog = New-Object Microsoft.Win32.OpenFileDialog
        $dialog.Title = 'Escolher outro vídeo'
        $dialog.InitialDirectory = $owner.Tag.Directory
        $dialog.Filter = $owner.Tag.Filter
        if ($dialog.ShowDialog($owner)) {
            $owner.Tag.Result = $dialog.FileName
            $owner.Close()
        }
    })
    $window.FindName('Folder').Add_Click({
        $state = [Windows.Window]::GetWindow($this).Tag
        try { Invoke-Item -LiteralPath $state.Directory }
        catch { $state.Summary.Text = 'Não foi possível abrir a pasta de vídeos.' }
    })
    $window.Add_PreviewKeyDown({
        param($sender, $event)
        $state = $sender.Tag
        if ($event.Key -eq 'Escape') {
            $event.Handled = $true
            $sender.Close()
        } elseif ($event.Key -eq 'F5') {
            $event.Handled = $true
            Read-KaiFolder $state
        } elseif ($event.Key -eq 'Down' -and $state.Search.IsKeyboardFocused -and $state.List.SelectedItem) {
            $event.Handled = $true
            $state.List.ScrollIntoView($state.List.SelectedItem)
            $state.List.UpdateLayout()
            [void]$state.List.ItemContainerGenerator.ContainerFromItem($state.List.SelectedItem).Focus()
        } elseif ($event.Key -eq 'Return' -and ($state.Search.IsKeyboardFocused -or $state.List.IsKeyboardFocusWithin)) {
            $event.Handled = $true
            Open-KaiSelection $state
        }
    })
    $window.Add_ContentRendered({ [void]$this.Tag.Search.Focus() })
    $window.Add_Activated({ Read-KaiFolder $this.Tag })
    Read-KaiFolder $view
    return $window
}

if ($MyInvocation.InvocationName -ne '.') {
    [Console]::OutputEncoding = [Text.UTF8Encoding]::new($false)
    $dialogWindow = New-KaiLibrary $env:KAI_VIDEOS $env:KAI_FILTER
    [void]$dialogWindow.ShowDialog()
    if ($dialogWindow.Tag.Result) { [Console]::Write($dialogWindow.Tag.Result) }
}
