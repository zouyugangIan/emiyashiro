// Works from file://. No server, network calls or campaign save access.
const el = id => document.getElementById(id)
const ctx = el('field').getContext('2d')
ctx.scale(2,2)
const sheets = {}, sounds = {}, keys = new Set()
const root = '../../assets/'
const files = {
  field:'return_tide/field', fx:'return_tide/fx', weapons:'return_tide/weapons', relics:'return_tide/relics',
  coast:'levels/dusk_coast', harbor:'levels/inverted_harbor', enemies:'levels/bestiary',
  bridge:'levels/viaduct', deck:'levels/balcony'
}
let room, night = false, muted = false, selected = 0, relic = 0
function play(id) {
  if (muted || !sounds[id]) return
  const sound = sounds[id]
  sound.currentTime = 0
  sound.play().catch(() => {
    if (sound.error) el('mute').textContent = '音效不可用'
  })
}

function paint(c, sheet, rect, x, y, size) {
  const [l,t,r,b] = rect, w = r-l, h = b-t, scale = size/Math.max(w,h)
  c.drawImage(sheets[sheet],l,t,w,h,x-w*scale/2,y-h*scale/2,w*scale,h*scale)
}

function icon(canvas, sheet, item) {
  const c = canvas.getContext('2d')
  c.clearRect(0,0,canvas.width,canvas.height)
  paint(c,sheet,item.rect,canvas.width/2,canvas.height/2,canvas.width*.96)
}

function populate(sheet, select) {
  tide[sheet].forEach((item,i) => {
    const button = document.createElement('button'), canvas = document.createElement('canvas')
    button.title = item.name
    button.setAttribute('aria-label',item.name)
    canvas.width = canvas.height = 180
    icon(canvas,sheet,item)
    button.append(canvas)
    if (sheet==='relics') button.append(item.name)
    button.onclick = () => select(i)
    el(sheet).append(button)
  })
}
function mark(sheet,i) {
  Array.from(el(sheet).children,(b,j)=>b.setAttribute('aria-pressed',i===j))
}
function equip(i) {
  selected = i
  const w = tide.weapons[i]
  room = new RangeRoom(w,play)
  icon(el('hero'),'weapons',w)
  el('counter').textContent = '0'+(i+1)+' / 04'
  for (const key of ['name','line','tip']) el(key).textContent = w[key]
  mark('weapons',i)
  draw()
}
function display(i) {
  relic = i
  const r = tide.relics[i]
  el('relic').textContent = r.name
  el('place').textContent = r.place+'　·　第 '+r.col+' 列'
  el('perk').textContent = r.perk
  el('trial').textContent = r.trial
  mark('relics',i)
  room.collected = false
}

function sprite(id,x,y,size,rotation=0,height=size,frame=0) {
  const index = tide.field.indexOf(id), fx = index===-1
  const col = fx?frame:index%4, row = fx?tide.effects.indexOf(id):Math.floor(index/4)
  ctx.save()
  ctx.translate(x,420-y)
  ctx.rotate(rotation)
  ctx.drawImage(fx?sheets.fx:sheets.field,col*128,row*128,128,128,-size/2,-height/2,size,height)
  ctx.restore()
}

function scenery() {
  ctx.drawImage(night?sheets.harbor:sheets.coast,0,0,800,420)
  const mist = ctx.createLinearGradient(0,0,0,420)
  mist.addColorStop(0,'#080f2266')
  mist.addColorStop(.42,'#0d1c3508')
  mist.addColorStop(1,'#090e2777')
  ctx.fillStyle = mist
  ctx.fillRect(0,0,800,420)
  for (const [l,r,y] of room.ledges) {
    const n = Math.round((r-l)/(l ? 96 : 128)), w = (r-l)/n
    for (let i=0;i<n;i++) ctx.drawImage(l?sheets.deck:sheets.bridge,l+i*w,420-y,w+.3,l?28:126)
    ctx.fillStyle = l?'#97ffe3':'#ffdc98'
    ctx.fillRect(l,419-y,r-l,2)
  }
  for (let i=0;i<5;i++) sprite(['foot','rail','rail','rail','cap'][i],105,91+i*54,54)
  sprite('plinth',668,182,40)
  if (!room.collected) paint(ctx,'relics',tide.relics[relic].rect,668,200+3*Math.sin(room.ticks/20),46)
}

