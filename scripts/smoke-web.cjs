// Real release build, isolated browser storage, no game test hooks. A failed
// first fetch and a held retry exercise both loading-state transitions.
const {chromium} = require('playwright-core')
const assert = require('node:assert/strict')
const fs = require('node:fs')
const path = require('node:path')
const http = require('node:http')
const {once} = require('node:events')
const dist = path.resolve(__dirname, '../dist')
const mime = {'.wasm':'application/wasm','.html':'text/html','.js':'text/javascript',
  '.png':'image/png','.svg':'image/svg+xml','.ogg':'audio/ogg','.ttf':'font/ttf','.ldtk':'application/json'}
const server = http.createServer((req,res)=>{
  const name = new URL(req.url,'http://localhost').pathname
  const file = path.resolve(dist, name==='/'?'index.html':'.'+name)
  if (!file.startsWith(dist+path.sep) || !fs.statSync(file,{throwIfNoEntry:false})?.isFile()) {
    res.writeHead(404).end()
    return
  }
  res.writeHead(200,{'Content-Type':mime[path.extname(file)]||'application/octet-stream',
    'Content-Length':fs.statSync(file).size,'Cache-Control':'no-store'})
  fs.createReadStream(file).pipe(res)
})

async function smoke() {
  server.listen(0,'127.0.0.1')
  await once(server,'listening')
  const browser = await chromium.launch({channel:'chrome',args:['--use-angle=swiftshader','--enable-unsafe-swiftshader',
    '--disable-dev-shm-usage','--autoplay-policy=document-user-activation-required']})
  const page = await browser.newPage({viewport:{width:960,height:540}})
  // Headless Chrome mutes the speakers. Check the samples CPAL actually schedules.
  await page.addInitScript(()=>{
    const start = AudioBufferSourceNode.prototype.start
    AudioBufferSourceNode.prototype.start = function(...args) {
      if (this.context.state==='running' && this.buffer?.getChannelData(0).some(v=>Math.abs(v)>0.0001)) {
        window.gameAudioPlaying = true
        AudioBufferSourceNode.prototype.start = start
      }
      return start.apply(this,args)
    }
  })
  const errors = []
  page.on('pageerror',err=>errors.push(err.message))
  const press = async key=>{
    await page.keyboard.press(key,{delay:220})
    await page.evaluate(()=>new Promise(resolve=>requestAnimationFrame(()=>requestAnimationFrame(()=>resolve()))))
  }
  const state = async expected=>{
    await page.waitForFunction(s=>document.title.endsWith('· '+s),expected,{timeout:65000})
    console.log(await page.title())
  }
  const slot = 'emiyashiro:local:save_data.json'
  const save = ()=>page.evaluate(k=>JSON.parse(localStorage.getItem(k)),slot)
  let count = 0, release
  const delayed = new Promise(resolve=>{release=resolve})
  await page.route('**/levels/dusk_coast.ldtk',async route=>{
    count++
    if (count===1) return route.fulfill({status:404,body:'missing'})
    if (count===2) await delayed
    await route.continue()
  })
  try {
    // Evaluating JS in Playwright can grant user activation. Wait for the
    // game to initialize audio before polling the menu title.
    const [music] = await Promise.all([
      page.waitForResponse('**/audio/music/menu.ogg',{timeout:65000}),
      page.goto('http://127.0.0.1:'+server.address().port)
    ])
    assert(music.ok())
    await state('Menu')
    await press('Shift')
    await page.waitForFunction(()=>window.gameAudioPlaying,null,{timeout:15000})
    console.log('Menu audio verified after keyboard input.')
    await press('Enter')
    await state('Load failed')
    await press('r')
    await state('Loading')
    await press('Escape')
    await state('Paused while loading')
    assert.equal(await save(),null)
    release()
    await press('Escape')
    await state('Dusk Coast / Lantern 1')
    assert(count>=2)
    await page.keyboard.down('d')
    await page.waitForFunction(key=>JSON.parse(localStorage.getItem(key))?.game_state.voyage.learned?.includes('dart'),slot,{timeout:15000})
    await page.keyboard.up('d')
    const first = await save()
    assert.equal(first.game_state.campaign.stage,'dusk_coast')
    assert(first.game_state.voyage.id)
    assert.deepEqual(first.game_state.voyage.learned,['dart'])
    await page.reload()
    await state('Menu')
    // Cinder Rise supplies its own vertical geometry and must not archive,
    // overwrite or resume the campaign even on a mid-climb restart.
    await press('c')
    await state('Cinder Rise / Lantern 1')
    await press('Space')
    await press('Escape')
    await state('Paused')
    await press('r')
    await state('Cinder Rise / Lantern 1')
    await press('Escape')
    await state('Paused')
    await press('q')
    await state('Menu')
    assert.deepEqual(await save(),first)
    // The drill uses the same stage without ever touching the campaign slot.
    await press('b')
    await state('Dusk Coast / Boss practice')
    await press('Escape')
    await state('Paused')
    await press('e')
    await press('p')
    await state('Dusk Coast / Phase II practice')
    await press('Escape')
    await state('Paused')
    await press('r')
    await state('Dusk Coast / Phase II practice')
    await press('Escape')
    await state('Paused')
    await press('q')
    await state('Menu')
    assert.deepEqual(await save(),first)
    await press('ArrowDown')
    await press('Enter')
    await state('Dusk Coast / Lantern 1')
    await page.waitForFunction(({slot,stamp})=>JSON.parse(localStorage.getItem(slot)).game_state.save_timestamp!==stamp,
      {slot,stamp:first.game_state.save_timestamp},{timeout:100000})
    const continued = await save()
    assert.equal(continued.game_state.voyage.id,first.game_state.voyage.id)
    assert(continued.game_state.play_time>first.game_state.play_time)
    assert.deepEqual(continued.game_state.voyage.learned,first.game_state.voyage.learned)
    assert.deepEqual(errors,[])
    console.log('Resume verified with a newer snapshot of the same run.')
  } catch (error) {
    console.error('Last state', await page.title(), 'map requests',count,errors)
    await page.screenshot({path:'web-smoke-failure.png',timeout:10000}).catch(()=>{})
    throw error
  } finally {
    release()
    await browser.close()
  }
}
smoke().catch(e=>{console.error(e);process.exitCode=1}).finally(()=>server.close())
