# Run after generating the paired migration and conformance decks.
param([string]$Artifacts = "target")
$ErrorActionPreference = "Stop"
$root = (Resolve-Path -LiteralPath $Artifacts).Path
$folder = New-Item -ItemType Directory -Path (Join-Path $root ("office-" + [guid]::NewGuid()))
$app = New-Object -ComObject PowerPoint.Application
Write-Output "PowerPoint $($app.Version) build $($app.Build) on $([Environment]::OSVersion.VersionString)"
function Find-ObjectOnSlide($slide, $property) {
    foreach ($shape in $slide.Shapes) {
        if ($shape.$property -eq -1) { return $shape }
    }
    throw "Missing $property"
}

foreach ($key in "data","basic","chart","combo","waterfall","math","svg","icon","smartart","motion") {
    $source = if ($key -notin "data","basic") {"phase23-output/node/ts-$key.pptx"} else {"competition/native-$key-10.pptx"}
    $path = Join-Path $folder.FullName "$key.pptx"
    Copy-Item -LiteralPath (Join-Path $root $source) -Destination $path
    $copy = Join-Path $folder.FullName "edited-$key.pptx"
    # SmartArt text changes require an active drawing window on some builds.
    $visible = if ($key -eq "smartart") { -1 } else { 0 }
    $deck = $app.Presentations.Open($path, 0, -1, $visible)
    try {
        $slide = $deck.Slides.Item(1)
        $slide.Export((Join-Path $folder.FullName "$key.png"),"PNG",1280,720)
        Write-Output "$key slides=$($deck.Slides.Count), shapes=$($slide.Shapes.Count)"
        if ($key -in "svg","icon" -and $slide.Shapes.Count -lt 2) {throw "Missing media shape"}
        if ($key -eq "combo") {
            $chart = (Find-ObjectOnSlide $slide 'HasChart').Chart
            if ($chart.SeriesCollection().Count -ne 2) { throw "Missing combination series" }
            if ($chart.SeriesCollection(1).Trendlines().Count -lt 1) { throw "Missing trendline" }
            if (-not $chart.SeriesCollection(1).HasErrorBars) { throw "Missing error bars" }
            Write-Output "Combination chart has two series, trendline and error bars"
        }
        if ($key -eq "waterfall") {
            $chart = (Find-ObjectOnSlide $slide 'HasChart').Chart
            Write-Output "Waterfall type=$($chart.ChartType)"
        }
        if ($key -eq "smartart") {
            $art = (Find-ObjectOnSlide $slide 'HasSmartArt').SmartArt
            Write-Output "Diagram nodes=$($art.Nodes.Count) all=$($art.AllNodes.Count)"
            $entry = $art.Nodes.Item(1)
            Write-Output "Node label=$($entry.TextFrame2.TextRange.Text)"
            $deck.Windows.Item(1).Activate()
            $entry.TextFrame2.TextRange.Replace("Review", "Updated") | Out-Null
        }
        if ($key -eq "motion") {
            if ($slide.TimeLine.MainSequence.Count -lt 1) {throw "Missing animation"}
            Write-Output "Animation count=$($slide.TimeLine.MainSequence.Count)"
        }
        if ($key -eq "chart") {
            if ($slide.SlideShowTransition.EntryEffect -eq 0) { throw "Missing slide transition" }
            Write-Output "Transition effect=$($slide.SlideShowTransition.EntryEffect)"
        }
        if ($key -eq "data") {
            $table = (Find-ObjectOnSlide $slide 'HasTable').Table
            $table.Cell(2,2).Shape.TextFrame.TextRange.Text = "125"
            $chart = (Find-ObjectOnSlide $slide 'HasChart').Chart
            $series = $chart.SeriesCollection(1)
            if (@($series.XValues)[0] -ne 'Paris, France') {throw "Category label differs"}
            $series.Values = [double[]]@(125,11,12)
        }
        $heading = Find-ObjectOnSlide $slide 'HasTextFrame'
        $heading.TextFrame.TextRange.Text = "Editable $key"
        $deck.SaveAs($copy,24)
    } finally {
        $deck.Saved = -1
        $deck.Close()
    }
    $check = $app.Presentations.Open($copy,-1,0,0)
    try {
        $slide = $check.Slides.Item(1)
        if ((Find-ObjectOnSlide $slide 'HasTextFrame').TextFrame.TextRange.Text -ne "Editable $key") {throw "Heading edit lost"}
        if ($key -eq "data") {
            if ((Find-ObjectOnSlide $slide 'HasTable').Table.Cell(2,2).Shape.TextFrame.TextRange.Text -ne "125") {throw "Table edit lost"}
            if (@((Find-ObjectOnSlide $slide 'HasChart').Chart.SeriesCollection(1).Values)[0] -ne 125) {throw "Series edit lost"}
        }
        if ($key -eq "smartart") {
            $art = (Find-ObjectOnSlide $slide 'HasSmartArt').SmartArt
            if ($art.Nodes.Item(1).TextFrame2.TextRange.Text -ne "Updated") {throw "SmartArt edit lost"}
        }
        Write-Output "Reopened $copy"
    } finally { $check.Close() }
}

# A windowed slide show can close its otherwise hidden presentation on exit.
# Open a fresh, untitled copy to isolate playback from save/reopen checks.
$deck = $app.Presentations.Open((Join-Path $folder.FullName "motion.pptx"), -1, -1, 0)
try {
    $settings = $deck.SlideShowSettings
    $settings.ShowType = 2 # ppShowTypeWindow
    $window = $settings.Run()
    try {
        Start-Sleep -Milliseconds 2000
        $view = $window.View
        $before = $view.GetClickIndex()
        $view.GotoClick(1)
        Start-Sleep -Milliseconds 850
        if ($view.GetClickIndex() -le $before) { throw "Animation did not advance" }
        Write-Output "Slide Show advanced to effect $($view.GetClickIndex())"
    } finally {
        $window.View.Exit()
        Start-Sleep -Milliseconds 1200
    }
} finally {
    # Hidden untitled presentations may already be closed when their show exits.
    foreach ($open in $app.Presentations) {
        if ([object]::ReferenceEquals($open, $deck)) { $open.Close(); break }
    }
}
