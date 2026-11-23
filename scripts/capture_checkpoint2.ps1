param(
  [string]$OutDir = "docs/screenshots/checkpoint-2",
  [int]$ProdPort = 5188,
  [int]$DevPort = 5199
)

$outPath = (Resolve-Path -Path ".").Path + "\" + $OutDir.Replace("/", "\")
if (-not (Test-Path $outPath)) {
  New-Item -ItemType Directory -Force -Path $outPath | Out-Null
}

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
  $userData = "$env:TEMP\founderos_c2_shot_data"

  $prodTargets = @(
    @{ Name = "t5.2-real-window-edges.png"; Width = 1360; Height = 940; Scale = 1; Path = "window-frame.html" },
    @{ Name = "t5.2-scaling-125pct.png"; Width = 1280; Height = 800; Scale = 1.25; Path = "" },
    @{ Name = "t5.2-scaling-150pct.png"; Width = 1280; Height = 800; Scale = 1.50; Path = "" },
    @{ Name = "t5.2-indexing-error-attention.png"; Width = 1280; Height = 800; Scale = 1; Path = "?popover=error" },
    @{ Name = "t5.2-indexing-paused-frozen.png"; Width = 1280; Height = 800; Scale = 1; Path = "?popover=paused" },
    @{ Name = "t5.2-collapsed-rail-tooltips.png"; Width = 1280; Height = 800; Scale = 1; Path = "?collapsed=true" }
  )

  foreach ($t in $prodTargets) {
    $shotFile = "$outPath\$($t.Name)"
    $url = "http://localhost:$ProdPort/$($t.Path)"
    Write-Host "Capturing $($t.Name)..."
    cmd.exe /c "`"$chrome`" --headless=new --disable-gpu --no-sandbox --user-data-dir=`"$userData`" --virtual-time-budget=2000 --hide-scrollbars --force-device-scale-factor=$($t.Scale) --window-size=$($t.Width),$($t.Height) --screenshot=`"$shotFile`" `"$url`""
    if (Test-Path $shotFile) {
      Write-Host "✓ Saved $shotFile"
    } else {
      Write-Host "✗ Failed to save $shotFile"
    }
  }

  # Dev gallery captures from dev server
  $devTargets = @(
    @{ Name = "t5.2-dev-gallery-primitives.png"; Width = 1280; Height = 1000; Path = "?view=gallery" },
    @{ Name = "t5.2-dev-gallery-fixtures.png"; Width = 1280; Height = 1000; Path = "?fixtures=true" }
  )

  foreach ($t in $devTargets) {
    $shotFile = "$outPath\$($t.Name)"
    $url = "http://localhost:$DevPort/$($t.Path)"
    Write-Host "Capturing $($t.Name)..."
    cmd.exe /c "`"$chrome`" --headless=new --disable-gpu --no-sandbox --user-data-dir=`"$userData`" --virtual-time-budget=2500 --hide-scrollbars --window-size=$($t.Width),$($t.Height) --screenshot=`"$shotFile`" `"$url`""
    if (Test-Path $shotFile) {
      Write-Host "✓ Saved $shotFile"
    } else {
      Write-Host "✗ Failed to save $shotFile"
    }
  }

} finally {
  Stop-Process -Id $prodServer.Id -Force -ErrorAction SilentlyContinue
  Stop-Process -Id $devServer.Id -Force -ErrorAction SilentlyContinue
}
