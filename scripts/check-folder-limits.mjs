#!/usr/bin/env node
// Check that every folder (except the project root) holds no more than
// 99 files and is no larger than 24 MB when all its files are counted.
// Usage: node scripts/check-folder-limits.mjs [root]
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const MB24 = 24 * 1024 * 1024;
const MAX_FILES = 99;
const SKIP = new Set(['node_modules', 'target', 'dist', '.vite', '.git']);
const here = path.dirname(fileURLToPath(import.meta.url));
const root = path.resolve(process.argv[2] || path.join(here, '..'));

const problems = [];
const folders = [];

function walk(dir) {
  let files = 0;
  let bytes = 0;
  for (const entry of fs.readdirSync(dir, { withFileTypes: true })) {
    if (SKIP.has(entry.name)) continue;
    const full = path.join(dir, entry.name);
    if (entry.isDirectory()) {
      const child = walk(full);
      files += child.files;
      bytes += child.bytes;
    } else if (entry.isFile()) {
      const size = fs.statSync(full).size;
      if (size > MB24) problems.push(`${path.relative(root, full)}: file is ${(size / 1048576).toFixed(2)} MB`);
      files += 1;
      bytes += size;
    }
  }
  if (dir !== root) {
    const rel = path.relative(root, dir) || '.';
    folders.push({ rel, files, bytes });
    if (files > MAX_FILES) problems.push(`${rel}: ${files} files (limit ${MAX_FILES})`);
    if (bytes > MB24) problems.push(`${rel}: ${(bytes / 1048576).toFixed(2)} MB (limit 24 MB)`);
  }
  return { files, bytes };
}

if (!fs.existsSync(root)) {
  console.error(`Folder not found: ${root}`);
  process.exit(1);
}

const total = walk(root);
folders.sort((a, b) => b.bytes - a.bytes);
const biggest = folders[0];

console.log(`Checked ${folders.length} folders under ${root}`);
if (biggest) {
  console.log(`Largest folder: ${biggest.rel} (${(biggest.bytes / 1048576).toFixed(2)} MB, ${biggest.files} files)`);
}
console.log(`Most files: ${Math.max(0, ...folders.map((f) => f.files))} files in one folder`);
console.log(`Project root: ${total.files} files, ${(total.bytes / 1048576).toFixed(2)} MB (root is not capped)`);

if (problems.length) {
  console.error(`\nFAILED: ${problems.length} problem(s):`);
  for (const p of problems) console.error(`  - ${p}`);
  process.exit(1);
}
console.log('OK: every folder is at most 24 MB and holds at most 99 files.');
