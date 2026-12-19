// node art/return_tide/build.mjs — no npm packages. FFmpeg needs librsvg + libvorbis.
import {execFileSync} from 'node:child_process'
import {mkdirSync, mkdtempSync, readFileSync, writeFileSync, unlinkSync, rmdirSync} from 'node:fs'
import {tmpdir} from 'node:os'
import {join} from 'node:path'
import {fileURLToPath} from 'node:url'
import catalog from './catalog.js'
import {effects, strips} from './effects.mjs'
import {synth, rate} from './sound.mjs'

process.chdir(fileURLToPath(new URL('.', import.meta.url)))
const images = '../../assets/images/return_tide'
const audio = '../../assets/audio/sfx/return_tide'
mkdirSync(images, {recursive:true})
mkdirSync(audio, {recursive:true})
const ffmpeg = (args, input) => execFileSync('ffmpeg', ['-v','error','-y',...args], {input})

function rasterize(source, name) {
  // librsvg returns premultiplied BGRA. Bevy's PNG loader expects straight alpha.
  ffmpeg(['-i',source,'-vf','format=gbrap,unpremultiply=inplace=1,format=rgba',
          '-frames:v','1','-compression_level','9',join(images,name+'.png')])
}
const temp = mkdtempSync(join(tmpdir(), 'return-tide-'))
const source = join(temp, 'fx.svg')
writeFileSync(source, effects())
try {
  rasterize('field.svg', 'field')
  rasterize('volley.svg', 'volley')
  rasterize(source, 'fx')
} finally {
  unlinkSync(source)
  rmdirSync(temp)
}

const book = {
  version:1, tick_hz:60, rect:'left,top,right_exclusive,bottom_exclusive',
  sheets:{}, sounds:{}
}
for (const [name,items] of Object.entries({weapons:catalog.weapons, relics:catalog.relics})) {
  const png = readFileSync(join(images,name+'.png'))
  book.sheets[name] = {
    size:[png.readUInt32BE(16),png.readUInt32BE(20)],
    items:items.map(({id,name,rect}) => ({id,name,rect}))
  }
}
book.sheets.field = {size:[512,384], cell:[128,128], columns:4, ids:catalog.field}
book.sheets.fx = {size:[1024,768], cell:[128,128], columns:8,
  rows:strips.map(([id,,ticks,loop]) => ({id,ticks,loop}))}
for (const key of [...catalog.weapons.map(w=>w.id), ...catalog.effects]) {
  const samples = synth(key)
  ffmpeg(['-f','f32le','-ar',String(rate),'-ac','1','-i','pipe:0','-c:a','libvorbis',
    '-q:a','5','-fflags','+bitexact','-flags:a','+bitexact',join(audio,key+'.ogg')],samples)
  book.sounds[key] = 'audio/sfx/return_tide/'+key+'.ogg'
}
writeFileSync(join(images,'atlas.json'), JSON.stringify(book,null,2)+'\n')
