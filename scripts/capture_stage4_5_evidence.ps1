param(
  [int]$ProdPort = 5189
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

try {
  $chrome = "C:\Program Files\Google\Chrome\Application\chrome.exe"
  $userData = "$env:TEMP\founderos_stage45_data"

  $s4Out = (Resolve-Path -Path ".").Path + "\docs\screenshots\stage-4"
  if (-not (Test-Path $s4Out)) { New-Item -ItemType Directory -Force -Path $s4Out | Out-Null }

  $s5Out = (Resolve-Path -Path ".").Path + "\docs\screenshots\stage-5"
  if (-not (Test-Path $s5Out)) { New-Item -ItemType Directory -Force -Path $s5Out | Out-Null }

  $targets = @(
    @{ Out = "$s4Out\t5.5-search-zero-state.png"; Url = "http://localhost:$ProdPort/?tab=search"; W = 1280; H = 800; Scale = "1" },
    @{ Out = "$s4Out\t5.5-ask-zero-state.png"; Url = "http://localhost:$ProdPort/?tab=ask"; W = 1280; H = 800; Scale = "1" },
    @{ Out = "$s4Out\t5.6-home-unified.png"; Url = "http://localhost:$ProdPort/?tab=home"; W = 1280; H = 800; Scale = "1" },
    @{ Out = "$s5Out\t5.7-home-125-scale.png"; Url = "http://localhost:$ProdPort/?tab=home"; W = 1280; H = 800; Scale = "1.25" },
    @{ Out = "$s5Out\t5.7-home-150-scale.png"; Url = "http://localhost:$ProdPort/?tab=home"; W = 1280; H = 800; Scale = "1.5" },
    @{ Out = "$s5Out\t5.7-search-125-scale.png"; Url = "http://localhost:$ProdPort/?tab=search"; W = 1280; H = 800; Scale = "1.25" },
    @{ Out = "$s5Out\t5.7-library-125-scale.png"; Url = "http://localhost:$ProdPort/?tab=library"; W = 1280; H = 800; Scale = "1.25" },
    @{ Out = "$s5Out\t5.7-models-125-scale.png"; Url = "http://localhost:$ProdPort/?tab=models"; W = 1280; H = 800; Scale = "1.25" }
  )

  foreach ($t in $targets) {
    Write-Host "Capturing $($t.Out) at scale $($t.Scale)..."
    cmd.exe /c "`"$chrome`" --headless=new --disable-gpu --no-sandbox --user-data-dir=`"$userData`" --virtual-time-budget=2500 --force-device-scale-factor=$($t.Scale) --hide-scrollbars --window-size=$($t.W),$($t.H) --screenshot=`"$($t.Out)`" `"$($t.Url)`""
    if (Test-Path $t.Out) { Write-Host "✓ Saved $($t.Out)" }
  }
}
finally {
  Stop-Process -Id $prodServer.Id -Force -ErrorAction SilentlyContinue
}
