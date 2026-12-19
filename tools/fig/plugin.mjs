import { getQuickJS } from 'quickjs-emscripten'

// This bootstrap runs entirely inside the guest. No host objects cross the boundary.
const bootstrap = `
const page={type:'PAGE',name:'Page 1',children:[],selection:[]}
let count=0
function appendChild(child){
  if(child===page||!child.parent)throw Error("Invalid child")
  for(let p=this;p;p=p.parent)if(p===child)throw Error("Cyclic parent")
  child.parent.children.splice(child.parent.children.indexOf(child),1)
  child.parent=this
  this.children.push(child)
}
page.appendChild=appendChild
function create(type){
  if(++count>1000)throw Error("Too many nodes")
  const n={type,name:type,x:0,y:0,width:100,height:100,visible:true,opacity:1,locked:false,
    fills:[{type:'SOLID',color:{r:0.77,g:0.77,b:0.77}}],strokes:[],strokeWeight:1,
    parent:page,resize(w,h){this.width=w;this.height=h}}
  if(type==='FRAME')Object.assign(n,{children:[],appendChild,clipsContent:true})
  if(type==='TEXT')Object.assign(n,{fontSize:12,characters:''})
  page.children.push(n)
  return n
}
globalThis.micron={currentPage:page,createFrame:()=>create('FRAME'),
  createRectangle:()=>create('RECTANGLE'),createEllipse:()=>create('ELLIPSE'),
  createText:()=>create('TEXT'),closePlugin(){},loadFontAsync:async()=>{}}
function serialize(){
  const nodes=[]
  function visit(n,parent){
    const {type,name,width,height,visible,locked,opacity,cornerRadius,clipsContent,characters,fontSize,fills,strokes,strokeWeight}=n
    const {x,y}=n
    const index=nodes.push({type,name,width,height,x,y,parent,visible,locked,opacity,cornerRadius,clipsContent,characters,fontSize,fills,strokes,strokeWeight})-1
    for(const c of n.children??[])visit(c,index)
  }
  for(const c of page.children)visit(c,null)
  return JSON.stringify(nodes)
}
`

export async function plugin(source, defaults) {
  const engine = await getQuickJS()
  const rt = engine.newRuntime()
  rt.setMemoryLimit(16 * 1024 * 1024)
  rt.setMaxStackSize(512 * 1024)
  const deadline = Date.now() + 1500
  rt.setInterruptHandler(() => Date.now() > deadline)
  const vm = rt.newContext()
  function evaluate(code) {
    const handle = vm.unwrapResult(vm.evalCode(code))
    try {
      return vm.getString(handle)
    } finally {
      handle.dispose()
    }
  }
  let nodes
  try {
    evaluate(bootstrap + '\n""')
    evaluate(
      'globalThis.done=false; globalThis.failure=""; (async()=>{\n' +
        source +
        '\n})().then(()=>done=true,e=>failure=String(e)); ""',
    )
    vm.unwrapResult(rt.executePendingJobs())
    nodes = JSON.parse(
      evaluate(
        'if(!done)throw Error(failure||"Unresolved plugin");serialize()',
      ),
    )
  } finally {
    vm.dispose()
    rt.dispose()
  }
  if (!Array.isArray(nodes) || !nodes.length || nodes.length > 1000)
    throw Error('Expected 1–1000 nodes')
  return buildDocument(nodes, defaults)
}

function pack(c) {
  return ['r', 'g', 'b'].reduce((v, k) => {
    if (!Number.isFinite(c[k]) || c[k] < 0 || c[k] > 1)
      throw Error('Invalid RGB')
    return v * 256 + Math.round(c[k] * 255)
  }, 0)
}

// The guest emits parents before children in paint order. Keep exact origins
// until the final coordinate conversion, including for nested fractional frames.
function buildDocument(nodes, [doc, template]) {
  const kinds = new Map([['FRAME', 1], ['RECTANGLE', 2], ['TEXT', 4], ['ELLIPSE', 7]])
  const origins = []
  doc.title = 'Plugin output'
  for (const [index, n] of nodes.entries()) {
    const { parent } = n
    if (parent !== null && (!Number.isInteger(parent) || parent < 0 || parent >= index))
      throw Error('Invalid parent')
    const [x, y, depth] = parent === null ? [0, 0, 0] : origins[parent]
    if (depth >= 100) throw Error('Document too complex')
    if (![n.x, n.y, n.width, n.height].every(Number.isFinite))
      throw Error('Invalid dimension')
    const kind = kinds.get(n.type)
    if (!kind) throw Error('Unsupported node: ' + n.type)
    const l = structuredClone(template)
    Object.assign(l, {
      kind,
      parent,
      name: n.name || n.type,
      visible: n.visible !== false,
      locked: !!n.locked,
      clip: !!n.clipsContent,
      opacity: Math.round((n.opacity ?? 1) * 100),
      radius: Math.round(n.cornerRadius ?? 0),
    })
    const coords = [x + n.x, y + n.y, n.width, n.height]
    origins.push([coords[0], coords[1], depth + 1])
    for (const [a, k] of ['x', 'y', 'w', 'h'].entries()) {
      const raw = coords[a]
      l[k] = Math.round(raw)
      l.style.subpixels[a] = [l[k], Math.round((raw - l[k]) * 1000)]
    }
    for (const [field, enabled] of [
      ['fills', 'filled'],
      ['strokes', 'stroke'],
    ]) {
      const paints = (n[field] ?? []).filter((p) => p.visible !== false)
      const p = paints[0]
      if (paints.length > 1 || (p && p.type !== 'SOLID'))
        throw Error('Unsupported paint on ' + l.name)
      l[enabled] = !!p
      if (!p) continue
      const alpha = Math.round((p.opacity ?? 1) * (p.color.a ?? 1) * 100)
      if (enabled === 'filled') {
        l.fill = pack(p.color)
        l.style.alpha = alpha
      } else {
        l.style.stroke_color = pack(p.color)
        l.style.stroke_alpha = alpha
        l.style.weight = Math.round(n.strokeWeight ?? 1)
      }
    }
    if (kind === 4) {
      l.style.text_align = [0, 0]
      l.content = n.characters ?? ''
      l.font_size = Math.round(n.fontSize ?? 12)
    }
    doc.layers.push(l)
    doc.order.push(index)
  }
  return doc
}