// The production bestiary has irregular cuts and sole/thorax pivots.
const skins = [
  [[51,92,323,267,185,260],[402,92,693,267,541,260],.225],
  [[65,338,322,643,144,530],[384,443,719,636,473,520],.25],
  [[65,662,304,1018,139,1012],[346,667,643,1014,450,1008],.30]
]
function target(enemy) {
  if (!enemy.hp) return
  const skin = skins[enemy.kind], s = skin[2]
  const [l,t,r,b,ox,oy] = skin[Math.floor(room.ticks/(enemy.kind===1?9:32))%2]
  ctx.save()
  ctx.translate(enemy.x,420-(enemy.kind===1?enemy.y:enemy.y-enemy.half))
  if (enemy.flash) ctx.filter = 'brightness(2)'
  ctx.drawImage(sheets.enemies,l,t,r-l,b-t,(l-ox)*s,(t-oy)*s,(r-l)*s,(b-t)*s)
  ctx.restore()
}

function trajectory(b, p) {
  if (!b || b.mode==='draw') return
  const returning = b.mode==='recall', follow = b.mode==='chase'
  const x = returning?b.end.x:p.x, y = returning?b.end.y:p.y
  const angle = Math.atan2(y-b.y,b.x-x), length = Math.hypot(x-b.x,y-b.y)
  if (b.mode==='eye') {
    ctx.save()
    ctx.beginPath()
    ctx.moveTo(x,420-y)
    ctx.lineTo(b.x,420-b.y)
    ctx.lineWidth=3.2
    ctx.strokeStyle='#071a34de'
    ctx.stroke()
    ctx.lineWidth=1.65
    ctx.strokeStyle='#fff5c4'
    ctx.setLineDash([10,4])
    ctx.lineDashOffset = room.ticks*-.75
    ctx.stroke()
    ctx.restore()
    const size = Math.min(58,26+(96-b.age)*1.8)
    sprite('eye',b.x,b.y,size,0,size,Math.floor(b.age/4)%8)
  } else {
    if (returning || follow) sprite('line',(b.x+x)/2,(b.y+y)/2,length,angle,74)
    const rotation = [angle+(returning?Math.PI:0),b.age*.31,0,-.35*b.face][selected]
    sprite(room.weapon.id,b.x,b.y,selected===0?58:45,rotation)
  }
}

function report() {
  const b = room.bolt, p = room.actor
  const messages = {draw:'蓄势', out:'投出', eye:'松开方向收线　·　朝目标追身', recall:'收线', chase:'追身'}
  const down = room.targets.filter(t=>!t.hp).length
  const idle = p.wall ? '攀壁　·　跳跃蹬离' : down===3?'清场　·　R 再来一次':room.ember?'借火　·　按跳反弹':'按 H 投出'+room.weapon.name
  const text = b?(b.mode==='eye' && !room.canPursue()?'按 H 收线':messages[b.mode]):room.lock?'收势':idle
  if (el('status').textContent!==text) {
    el('status').textContent = text
    el('throw').querySelector('span').textContent = b?.mode==='eye'?'收线':'投出'
  }
  const score = down+' / 3'+(room.collected?'　✧':'')
  if (el('score').textContent!==score) el('score').textContent = score
  el('follow').disabled = !room.canPursue()
  el('throw').disabled = room.diving || !!room.lock || !!b && b.mode!=='eye'
  const label = p.ground ? ' 挑飞' : ' 俯冲'
  if (el('heavy').lastChild.data!==label) el('heavy').lastChild.data = label
}
function draw() {
  scenery()
  const p = room.actor
  room.targets.forEach(target)
  const e = room.ember
  if (e) sprite('ember',e.x,e.y,44+4*Math.sin(e.age*.3))
  trajectory(room.bolt,p)
  const glow = ctx.createRadialGradient(p.x,420-p.y,4,p.x,420-p.y,50)
  glow.addColorStop(0,'#fffbcbbd')
  glow.addColorStop(1,'#ffac3100')
  ctx.fillStyle = glow
  ctx.fillRect(p.x-50,370-p.y,100,100)
  sprite('lantern',p.x,p.y+2*Math.sin(room.ticks*.1),72,p.vx*.025)
  if (room.diving) sprite('chase',p.x,p.y,88,Math.PI/2,88,3)
  if (room.slash) {
    ctx.save()
    ctx.translate(p.x,420-p.y)
    ctx.scale(p.face,1)
    ctx.rotate((7-room.slash)*.14+(room.strikeAngle||0))
    ctx.beginPath()
    ctx.moveTo(0,-55)
    ctx.bezierCurveTo(108,-76,119,42,16,56)
    ctx.bezierCurveTo(81,20,85,-48,0,-55)
    ctx.fillStyle='#fff9d1'
    ctx.strokeStyle='#fc6438'
    ctx.lineWidth=3
    ctx.fill()
    ctx.stroke()
    ctx.restore()
  }
  for (const fx of room.effects) {
    sprite(fx.id,fx.x,fx.y,104,fx.angle,104,Math.floor(fx.age/(fx.id==='collect'?4:2)))
  }
  report()
}

