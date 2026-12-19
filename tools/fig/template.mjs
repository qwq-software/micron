// Rebuild the empty archive (schema + default pages) from the locked toolchain.
import { createEmptyFigDoc, encodeFigParts, assembleCanvasFig, createFigZip } from 'openfig-core'
import { zstdCompressSync } from 'node:zlib'
import { writeFileSync } from 'node:fs'
const d = createEmptyFigDoc()
const parts = encodeFigParts(d)
const canvasFig = assembleCanvasFig({ ...parts, messageCompressed: zstdCompressSync(parts.messageRaw) })
writeFileSync(new URL('../../crates/micron-fig/src/empty.fig', import.meta.url),
  createFigZip({ canvasFig, meta: d.meta, thumbnail: d.thumbnail }))
