# Exercise only disposable copies of the SDK test outputs.
param([Parameter(Mandatory=$true)][string]$InputDirectory)
$ErrorActionPreference = 'Stop'
$folder = (Resolve-Path -LiteralPath $InputDirectory).Path
$renderDir = Join-Path $folder "powerpoint"
New-Item -ItemType Directory -Path $renderDir -Force | Out-Null
$app = New-Object -ComObject PowerPoint.Application
Write-Output "PowerPoint $($app.Version) build $($app.Build)"
foreach ($name in 'cropped','units','grid','absolute','equivalent','advanced','media','styles','bound','hello','long','visuals','data','motion','template','responsive','control') {
    $inputPath = Join-Path $folder "$name.pptx"
    $deck = $app.Presentations.Open($inputPath,0,-1,0)
    try {
        # PowerPoint numbers from 1. Export each slide with an explicit stable filename.
        for ($i=1; $i -le $deck.Slides.Count; $i++) {
            $deck.Slides.Item($i).Export((Join-Path $renderDir "$name-$i.png"),"PNG",1280,720)
        }
        if ($name -eq 'cropped' -and $deck.Slides.Item(1).Shapes.Item(1).Type -ne 13) {throw "Missing editable picture"}
        if ($name -eq 'units' -and ($deck.PageSetup.SlideWidth -ne 820 -or $deck.PageSetup.SlideHeight -ne 480)) {throw "Wrong authored page size"}
        if ($name -eq 'motion' -and $deck.Slides.Item(1).TimeLine.MainSequence.Count -lt 1) {throw "No native animation"}
        if ($name -eq 'bound' -and $deck.Slides.Item(1).Shapes.Placeholders.Count -lt 1) {throw "Missing bound placeholder"}
        if ($name -eq 'responsive') {
            $title = $deck.Slides.Item(1).Shapes.Item(1)
            $title.TextFrame.TextRange.Text = "Edited quarterly results"
            $table = $deck.Slides.Item(2).Shapes.Item(2).Table
            $table.Cell(2,2).Shape.TextFrame.TextRange.Text="125"
            $chart = $deck.Slides.Item(2).Shapes.Item(3).Chart
            $series=$chart.SeriesCollection(1)
            $series.Values = [double[]]@(100,125)
            $edited=Join-Path $renderDir "edited.pptx"
            $deck.SaveAs($edited,24)
        }
        Write-Output "$name $($deck.Slides.Count) slides"
    } finally {
        $deck.Saved = -1
        $deck.Close()
    }
}
$check=$app.Presentations.Open($edited,-1,0,0)
try {
    if ($check.Slides.Item(1).Shapes.Item(1).TextFrame.TextRange.Text -ne "Edited quarterly results") {throw "Text edit lost"}
    if ($check.Slides.Item(2).Shapes.Item(2).Table.Cell(2,2).Shape.TextFrame.TextRange.Text -ne "125") {throw "Table edit lost"}
    if (@($check.Slides.Item(2).Shapes.Item(3).Chart.SeriesCollection(1).Values)[1] -ne 125) {throw "Chart edit lost"}
    Write-Output "Text, table and chart edits persisted"
} finally {
    $check.Close()
}

# Only authored copies were opened. Do not terminate an existing user PowerPoint session.
