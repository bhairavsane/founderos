import * as nodeModule from 'node:module';
import { existsSync, readFileSync } from 'node:fs';
import path from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';
import ts from 'typescript';

const TS_EXTS = ['.ts', '.tsx', '.mts', '.cts'];
const EXT_PROBES = ['.tsx', '.ts', '.jsx', '.js', '/index.tsx', '/index.ts'];

function resolveTsSpecifier(specifier, parentURL) {
  if (!parentURL || (!specifier.startsWith('./') && !specifier.startsWith('../'))) {
    return null;
  }
  const baseDir = path.dirname(fileURLToPath(parentURL));
  const raw = path.resolve(baseDir, specifier);
  if (existsSync(raw) && !raw.endsWith(path.sep)) return pathToFileURL(raw).href;
  for (const ext of EXT_PROBES) {
    const candidate = `${raw}${ext}`;
    if (existsSync(candidate)) return pathToFileURL(candidate).href;
  }
  return null;
}

export function resolve(specifier, context, nextResolve) {
  const matched = resolveTsSpecifier(specifier, context.parentURL);
  if (matched) return { url: matched, shortCircuit: true };
  return nextResolve(specifier, context);
}

export function load(url, context, nextLoad) {
  if (url.endsWith('.css')) {
    return { format: 'module', source: 'export default {};', shortCircuit: true };
  }
  if (!url.startsWith('file:') || !TS_EXTS.some((ext) => url.endsWith(ext))) {
    return nextLoad(url, context);
  }
  const filePath = fileURLToPath(url);
  const sourceText = readFileSync(filePath, 'utf8');
  const transpiled = ts.transpileModule(sourceText, {
    fileName: filePath,
    compilerOptions: {
      module: ts.ModuleKind.ESNext,
      target: ts.ScriptTarget.ES2020,
      jsx: ts.JsxEmit.ReactJSX,
      allowImportingTsExtensions: true,
      esModuleInterop: true,
    },
  });
  return { format: 'module', source: transpiled.outputText, shortCircuit: true };
}

if (!import.meta.url.includes('?worker=1')) {
  if (typeof nodeModule.registerHooks === 'function') {
    nodeModule.registerHooks({ resolve, load });
  } else if (typeof nodeModule.register === 'function') {
    nodeModule.register(`${import.meta.url}?worker=1`);
  }
}
