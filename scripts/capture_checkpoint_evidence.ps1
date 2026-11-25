param(
  [int]$ProdPort = 5188,
  [int]$DevPort = 5199
)

$distDir = (Resolve-Path "apps/desktop/dist").Path
$serverScript = @"
const http = require('http');
const fs = require('fs');
const path = require('path');
const mime = {
  '.html': 'text/html', '.js': 'text/javascript', '.css': 'text/css',
  '.json': 'application/json', '.png': 'image/png', '.woff2': 'font/woff2'
};
const dist = '$($distDir.Replace('\', '/'))';
const server = http.createServer((req, res) => {
  let p = req.url.split('?')[0];
  if (p === '/' || !p.includes('.')) p = '/index.html';
  const f = path.join(dist, p);
  if (!fs.existsSync(f)) { res.writeHead(404); res.end(); return; }
  const ext = path.extname(f);
  res.writeHead(200, { 'Content-Type': mime[ext] || 'application/octet-stream' });
  fs.createReadStream(f).pipe(res);
}).listen($ProdPort);
"@

$prodServer = Start-Process -FilePath "node" -ArgumentList "-e", "`"$serverScript`"" -PassThru
Start-Sleep -Milliseconds 600

$devServer = Start-Process -FilePath "node" -ArgumentList "apps/desktop/node_modules/vite/bin/vite.js", "--port", "$DevPort", "apps/desktop" -PassThru
Start-Sleep -Seconds 3

try {
  $chrome = "C:\Program Files\Google\Chrome\Application\chrome.exe"
  $userData = "$env:TEMP\founderos_c_evidence_data"

  $c2Out = (Resolve-Path -Path ".").Path + "\docs\screenshots\checkpoint-2"
  if (-not (Test-Path $c2Out)) { New-Item -ItemType Directory -Force -Path $c2Out | Out-Null }

  $c3Out = (Resolve-Path -Path ".").Path + "\docs\screenshots\checkpoint-3"
  if (-not (Test-Path $c3Out)) { New-Item -ItemType Directory -Force -Path $c3Out | Out-Null }

  # 1. Checkpoint 2 Fix Captures
  $c2Targets = @(
    @{ Out = "$c2Out\t5.2-real-window-light-wallpaper.png"; Url = "http://localhost:$ProdPort/window-frame.html"; W = 1400; H = 900 },
    @{ Out = "$c2Out\t5.2-collapsed-rail-axis.png"; Url = "http://localhost:$ProdPort/?collapsed=true"; W = 1280; H = 800 },
    @{ Out = "$c2Out\t5.2-tooltip-rail-icon.png"; Url = "http://localhost:$ProdPort/?collapsed=true&tooltip=search"; W = 1280; H = 800 },
    @{ Out = "$c2Out\t5.2-tooltip-status-dot.png"; Url = "http://localhost:$ProdPort/?collapsed=true&tooltipStatus=true"; W = 1280; H = 800 },
    @{ Out = "$c2Out\t5.2-cancel-confirm-dialog.png"; Url = "http://localhost:$ProdPort/?popover=running&cancelConfirm=true"; W = 1280; H = 800 },
    @{ Out = "$c2Out\t5.2-gallery-overlays-dialog.png"; Url = "http://localhost:$DevPort/?view=gallery&overlay=dialog"; W = 1280; H = 900 },
    @{ Out = "$c2Out\t5.2-gallery-overlays-sheet.png"; Url = "http://localhost:$DevPort/?view=gallery&overlay=sheet"; W = 1280; H = 900 },
    @{ Out = "$c2Out\t5.2-gallery-overlays-popover.png"; Url = "http://localhost:$DevPort/?view=gallery&overlay=popover"; W = 1280; H = 900 },
    @{ Out = "$c2Out\t5.2-gallery-overlays-toast.png"; Url = "http://localhost:$DevPort/?view=gallery&overlay=toast"; W = 1280; H = 900 }
  )

  foreach ($t in $c2Targets) {
    Write-Host "Capturing $($t.Out)..."
    cmd.exe /c "`"$chrome`" --headless=new --disable-gpu --no-sandbox --user-data-dir=`"$userData`" --virtual-time-budget=2500 --hide-scrollbars --window-size=$($t.W),$($t.H) --screenshot=`"$($t.Out)`" `"$($t.Url)`""
    if (Test-Path $t.Out) { Write-Host "✓ Saved $($t.Out)" }
  }

  # 2. Checkpoint 3 Captures
  $c3Targets = @(
    @{ Out = "$c3Out\t5.3-library-empty-one-button.png"; Url = "http://localhost:$ProdPort/?tab=library&empty=true"; W = 1280; H = 800 },
    @{ Out = "$c3Out\t5.3-library-populated-nowrap.png"; Url = "http://localhost:$ProdPort/?tab=library"; W = 1280; H = 800 },
    @{ Out = "$c3Out\t5.3-library-duplicates-collapsed.png"; Url = "http://localhost:$ProdPort/?tab=library&duplicates=true"; W = 1280; H = 800 },
    @{ Out = "$c3Out\t5.3-library-drag-overlay.png"; Url = "http://localhost:$ProdPort/?tab=library&drag=true"; W = 1280; H = 800 },
    @{ Out = "$c3Out\t5.3-library-needs-attention-sheet.png"; Url = "http://localhost:$ProdPort/?tab=library&sheet=attention"; W = 1280; H = 800 },
    @{ Out = "$c3Out\t5.3-models-honest-engine-cards.png"; Url = "http://localhost:$ProdPort/?tab=models"; W = 1280; H = 800 },
    @{ Out = "$c3Out\t5.3-models-hardware-profiles-full.png"; Url = "http://localhost:$ProdPort/?tab=models"; W = 1280; H = 800 },
    @{ Out = "$c3Out\t5.3-models-technical-details-open.png"; Url = "http://localhost:$ProdPort/?tab=models&details=open"; W = 1280; H = 880 }
  )

  foreach ($t in $c3Targets) {
    Write-Host "Capturing $($t.Out)..."
    cmd.exe /c "`"$chrome`" --headless=new --disable-gpu --no-sandbox --user-data-dir=`"$userData`" --virtual-time-budget=2000 --hide-scrollbars --window-size=$($t.W),$($t.H) --screenshot=`"$($t.Out)`" `"$($t.Url)`""
    if (Test-Path $t.Out) { Write-Host "✓ Saved $($t.Out)" }
  }

} finally {
  Stop-Process -Id $prodServer.Id -Force -ErrorAction SilentlyContinue
  Stop-Process -Id $devServer.Id -Force -ErrorAction SilentlyContinue
}
