# Makes docs/screenshots from the looks in tools/looks: every look file is one picture,
# and every folder (calculator, tabs) one combined picture (calculator.png, tabs.png)
# for the README.
#
# A look file sets the theme, colours, corners, fonts, the button layout, the open tab,
# example history and so on (see apply_look in src/shot.rs). Each look starts from a
# fresh profile in a portable copy in %TEMP%, so your own settings and history are not
# touched. Only debug builds can take pictures (src/shot.rs).
#
#   powershell -ExecutionPolicy Bypass -File tools\screenshots.ps1

param([string]$Out = (Join-Path $PSScriptRoot '..\docs\screenshots'))

$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing

$root = Resolve-Path (Join-Path $PSScriptRoot '..')
$looks = Join-Path $PSScriptRoot 'looks'
$work = Join-Path $env:TEMP 'calculatorcraft-shots'
$target = Join-Path $work 'target'
$app = Join-Path $work 'app'

cargo build --manifest-path (Join-Path $root 'Cargo.toml') --target-dir $target
if ($LASTEXITCODE -ne 0) { throw 'cargo build failed' }

if (Test-Path $app) { Remove-Item -Recurse -Force $app }
New-Item -ItemType Directory -Force $app, $Out | Out-Null
Copy-Item (Join-Path $target 'debug\CalculatorCraft.exe') $app
New-Item -ItemType File (Join-Path $app 'portable') | Out-Null
$exe = Join-Path $app 'CalculatorCraft.exe'
Get-ChildItem $Out -Filter *.png | Remove-Item

function Invoke-Shot([string]$Look, [string]$File) {
    # A fresh profile for every look.
    $data = Join-Path $app 'data'
    if (Test-Path $data) { Remove-Item -Recurse -Force $data }
    $env:CALCULATORCRAFT_SCREENSHOT = $File
    $env:CALCULATORCRAFT_SCREENSHOT_LOOK = $Look
    $p = Start-Process $exe -WorkingDirectory $app -PassThru
    if (-not $p.WaitForExit(90000)) { $p.Kill(); throw "CalculatorCraft did not close: $Look" }
    if (-not (Test-Path $File)) { throw "No picture: $Look" }
}

function Read-Image([string]$Path) {
    [Drawing.Image]::FromStream((New-Object IO.MemoryStream (, [IO.File]::ReadAllBytes($Path))))
}

# Rows of up to 4 pictures, all scaled to the same height, each row centred.
function Save-Sheet([string[]]$Files, [string]$To) {
    $imgs = @($Files | ForEach-Object { Read-Image $_ })
    $h = ($imgs | Measure-Object -Property Height -Minimum).Minimum
    $gap = 24; $cols = 4
    $widths = @($imgs | ForEach-Object { [int][math]::Round($_.Width * $h / $_.Height) })
    $rows = @()
    for ($i = 0; $i -lt $imgs.Count; $i += $cols) { $rows += , @($i..([math]::Min($i + $cols, $imgs.Count) - 1)) }
    $rowWidths = @($rows | ForEach-Object { $r = $_; (($r | ForEach-Object { $widths[$_] }) | Measure-Object -Sum).Sum + $gap * ($r.Count - 1) })
    $W = ($rowWidths | Measure-Object -Maximum).Maximum
    $sheet = New-Object Drawing.Bitmap ([int]$W), ([int](($h + $gap) * $rows.Count - $gap)), ([Drawing.Imaging.PixelFormat]::Format32bppArgb)
    $g = [Drawing.Graphics]::FromImage($sheet)
    $g.InterpolationMode = [Drawing.Drawing2D.InterpolationMode]::HighQualityBicubic
    $g.PixelOffsetMode = [Drawing.Drawing2D.PixelOffsetMode]::HighQuality
    for ($r = 0; $r -lt $rows.Count; $r++) {
        $x = [int](($W - $rowWidths[$r]) / 2)
        foreach ($i in $rows[$r]) {
            $g.DrawImage($imgs[$i], $x, $r * ($h + $gap), $widths[$i], $h)
            $x += $widths[$i] + $gap
        }
    }
    $g.Dispose()
    $imgs | ForEach-Object { $_.Dispose() }
    $sheet.Save($To, [Drawing.Imaging.ImageFormat]::Png)
    $sheet.Dispose()
}

foreach ($group in Get-ChildItem $looks -Directory | Sort-Object Name) {
    $files = @()
    foreach ($look in Get-ChildItem $group.FullName -Filter *.json | Sort-Object Name) {
        $name = $look.BaseName -replace '^\d+-', ''
        $raw = Join-Path $work "$name.png"
        Invoke-Shot $look.FullName $raw
        # Re-save through GDI+: the app writes uncompressed PNGs.
        $img = Read-Image $raw
        $file = Join-Path $Out "$name.png"
        $img.Save($file, [Drawing.Imaging.ImageFormat]::Png)
        $img.Dispose()
        $files += $file
        Write-Host "$($group.Name)/$name.png"
    }
    Save-Sheet $files (Join-Path $Out "$($group.Name).png")
    Write-Host "$($group.Name).png"
}
Remove-Item Env:CALCULATORCRAFT_SCREENSHOT, Env:CALCULATORCRAFT_SCREENSHOT_LOOK -ErrorAction SilentlyContinue
Write-Host "-> $(Resolve-Path $Out)"
