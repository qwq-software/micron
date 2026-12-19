import test from 'node:test'
import assert from 'node:assert/strict'
import { execFileSync } from 'node:child_process'
import { mkdtempSync, writeFileSync, readFileSync, rmSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { zstdCompressSync } from 'node:zlib'
import { parseVectorNetworkBlob, parseFig, createEmptyFigDoc, encodeFigParts, assembleCanvasFig, createFigZip } from 'openfig-core'
import { exchange } from './exchange.mjs'
import { plugin } from './plugin.mjs'

test('Plugin → Micron → Kiwi archive → validated multi-page project', (t) => {
  const cwd = mkdtempSync(join(tmpdir(), 'micron-fig-'))
  t.after(() => rmSync(cwd, { recursive: true }))
  const run = (...args) =>
    execFileSync(
      process.execPath,
      [join(import.meta.dirname, 'cli.mjs'), ...args],
      { cwd, stdio: 'pipe' },
    )
  const path = (name) => join(cwd, name)
  writeFileSync(
    path('main.js'),
    `
    if(typeof process!=='undefined'||typeof require!=='undefined')throw Error('host access')
    const frame=micron.createFrame();frame.x=21.25;frame.y=-10
    const box=micron.createRectangle();frame.appendChild(box);box.resize(83.5,20)
    box.x=5.25;box.fills=[{type:'SOLID',color:{r:1,g:0,b:0},opacity:0.5}]
    await micron.loadFontAsync({family:'Inter',style:'Regular'})
    const text=micron.createText();text.characters='画布'
    micron.closePlugin()
  `,
  )
  run('plugin', 'main.js', 'a.micron')
  const unpack = name => JSON.parse(exchange('unpack', readFileSync(path(name))))
  assert.equal(readFileSync(path('a.micron')).subarray(0, 2).toString(), 'PK')
  const d = unpack('a.micron')
  assert.deepEqual(d.layers[2].style.text_align, [0, 0])
  d.pages.push('Icons')
  d.backgrounds.push(d.backgrounds[0])
  d.layers[2].page = 1
  Object.assign(d.layers[0], { flow: 1, gap: 12 })
  Object.assign(d.layers[0].style, { container: true, insets: [1, 2, 3, 4], alignment: 5,
    sizing: ['Fixed', 'Hug'], wrap: true, gap_y: 7 })
  Object.assign(d.layers[1].style, { corners: [1, 2, 3, 4], constraints: [3, 2], sizing: ['Fill', 'Fixed'] })
  Object.assign(d.layers[2].style, { line_height: 30, tracking: 2, paragraph: 6, decoration: 1, text_align: [1, 2] })
  writeFileSync(path('a.micron'), exchange('pack', JSON.stringify(d)))
  run('export', 'a.micron', 'a.fig')
  const archive = parseFig(new Uint8Array(readFileSync(path('a.fig'))))
  assert.equal(
    archive.nodes.find((n) => n.type === 'ROUNDED_RECTANGLE').transform.m02,
    5.25,
  )
  run('import', 'a.fig', 'b.micron')
  const out = unpack('b.micron')
  assert.deepEqual(out.pages, d.pages)
  const [, r, text] = out.layers
  assert.equal(archive.nodes.find(n => n.type === 'FRAME').stackMode, 'VERTICAL')
  for (const [i, keys] of [[0, ['container','insets','alignment','sizing','wrap','gap_y']],
    [1, ['corners','constraints','sizing']], [2, ['line_height','tracking','paragraph','decoration','text_align']]])
    for (const key of keys) assert.deepEqual(out.layers[i].style[key], d.layers[i].style[key], key)
  assert.equal(out.layers[0].gap, 12)
  assert.equal(r.parent, 0)
  assert.equal(r.fill, 0xff0000)
  assert.equal(r.style.alpha, 50)
  assert.deepEqual(r.style.subpixels[0], [27, -500])
  assert.deepEqual(r.style.subpixels[2], [84, -500])
  assert.equal(text.page, 1)
  assert.equal(text.content, '画布')
  assert.throws(() => run('import', 'a.fig', 'a.micron'), /EEXIST/)
})
test('Guest failure and runaway scripts abort', async () => {
  await assert.rejects(plugin('require("node:fs")', []), /require/)
  await assert.rejects(plugin('while(true){}', []), /interrupt/)
})

// Build Kiwi nodes directly: a matching mistake in the Micron exporter must not mask an import bug.
function archive(nodes) {
  const d = createEmptyFigDoc()
  d.nodes.push(...nodes)
  const parts = encodeFigParts(d)
  const canvasFig = assembleCanvasFig({ ...parts, messageCompressed: zstdCompressSync(parts.messageRaw) })
  return createFigZip({ canvasFig, meta: d.meta, thumbnail: d.thumbnail })
}

function layer(localID, owner, type) {
  return {
    guid: { sessionID: 0, localID }, type, name: type, phase: 'CREATED',
    parentIndex: { guid: { sessionID: 0, localID: owner }, position: 'a' + localID },
    size: { x: 120, y: 48 },
  }
}

function stackArchive(mode) {
  return archive([{
    ...layer(3, 1, 'FRAME'), stackMode: mode, stackHorizontalPadding: 7,
    stackVerticalPadding: 2, stackPaddingBottom: 4, stackSpacing: 10,
    stackPrimaryAlignItems: 'SPACE_BETWEEN', stackCounterAlignItems: 'MAX',
    stackCounterSizing: 'RESIZE_TO_FIT',
  }, {
    ...layer(4, 3, 'TEXT'), fontSize: 20, lineHeight: { units: 'PERCENT', value: 150 },
    letterSpacing: { units: 'PERCENT', value: -5 }, stackChildPrimaryGrow: 1,
    textDecoration: 'STRIKETHROUGH', verticalConstraint: 'SCALE',
  }, {
    ...layer(5, 3, 'RECTANGLE'), stackPositioning: 'ABSOLUTE', stackChildPrimaryGrow: 1,
  }])
}

test('Instance overrides survive two exchanges without altering the master', () => {
  const master = layer(3, 1, 'SYMBOL')
  const label = { ...layer(4, 3, 'TEXT'), textData: { characters: 'Default' } }
  const instance = { ...layer(5, 1, 'INSTANCE'), symbolData: {
    symbolID: master.guid,
    symbolOverrides: [{
      guidPath: { guids: [label.guid] },
      textData: { characters: 'Local' },
      fillPaints: [{ type: 'SOLID', color: { r: 0, g: 1, b: 0, a: 1 }, opacity: 1, visible: true }],
    }],
  } }
  let bytes = archive([master, label, instance])
  for (let i = 0; i < 2; i++) {
    const packed = exchange('convert', bytes)
    const { layers } = JSON.parse(exchange('unpack', packed))
    const child = layers.find(l => l.master_part != null)
    assert.ok(child)
    assert.equal(layers[child.master_part].content, 'Default')
    assert.equal(child.content, 'Local')
    assert.equal(child.fill, 0x00ff00)
    assert.ok(child.overrides.includes('fill') && child.overrides.includes('content'))
    bytes = exchange('export', packed)
  }
})

test('Direct Kiwi import: horizontal axes, absolute child, percentages and unsupported grid', () => {
  const read = mode => exchange('import', stackArchive(mode))
  const [frame, text, box] = JSON.parse(read('HORIZONTAL')).layers
  assert.equal(frame.flow, 2)
  assert.deepEqual(frame.style.insets, [2, 7, 4, 7])
  assert.equal(frame.style.distribute, true)
  assert.equal(frame.style.alignment, 6)
  assert.deepEqual(frame.style.sizing, ['Fixed', 'Hug'])
  assert.deepEqual(text.style.sizing, ['Fill', 'Fixed'])
  assert.equal(text.style.line_height, 30)
  assert.equal(text.style.tracking, -1)
  assert.equal(text.style.decoration, 2)
  assert.deepEqual(text.style.constraints, [0, 4])
  assert.equal(box.style.absolute, true)
  assert.deepEqual(box.style.sizing, ['Fixed', 'Fixed'])
  assert.throws(() => read('GRID'), /Unsupported FIG layout mode/)
})

test('External reader sees the vector topology, tangent deltas and rendered preview', () => {
  const [doc, layer] = JSON.parse(exchange('defaults'))
  Object.assign(layer, { name: 'Curve', kind: 3, w: 80, h: 60,
    points: [[0, 0], [1, 0], [1, 1], [0, 0]] })
  layer.style.curves = { 0: [0.25, 0.5, 0.75, 0.5] }
  doc.layers.push(layer)
  doc.order.push(0)
  const file = parseFig(new Uint8Array(exchange('export', exchange('pack', JSON.stringify(doc)))))
  const { vectorNetworkBlob } = file.nodes.find(n => n.type === 'VECTOR').vectorData
  const network = parseVectorNetworkBlob(file.message.blobs[vectorNetworkBlob].bytes)
  assert.equal(network.vertices.length, 3)
  assert.deepEqual(network.regions[0].loops, [[0, 1, 2]])
  assert.equal(network.segments[0].start.dx, 20)
  assert.equal(network.segments[0].end.dx, -20)
  assert.equal(network.segments[0].start.dy, 30)
  assert.equal(Buffer.from(file.thumbnail).readUInt32BE(16), 368)
})

test('Nested plugin frames keep fractional offsets and sibling order', async () => {
  const defaults = JSON.parse(exchange('defaults'))
  const doc = await plugin(`
    const a = micron.createFrame(), b = micron.createFrame()
    const x = micron.createEllipse(), y = micron.createRectangle()
    a.x = 0.25; b.x = 0.25; x.x = -1.25
    a.appendChild(b); b.appendChild(x); b.appendChild(y)
    y.fills = []; y.strokes = [{type:'SOLID',color:{r:0,g:0,b:1}}]
  `, defaults)
  assert.deepEqual(doc.layers.map(l => l.parent), [null, 0, 1, 1])
  assert.deepEqual(doc.order, [0, 1, 2, 3])
  assert.deepEqual(doc.layers[2].style.subpixels[0], [-1, 250])
  assert.equal(doc.layers[3].filled, false)
  assert.equal(doc.layers[3].style.stroke_color, 255)
})

test('Editable shapes, arrow network, prototype and timeline use native fields', () => {
  const [doc, base] = JSON.parse(exchange('defaults'))
  function add(name, kind) {
    const l = { ...structuredClone(base), name, kind, w: 288, h: 165, x: 122, y: 105 }
    doc.order.push(doc.layers.length)
    doc.layers.push(l)
    return l
  }
  const rect = add('Rectangle 1', 2)
  rect.fill = 0xd9d9d9
  rect.target = 1
  rect.interaction = { events: ['click','hover'], smart_ms: 450, overlay: true, condition: null }
  add('Target', 1)
  const arrow = add('Arrow 1', 14)
  Object.assign(arrow, { stroke: true, filled: false, w: 484, h: 241, points: [[0,1],[1,0]] })
  Object.assign(arrow.style, { endpoints: [0,3], weight: 2, stroke_position: 0, stroke_dash: [4,3] })
  add('Star', 12).style.radial = [7, 420]
  add('Polygon', 13).style.radial = [6, 382]
  add('Arc', 7).style.arc = [45, -75, 30]
  add('Slice', 16).slice_export = {scale: 2, format: 2, suffix: '@2x'}
  const key = {track: 4, ms: 0, ease: 2, x: 122, y: 105, w: 288, h: 165, angle: 0, opacity: 20}
  rect.style.keys = [key, {...key, ms: 500, opacity: 95, curve:[250,100,250,1000]}]
  doc.backgrounds[0].export = false
  doc.backgrounds[0].duration_ms = 4000
  const bytes = exchange('export', exchange('pack', JSON.stringify(doc)))
  const file = parseFig(new Uint8Array(bytes))
  const node = name => file.nodes.find(n => n.name === name)
  const r = node(rect.name)
  assert.equal(r.type, 'ROUNDED_RECTANGLE')
  assert.deepEqual(r.size, { x: 288, y: 165 })
  assert.equal(r.transform.m02,122)
  assert.equal(r.prototypeInteractions.length, 2)
  const link = r.prototypeInteractions[0].actions[0]
  assert.equal(link.transitionType, 'SMART_ANIMATE')
  assert.equal(link.navigationType, 'OVERLAY')
  assert.deepEqual(link.transitionNodeID, node('Target').guid)
  assert.ok(Math.abs(link.transitionDuration - .45) < 1e-6)
  const a = node(arrow.name)
  assert.equal(a.type,'VECTOR')
  assert.equal(a.size.y,0)
  assert.ok(Math.abs(a.size.x - Math.hypot(484,241)) < .001)
  assert.deepEqual(a.vectorData.normalizedSize,{x:100,y:0})
  assert.deepEqual(a.vectorData.styleOverrideTable,[{styleID:1,strokeCap:'ARROW_LINES'}])
  const network = parseVectorNetworkBlob(file.message.blobs[a.vectorData.vectorNetworkBlob].bytes)
  assert.equal(network.vertices.length,2)
  assert.deepEqual(a.dashPattern,[4,3])
  assert.equal(node('Polygon').type,'REGULAR_POLYGON')
  assert.equal(node('Star').count,7)
  assert.equal(node('Slice').exportSettings[0].imageType,'SVG')
  assert.ok(Math.abs(node('Arc').arcData.endingAngle + 1.25*Math.PI)<1e-6)
  const track = file.nodes.find(n=>n.type==='KEYFRAME_TRACK')
  const binding = r.parameterConsumptionMap.entries[0]
  assert.equal(binding.variableField,'OPACITY')
  const args = binding.variableData.value.expressionValue.expressionArguments
  const manual = args[1].value.keyframeTrackParameterValue.parameters[0].value.manual
  assert.deepEqual(manual.keyframeTrackId.guid,track.guid)
  const frames = file.nodes.filter(n=>n.type==='KEYFRAME')
  assert.equal(frames.length,2)
  assert.deepEqual(frames[1].parentIndex.guid,track.guid)
  assert.equal(Number(frames[1].timelinePosition),500000)
  assert.ok(Math.abs(frames[1].keyframeValue.value.floatValue-.95)<1e-6)
  const out = JSON.parse(exchange('unpack',exchange('convert',bytes)))
  assert.equal(out.backgrounds[0].export,false)
  assert.equal(out.backgrounds[0].duration_ms,4000)
  assert.deepEqual(out.layers[0].style.keys.map(k=>[k.ms,k.opacity]),[[0,20],[500,95]])
  assert.deepEqual(out.layers[0].style.keys[1].curve,[250,100,250,1000])
  assert.equal(out.layers[0].interaction.smart_ms,450)
  assert.equal(out.layers[0].target,1)
  assert.deepEqual(out.layers[2].style.endpoints,[0,3])
  assert.deepEqual(out.layers[3].style.radial,[7,420])
  assert.deepEqual(out.layers[5].style.arc,[45,-75,30])
  assert.deepEqual(out.layers[6].slice_export,doc.layers[6].slice_export)
})

test('Rectangle paint and directed arrow geometry match the wire format', () => {
  const [doc, base] = JSON.parse(exchange('defaults'))
  const rect = { ...structuredClone(base), name: 'Box', kind: 2,
    x: 16, y: 24, w: 80, h: 48, filled: true, stroke: false, fill: 0xff0000 }
  const arrow = { ...structuredClone(base), name: 'Edge', kind: 14,
    x: 10, y: 20, w: 40, h: 30, stroke: true, filled: false, points: [[0, 1], [1, 0]] }
  rect.style.stroke_join = 1
  Object.assign(arrow.style, { stroke_join: 1, endpoints: [0, 3], weight: 2, stroke_position: 0, stroke_color: 0 })
  doc.layers = [rect, arrow]
  doc.order = [0, 1]
  const file = parseFig(new Uint8Array(exchange('export', exchange('pack', JSON.stringify(doc)))))
  const box = file.nodes.find(n => n.name === 'Box')
  const edge = file.nodes.find(n => n.name === 'Edge')
  const solid = r => ({ type: 'SOLID', color: { r, g: 0, b: 0, a: 1 },
    opacity: 1, visible: true, blendMode: 'NORMAL' })
  for (const node of [box, edge]) {
    assert.equal(node.visible, true)
    assert.equal(node.opacity, 1)
    assert.equal(node.strokeJoin, 'MITER')
  }
  assert.deepEqual(box.size, { x: 80, y: 48 })
  assert.deepEqual(box.transform, { m00: 1, m01: 0, m02: 16, m10: 0, m11: 1, m12: 24 })
  assert.deepEqual(box.fillPaints, [solid(1)])
  assert.deepEqual(box.strokePaints, [])
  assert.deepEqual(edge.fillPaints, [])
  assert.deepEqual(edge.strokePaints, [solid(0)])
  assert.equal(edge.strokeAlign, 'INSIDE')
  assert.equal(edge.strokeWeight, 2)
  assert.deepEqual(edge.size, { x: 50, y: 0 })
  const transform = { m00: 0.8, m01: 0.6, m02: 10, m10: -0.6, m11: 0.8, m12: 50 }
  for (const [key, expected] of Object.entries(transform))
    assert.ok(Math.abs(edge.transform[key] - expected) < 1e-6, key)
  const network = parseVectorNetworkBlob(file.message.blobs[edge.vectorData.vectorNetworkBlob].bytes)
  assert.deepEqual(network.vertices, [{ x: 0, y: 0, styleID: 0 }, { x: 100, y: 0, styleID: 1 }])
  assert.deepEqual(network.segments, [{ start: { vertex: 0, dx: 0, dy: 0 },
    end: { vertex: 1, dx: 0, dy: 0 }, isStraight: true }])
})
