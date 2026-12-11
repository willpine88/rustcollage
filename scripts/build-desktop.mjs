import { spawnSync } from 'node:child_process'
import { copyFileSync, mkdirSync, readFileSync } from 'node:fs'

const windows = process.argv[2] === 'windows'
const cross = windows && process.platform !== 'win32'
const target = 'x86_64-pc-windows-msvc'
const targetDir = 'target/desktop'
const args = [
  ...(cross ? ['xwin'] : []), 'build', '--manifest-path', 'src-tauri/Cargo.toml',
  '--locked', '--release', '--target-dir', windows ? 'target' : targetDir,
  ...(windows ? ['--target', target] : []),
]
const { status, error } = spawnSync('cargo', args, { stdio: 'inherit' })
if (error) throw error
if (status !== 0) process.exit(status ?? 1)

if (windows) {
  const { version } = JSON.parse(readFileSync(new URL('../package.json', import.meta.url), 'utf8'))
  const path = `release/Collage-Studio-${version}-x64.exe`
  mkdirSync('release', { recursive: true })
  copyFileSync(`target/${target}/release/collage-studio.exe`, path)
  console.log(path)
} else {
  console.log(`${targetDir}/release/collage-studio`)
}
