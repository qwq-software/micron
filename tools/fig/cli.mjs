import { readFileSync, statSync, writeFileSync } from 'node:fs'
import { exchange as rust, maxBuffer } from './exchange.mjs'

const [mode, src, dst] = process.argv.slice(2)
if (!['import', 'export', 'plugin'].includes(mode) || !src || !dst)
  throw Error('Usage: node cli.mjs <import|export|plugin> <input> <new output>')
if (statSync(src).size > (mode === 'plugin' ? 1024 * 1024 : maxBuffer))
  throw Error('Input too large')
const input = readFileSync(src)
let result
if (mode === 'export') {
  result = rust('export', input)
} else if (mode === 'import') {
  result = rust('convert', input)
} else {
  const { plugin } = await import('./plugin.mjs')
  const doc = await plugin(input.toString(), JSON.parse(rust('defaults')))
  result = rust('pack', JSON.stringify(doc))
}
writeFileSync(dst, result, { flag: 'wx', mode: 0o600 })
