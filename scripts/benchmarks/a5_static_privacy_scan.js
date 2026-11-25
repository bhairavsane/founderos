#!/usr/bin/env node
const fs = require('fs');
const path = require('path');

console.log('=== A5: Static Privacy & Bundle Scan ===');

const BANNED_PACKAGES = [
  'posthog-js', '@posthog', '@segment', 'mixpanel', '@sentry',
  'google-analytics', 'react-ga', 'react-ga4', 'amplitude-js',
  '@amplitude', 'datadog', '@datadog', 'telemetry', 'fullstory', 'hotjar'
];

let violations = [];

// 1. Audit package.json files
const packageFiles = ['package.json', 'apps/desktop/package.json'];
for (const pkgPath of packageFiles) {
  if (!fs.existsSync(pkgPath)) continue;
  const pkg = JSON.parse(fs.readFileSync(pkgPath, 'utf8'));
  const allDeps = Object.keys({ ...pkg.dependencies, ...pkg.devDependencies });
  for (const dep of allDeps) {
    for (const banned of BANNED_PACKAGES) {
      if (dep.toLowerCase().includes(banned)) {
        violations.push(`Banned telemetry dependency in ${pkgPath}: ${dep}`);
      }
    }
  }
}

// 2. Audit Cargo.toml files
const cargoFiles = [
  'Cargo.toml',
  'crates/pipeline/Cargo.toml',
  'crates/runtime/Cargo.toml',
  'crates/storage/Cargo.toml',
  'crates/domain/Cargo.toml'
];
for (const cPath of cargoFiles) {
  if (!fs.existsSync(cPath)) continue;
  const content = fs.readFileSync(cPath, 'utf8');
  for (const banned of ['telemetry', 'analytics', 'sentry', 'datadog']) {
    const regex = new RegExp(`^\\s*${banned}`, 'im');
    if (regex.test(content)) {
      violations.push(`Banned tracking dependency in ${cPath}: ${banned}`);
    }
  }
}

// 3. Scan frontend source for external phone-home URLs
function scanDir(dir) {
  if (!fs.existsSync(dir)) return;
  const entries = fs.readdirSync(dir, { withFileTypes: true });
  for (const entry of entries) {
    const full = path.join(dir, entry.name);
    if (entry.isDirectory()) {
      if (entry.name !== 'node_modules' && entry.name !== 'dist') scanDir(full);
    } else if (/\.(ts|tsx|js|jsx)$/.test(entry.name)) {
      const code = fs.readFileSync(full, 'utf8');
      const urlMatches = code.match(/https?:\/\/[a-zA-Z0-9.-]+\.[a-zA-Z]{2,}[^\s"']*/g) || [];
      for (const u of urlMatches) {
        // Allowed: localhost, 127.0.0.1, w3.org, tauriapp schemas, huggingface
        if (
          !u.includes('localhost') &&
          !u.includes('127.0.0.1') &&
          !u.includes('w3.org') &&
          !u.includes('tauri.app') &&
          !u.includes('huggingface.co') &&
          !u.includes('schema.org')
        ) {
          violations.push(`Unauthorized external endpoint in ${full}: ${u}`);
        }
      }
    }
  }
}

scanDir(path.join('apps', 'desktop', 'src'));

if (violations.length > 0) {
  console.error(`FAIL: Found ${violations.length} static privacy violation(s):`);
  violations.forEach(v => console.error(`  - ${v}`));
  process.exit(1);
} else {
  console.log('PASS: 0 telemetry/analytics dependencies, 0 unauthorized phone-home endpoints.');
  process.exit(0);
}
