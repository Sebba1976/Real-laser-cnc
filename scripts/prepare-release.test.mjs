import { test } from 'node:test';
import assert from 'node:assert/strict';
import { mkdtempSync, mkdirSync, copyFileSync, readFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';
import { releaseVersion, stampRelease } from './prepare-release.mjs';

test('updater uses signed, version-bound packages from the rolling prerelease', () => {
  const config = JSON.parse(readFileSync(new URL('../src-tauri/tauri.conf.json', import.meta.url), 'utf8'));
  assert.equal(config.bundle.createUpdaterArtifacts, true);
  assert.equal(config.plugins.updater.requireSignedVersion, true);
  assert.deepEqual(config.plugins.updater.endpoints, ['https://github.com/Sebba1976/Real-laser-cnc/releases/download/latest-build/latest.json']);
  const publicText = Buffer.from(config.plugins.updater.pubkey, 'base64').toString('utf8').trim().split(/\r?\n/);
  assert.equal(publicText.length, 2);
  assert.equal(Buffer.from(publicText[1], 'base64').length, 42);
});

test('rolling tag releases have strictly ordered versions; reject invalid NSIS numbers', () => {
  assert.equal(releaseVersion('0.1.0', '42'), '0.1.42');
  assert.equal(releaseVersion('0.1.0', '43'), '0.1.43');
  for (const run of ['', '0', '-1', '1.5', '65536', 'NaN']) assert.throws(() => releaseVersion('0.1.0', run));
});
test('stamping keeps npm, Rust, lockfiles and installer versions synchronized', () => {
  const dir = mkdtempSync(join(tmpdir(), 'cncl-release-'));
  try {
    mkdirSync(join(dir, 'src-tauri'));
    for (const name of ['package.json', 'package-lock.json', 'Cargo.lock', 'src-tauri/Cargo.toml', 'src-tauri/tauri.conf.json']) copyFileSync(new URL(`../${name}`, import.meta.url), join(dir, name));
    assert.equal(stampRelease(pathToFileURL(dir + '/'), '123'), '0.1.123');
    for (const name of ['package.json', 'package-lock.json', 'src-tauri/tauri.conf.json']) assert.equal(JSON.parse(readFileSync(join(dir, name), 'utf8')).version, '0.1.123');
    assert.equal(JSON.parse(readFileSync(join(dir, 'package-lock.json'), 'utf8')).packages[''].version, '0.1.123');
    assert.match(readFileSync(join(dir, 'Cargo.lock'), 'utf8'), /name = "hybrid_cam_core"\r?\nversion = "0\.1\.123"/);
    assert.match(readFileSync(join(dir, 'src-tauri/Cargo.toml'), 'utf8'), /version = "0\.1\.123"/);
  } finally { rmSync(dir, { recursive: true, force: true }); }
});