function direction() {
  return Number(keys.has('KeyD')||keys.has('ArrowRight')) - Number(keys.has('KeyA')||keys.has('ArrowLeft'))
}
function controls() {
  el('reset').onclick = () => equip(selected)
  el('throw').onclick = () => room.launch()
  el('follow').onclick = () => room.launch(true)
  el('slash').onclick = () => room.cut()
  el('heavy').onclick = () => room.cut(true)
  el('jump').onclick = () => room.jump(direction())
  el('mute').onclick = () => {
    muted = !muted
    el('mute').textContent = muted?'音效关':'音效开'
    el('mute').setAttribute('aria-pressed',muted)
    if (muted) Object.values(sounds).forEach(a=>a.pause())
    else play('eye')
  }
  el('sky').onclick = () => {
    night = !night
    el('sky').textContent = (night?'倒悬港湾':'黄昏海岸')+'　⇄'
  }
  for (const [id,key] of [['left','ArrowLeft'],['right','ArrowRight']]) {
    el(id).onpointerdown = e => {
      el(id).setPointerCapture(e.pointerId)
      keys.add(key)
    }
    el(id).onlostpointercapture = () => keys.delete(key)
  }
  window.onkeydown = e => {
    if (e.altKey || e.metaKey || e.ctrlKey) return
    if (['ArrowLeft','ArrowRight','ArrowUp','ArrowDown','Space'].includes(e.code)) e.preventDefault()
    if (e.repeat) return
    keys.add(e.code)
    if (e.code==='KeyH') {
      const gap = (room.bolt?.x ?? 0)-room.actor.x
      room.launch(direction()!==0 && (Math.abs(gap)<24 || direction()*gap>0))
    }
    if (['Space','KeyW','ArrowUp'].includes(e.code)) room.jump(direction())
    if (e.code==='KeyJ') room.cut()
    if (e.code==='KeyK' && (keys.has('KeyS') || keys.has('ArrowDown'))) room.cut(true)
    if (e.code==='KeyR') equip(selected)
    if (/^Digit[1-4]$/.test(e.code)) equip(Number(e.code.slice(-1))-1)
  }
  window.onkeyup = e => keys.delete(e.code)
  window.onblur = () => keys.clear()
}
let last = 0, remainder = 0
function frame(now) {
  remainder += Math.min(100,now-last)*.06
  last = now
  while (remainder>=1) {
    room.tick(direction())
    remainder--
  }
  draw()
  requestAnimationFrame(frame)
}

async function start() {
  await Promise.all(Object.entries(files).map(async ([id,file])=>{
    const img = new Image()
    await new Promise((resolve,reject)=>{
      img.onload = resolve
      img.onerror = reject
      img.src = root+'images/'+file+'.png'
    })
    sheets[id] = img
  }))
  for (const id of [...tide.weapons.map(w=>w.id), ...tide.effects]) {
    sounds[id] = new Audio(root+'audio/sfx/return_tide/'+id+'.ogg')
  }
  for (const id of ['swing','hit']) sounds[id] = new Audio(root+'audio/sfx/combat/'+id+'.ogg')
  populate('weapons', equip)
  populate('relics', display)
  equip(0)
  display(0)
  controls()
  requestAnimationFrame(frame)
}
start().catch(error => {
  el('status').textContent='素材加载失败，请保留仓库目录结构'
  console.error(error)
})
