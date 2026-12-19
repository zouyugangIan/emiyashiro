// Run with node --test art/return_tide/check.mjs. Only local files are read.
import {test} from 'node:test'
import assert from 'node:assert/strict'
import {execFileSync} from 'node:child_process'
import {readFileSync} from 'node:fs'
import {fileURLToPath} from 'node:url'
import {strips} from './effects.mjs'
import catalog from './catalog.js'
import RangeRoom from './range.js'

const asset = path => fileURLToPath(new URL('../../assets/'+path,import.meta.url))
const directory = 'images/return_tide/'
const atlas = JSON.parse(readFileSync(asset(directory+'atlas.json')))
function decode(path,...options) {
  return execFileSync('ffmpeg',['-v','error','-xerror','-i',asset(path),...options,'pipe:1'],
    {maxBuffer:12*1024*1024})
}

for (const [key,sheet] of Object.entries(atlas.sheets)) {
  test(key+' · dimensions, crop bounds, alpha and gutters',()=>{
    const file = directory+key+'.png', png = readFileSync(asset(file))
    const [width,height] = sheet.size
    assert.equal(png.readUInt32BE(16),width)
    assert.equal(png.readUInt32BE(20),height)
    assert.equal(png[25],6) // RGBA
    const pixels = decode(file,'-pix_fmt','rgba','-f','rawvideo')
    const alpha = (x,y) => pixels[4*(width*y+x)+3]
    const check = (id,[l,t,r,b])=>{
      assert(l>=0 && t>=0 && r<=width && b<=height && r>l && b>t)
      let solid = 0
      for (let y=t;y<b;y++) for (let x=l;x<r;x++) {
        if (alpha(x,y)>(key==='fx' ? 64 : 128)) solid++ // chase fades to 29%
        // Low-alpha paint residue up to 8/255 is below the inventory cut threshold.
        if (x===l || x===r-1 || (y===t && !['rail','foot'].includes(id)) ||
            (y===b-1 && !['cap','rail'].includes(id))) {
          assert(alpha(x,y)<=8,id+' crosses its cell at '+x+','+y)
        }
      }
      assert(solid>64 && solid<(r-l)*(b-t)*.95, id+' empty or opaque')
    }
    if (sheet.items) {
      assert.deepEqual(sheet.items,catalog[key].map(({id,name,rect})=>({id,name,rect})))
      for (const {id,rect} of sheet.items) check(id,rect)
      for (let y=0;y<height;y++) for (let x=0;x<width;x++) {
        if (alpha(x,y)>8 && !sheet.items.some(({rect:[l,t,r,b]})=>x>=l && x<r && y>=t && y<b)) {
          assert.fail('unassigned pixel at '+x+','+y)
        }
      }
    } else {
      const [w,h] = sheet.cell
      for (let i=0;i<width*height/(w*h);i++) {
        const l = i%sheet.columns*w, t = Math.floor(i/sheet.columns)*h
        check(sheet.ids?.[i] || 'frame '+i,[l,t,l+w,t+h])
      }
      if (key==='field') {
        assert.deepEqual(sheet.ids,catalog.field)
        const edge = (col,y)=>pixels.subarray(4*(width*y+col*w),4*(width*y+col*w+w))
        for (const [col,y] of [[0,255],[1,255],[2,128]]) assert.deepEqual(edge(1,128),edge(col,y))
      } else {
        assert.deepEqual(sheet.rows.map(({id})=>id),catalog.effects)
        assert.deepEqual(sheet.rows,strips.map(([id,,ticks,loop])=>({id,ticks,loop})))
      }
    }
  })
}

test('all ten sounds decode to mono 48 kHz without clipping',()=>{
  assert.deepEqual(Object.keys(atlas.sounds),[...catalog.weapons.map(w=>w.id),...catalog.effects])
  for (const file of Object.values(atlas.sounds)) {
    const bytes = readFileSync(asset(file))
    const header = bytes.indexOf('vorbis')
    assert(header>0)
    assert.equal(bytes[header+10],1)
    assert.equal(bytes.readUInt32LE(header+11),48000)
    const pcm = decode(file,'-f','f32le')
    const peak = new Float32Array(pcm.buffer,pcm.byteOffset,pcm.length/4)
      .reduce((max,s)=>Math.max(max,Math.abs(s)),0)
    assert(peak>.15 && peak<.95, file+' peak '+peak)
  }
})

function run(room,n,dir=0) {
  for (let i=0;i<n;i++) room.tick(dir)
}
const result = [
  [[0,14,6],[0,14,6]],
  [[0,7,6],[3,6,6]],
  [[5,14,0],[5,14,0]],
  [[0,14,6],[0,14,6]]
]
catalog.weapons.forEach((w,i)=>{
  test(w.id+' · one hit per leg, recall stays, chase travels',()=>{
    for (const chase of [false,true]) {
      const room = new RangeRoom(w)
      const start = room.actor.x
      room.launch()
      run(room,w.steps-1)
      assert.equal(room.bolt.mode,'draw')
      run(room,w.flight+1)
      assert.equal(room.bolt.mode,'eye')
      assert(room.canPursue())
      room.launch(chase)
      run(room,25)
      assert.equal(room.bolt,null)
      assert.equal(room.actor.x>start,chase)
      assert.deepEqual(room.targets.map(t=>t.hp),result[i][Number(chase)])
    }
  })
})
test('miss and expiry never manufacture a second hit',()=>{
  const room = new RangeRoom(catalog.weapons[0])
  room.actor.face = -1
  room.launch()
  run(room,30)
  assert.equal(room.bolt,null)
  assert(room.lock>0)
  run(room,18)
  room.actor.face = 1
  room.launch()
  run(room,110)
  assert.equal(room.bolt,null)
  assert.equal(room.targets[0].hp,2)
})
test('lift kill gives a single directional jump, diving lands',()=>{
  const room = new RangeRoom(catalog.weapons[0])
  run(room,28,1)
  room.cut(true)
  assert(room.ember)
  room.jump(-1)
  assert.equal(room.ember,null)
  assert(room.actor.vx<0)
  run(room,18)
  room.cut(true)
  assert(room.diving)
  run(room,20)
  assert(room.actor.ground && !room.diving)
})
test('wall kick clears the rail, land on upper deck, pick up a relic',()=>{
  const room = new RangeRoom(catalog.weapons[0])
  run(room,34,-1)
  room.jump()
  run(room,52,-1)
  assert(room.actor.wall)
  room.jump()
  run(room,18,1)
  run(room,41)
  assert.equal(room.actor.y,306)
  run(room,60,1)
  room.jump()
  run(room,45,1)
  assert(room.collected)
})
