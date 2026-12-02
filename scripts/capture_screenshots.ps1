param(
  [string]$OutDir = "docs/screenshots/checkpoint-1",
  [int]$Port = 5188
)

$distDir = (Resolve-Path "apps/desktop/dist").Path
$outPath = (Resolve-Path -Path ".").Path + "\" + $OutDir.Replace("/", "\")
if (-not (Test-Path $outPath)) {
  New-Item -ItemType Directory -Force -Path $outPath | Out-Null
}

# Start static file server using node in the background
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
}).listen($Port);
process.on('SIGTERM', () => server.close());
process.on('SIGINT', () => server.close());
"@

$serverProc = Start-Process -FilePath "node" -ArgumentList "-e", "`"$serverScript`"" -PassThru
Start-Sleep -Milliseconds 600

try {
  $chrome = "C:\Program Files\Google\Chrome\Application\chrome.exe"
  $userData = "$env:TEMP\founderos_shot_data"

  $targets = @(
    @{ Name = "t5.1-shell-1280x800.png"; Width = 1280; Height = 800; Scale = 1; Path = "" },
    @{ Name = "t5.1-shell-1920x1080.png"; Width = 1920; Height = 1080; Scale = 1; Path = "" },
    @{ Name = "t5.1-shell-1280x800-125pct.png"; Width = 1280; Height = 800; Scale = 1.25; Path = "" },
    @{ Name = "t5.1-shell-collapsed-rail.png"; Width = 1280; Height = 800; Scale = 1; Path = "?collapsed=true" },
    @{ Name = "t5.1-indexing-popover-running.png"; Width = 1280; Height = 800; Scale = 1; Path = "?popover=running" },
    @{ Name = "t5.1-indexing-popover-paused.png"; Width = 1280; Height = 800; Scale = 1; Path = "?popover=paused" },
    @{ Name = "t5.1-indexing-popover-error.png"; Width = 1280; Height = 800; Scale = 1; Path = "?popover=error" },
    @{ Name = "t5.1-indexing-popover-idle.png"; Width = 1280; Height = 800; Scale = 1; Path = "?popover=idle" },
    @{ Name = "t5.1-shell-hover-and-focus.png"; Width = 1280; Height = 800; Scale = 1; Path = "?hover=library&focus=ask" }
  )

  foreach ($t in $targets) {
    $shotFile = "$outPath\$($t.Name)"
    $url = "http://localhost:$Port/$($t.Path)"
    Write-Host "Capturing $($t.Name)..."
    cmd.exe /c "`"$chrome`" --headless=new --disable-gpu --no-sandbox --user-data-dir=`"$userData`" --hide-scrollbars --force-device-scale-factor=$($t.Scale) --window-size=$($t.Width),$($t.Height) --screenshot=`"$shotFile`" `"$url`""
    if (Test-Path $shotFile) {
      Write-Host "✓ Saved $shotFile"
    } else {
      Write-Host "✗ Failed to save $shotFile"
    }
  }

  $edge = "C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe"
  if (Test-Path $edge) {
    $edgeShot = "$outPath\t5.1-edge-webview-1280x800.png"
    $url = "http://localhost:$Port/"
    Write-Host "Capturing with Microsoft Edge (WebView2 runtime engine)..."
    cmd.exe /c "`"$edge`" --headless=new --disable-gpu --no-sandbox --user-data-dir=`"$userData`_edge`" --hide-scrollbars --window-size=1280,800 --screenshot=`"$edgeShot`" `"$url`""
    if (Test-Path $edgeShot) {
      Write-Host "✓ Saved $edgeShot"
    }
  }
} finally {
  Stop-Process -Id $serverProc.Id -Force -ErrorAction SilentlyContinue
}
