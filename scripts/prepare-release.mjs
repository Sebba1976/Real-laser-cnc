// CI-only version stamping. Every new workflow run has a greater numeric version,
// even though all installers are published to the same rolling release tag.
import { readFileSync, writeFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';

export function releaseVersion(base, run) {
  if (!/^\d+\.\d+\.\d+$/.test(base) || !/^[1-9]\d*$/.test(run) || Number(run) > 65535) {
    throw new Error('Expected a numeric source version and workflow run number in 1..65535');
  }
  const [major, minor] = base.split('.');
  return `${major}.${minor}.${run}`;
}

export function stampRelease(root, run) {
  const read = name => readFileSync(new URL(name, root), 'utf8').replace(/^\uFEFF/, '');
  const write = (name, text) => writeFileSync(new URL(name, root), text);
  const pkg = JSON.parse(read('package.json'));
  const version = releaseVersion(pkg.version, run);
  const lock = JSON.parse(read('package-lock.json'));
  const config = JSON.parse(read('src-tauri/tauri.conf.json'));
  let cargo = read('src-tauri/Cargo.toml');
  let cargoLock = read('Cargo.lock');
  cargo = cargo.replace(/(\[package\][\s\S]*?\nversion = ")[^"]+("\r?\n)/, `$1${version}$2`);
  const packagePattern = /(name = "hybrid_cam_core"\r?\nversion = ")[^"]+("\r?\n)/;
  if (!packagePattern.test(cargoLock)) throw new Error('Core package missing from Cargo.lock');
  cargoLock = cargoLock.replace(packagePattern, `$1${version}$2`);
  pkg.version = config.version = lock.version = lock.packages[''].version = version;
  for (const [name, value] of [['package.json', pkg], ['package-lock.json', lock], ['src-tauri/tauri.conf.json', config]]) {
    write(name, JSON.stringify(value, null, 2) + '\n');
  }
  write('src-tauri/Cargo.toml', cargo);
  write('Cargo.lock', cargoLock);
  return version;
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  console.log(`Release version: ${stampRelease(new URL('../', import.meta.url), process.env.GITHUB_RUN_NUMBER ?? '')}`);
}
