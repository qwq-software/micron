import { execFileSync } from 'node:child_process'
import { join, resolve } from 'node:path'

const root = resolve(import.meta.dirname, '../..')
const target = resolve(root, process.env.CARGO_TARGET_DIR || 'target')
const binary = join(target, 'debug/examples', process.platform === 'win32' ? 'interchange.exe' : 'interchange')
export const maxBuffer = 512 * 1024 * 1024
export const exchange = (cmd, input) =>
  execFileSync(binary, [cmd], { input, maxBuffer, timeout: 180000, stdio: 'pipe' })
