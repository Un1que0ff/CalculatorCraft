# Makes docs/screenshots: the calculator in several accent colours, plus one picture
# of all of them (accents.png) for the README.
#
# Uses a debug build (only debug builds can take pictures, see src/shot.rs) and a
# portable copy in %TEMP%, so your own settings and history are not touched.
#
#   powershell -ExecutionPolicy Bypass -File tools\screenshots.ps1

param([string]$Out = (Join-Path $PSScriptRoot '..\docs\screenshots'))

$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing

$root = Resolve-Path (Join-Path $PSScriptRoot '..')
$work = Join-Path $env:TEMP 'calculatorcraft-shots'
$target = Join-Path $work 'target'
$app = Join-Path $work 'app'

# The accent names and colours are the first ones in theme::ACCENTS.
$shots = @(
    @{ Name = 'cyan';   Accent = '"Default"';             Input = '100+10%' },
    @{ Name = 'violet'; Accent = '{"Color": "#b07cff"}'; Input = '1250*12' },
    @{ Name = 'green';  Accent = '{"Color": "#4cd37b"}'; Input = '(3+4)*5' },
    @{ Name = 'yellow'; Accent = '{"Color": "#ffd43b"}'; Input = '250-15%' },
    @{ Name = 'red';    Accent = '{"Color": "#ff8a8a"}'; Input = '99/3' },
    @{ Name = 'blue';   Accent = '{"Color": "#5b9dff"}'; Input = '12.5*8' },
    @{ Name = 'orange'; Accent = '{"Color": "#ff9a3c"}'; Input = '64+36' },
    @{ Name = 'pink';   Accent = '{"Color": "#ff6ec7"}'; Input = '7*6' }
)

cargo build --manifest-path (Join-Path $root 'Cargo.toml') --target-dir $target
if ($LASTEXITCODE -ne 0) { throw 'cargo build failed' }

if (Test-Path $app) { Remove-Item -Recurse -Force $app }
New-Item -ItemType Directory -Force $app, $Out | Out-Null
Copy-Item (Join-Path $target 'debug\CalculatorCraft.exe') $app
New-Item -ItemType File (Join-Path $app 'portable') | Out-Null
$exe = Join-Path $app 'CalculatorCraft.exe'
$settings = Join-Path $app 'data\settings.json'

function Invoke-Shot([string]$File, [string]$Expression) {
    $env:CALCULATORCRAFT_SCREENSHOT = $File
    $env:CALCULATORCRAFT_SCREENSHOT_INPUT = $Expression
    $p = Start-Process $exe -WorkingDirectory $app -PassThru
    if (-not $p.WaitForExit(60000)) { $p.Kill(); throw "CalculatorCraft did not close: $File" }
    if (-not (Test-Path $File)) { throw "No picture: $File" }
}

# Re-save through GDI+: the app writes uncompressed PNGs.
function Save-Compressed([string]$From, [string]$To) {
    $bytes = [IO.File]::ReadAllBytes($From)
    $img = [Drawing.Image]::FromStream((New-Object IO.MemoryStream (, $bytes)))
    $img.Save($To, [Drawing.Imaging.ImageFormat]::Png)
    $img.Dispose()
}

# The first run writes the default profile; later runs only change its accent.
$first = Join-Path $work 'first.png'
Invoke-Shot $first ''
$files = @()
foreach ($s in $shots) {
    $text = [IO.File]::ReadAllText($settings)
    $text = ([regex]'"accent": ("[^"]*"|\{[^}]*\})').Replace($text, '"accent": ' + $s.Accent, 1)
    [IO.File]::WriteAllText($settings, $text)
    $raw = Join-Path $work "$($s.Name).png"
    Invoke-Shot $raw $s.Input
    $file = Join-Path $Out "$($s.Name).png"
    Save-Compressed $raw $file
    $files += $file
    Write-Host "$($s.Name).png"
}

# All of them in one picture, 4 per row, on a transparent background.
$imgs = $files | ForEach-Object { [Drawing.Image]::FromStream((New-Object IO.MemoryStream (, [IO.File]::ReadAllBytes($_)))) }
$w = $imgs[0].Width; $h = $imgs[0].Height; $gap = 24; $cols = 4
$rows = [math]::Ceiling($imgs.Count / $cols)
$sheet = New-Object Drawing.Bitmap (($w + $gap) * $cols - $gap), (($h + $gap) * $rows - $gap), ([Drawing.Imaging.PixelFormat]::Format32bppArgb)
$g = [Drawing.Graphics]::FromImage($sheet)
for ($i = 0; $i -lt $imgs.Count; $i++) {
    $g.DrawImage($imgs[$i], ($i % $cols) * ($w + $gap), [math]::Floor($i / $cols) * ($h + $gap), $w, $h)
    $imgs[$i].Dispose()
}
$g.Dispose()
$sheet.Save((Join-Path $Out 'accents.png'), [Drawing.Imaging.ImageFormat]::Png)
$sheet.Dispose()
Remove-Item Env:CALCULATORCRAFT_SCREENSHOT, Env:CALCULATORCRAFT_SCREENSHOT_INPUT -ErrorAction SilentlyContinue
Write-Host "accents.png -> $(Resolve-Path $Out)"
