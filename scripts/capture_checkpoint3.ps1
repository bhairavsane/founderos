param(
  [string]$OutDir = "docs/screenshots/checkpoint-3",
  [int]$ProdPort = 5188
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

try {
  $chrome = "C:\Program Files\Google\Chrome\Application\chrome.exe"
  $userData = "$env:TEMP\founderos_c3_shot_data"

  $targets = @(
    @{ Name = "t5.3-library-populated.png"; Width = 1280; Height = 800; Query = "tab=library" },
    @{ Name = "t5.3-library-empty.png"; Width = 1280; Height = 800; Query = "tab=library&empty=true" },
    @{ Name = "t5.3-library-attention-sheet.png"; Width = 1280; Height = 800; Query = "tab=library&sheet=attention" },
    @{ Name = "t5.3-models-honest-cards.png"; Width = 1280; Height = 800; Query = "tab=models" },
    @{ Name = "t5.3-models-details-open.png"; Width = 1280; Height = 850; Query = "tab=models&details=open" }
  )

  foreach ($t in $targets) {
    $shotFile = "$outPath\$($t.Name)"
    $url = "http://localhost:$ProdPort/?$($t.Query)"
    Write-Host "Capturing $($t.Name)..."
    cmd.exe /c "`"$chrome`" --headless=new --disable-gpu --no-sandbox --user-data-dir=`"$userData`" --virtual-time-budget=2000 --hide-scrollbars --window-size=$($t.Width),$($t.Height) --screenshot=`"$shotFile`" `"$url`""
    if (Test-Path $shotFile) {
      Write-Host "✓ Saved $shotFile"
    } else {
      Write-Host "✗ Failed to save $shotFile"
    }
  }

} finally {
  Stop-Process -Id $prodServer.Id -Force -ErrorAction SilentlyContinue
}
