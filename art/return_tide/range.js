// A single, isolated asset test room. World coordinates in px, +Y up, 60 steps/s.
// Static targets intentionally use predictable centres for testing hit frames.
class RangeRoom {
  constructor(weapon, sound = () => {}) {
    this.weapon = weapon
    this.sound = sound
    this.ticks = 0
    this.effects = []
    this.ledges = [[0,800,64], [192,343,276], [572,724,167]]
    this.targets = [
      {kind:0, x:412, y:80, hp:5, half:16},
      {kind:2, x:526, y:104, hp:14, half:40},
      {kind:1, x:445, y:280, hp:6, half:16}
    ]
    this.actor = {x:weapon.id==='anchor'?320:260, y:weapon.id==='anchor'?306:94, vx:0, vy:0, face:1, ground:true}
    this.wallTime = 72
    this.lock = 0
    this.slash = 0
    this.diving = false
    this.spentJump = this.spentChase = false
    this.bolt = this.ember = null
  }

  fx(id, pos, angle=0) {
    this.effects.push({id,x:pos.x,y:pos.y,angle,age:0})
    this.sound(id)
  }

  canPursue() {
    const b = this.bolt, p = this.actor
    return b?.mode==='eye' && !this.spentChase && Math.hypot(p.x-b.x,p.y-b.y)<=352
  }

  launch(follow = false) {
    const p = this.actor, b = this.bolt
    if (this.lock || this.diving) return
    if (!b) {
      this.bolt = {mode:'draw', age:0, face:p.face, seen:new Set()}
    } else if (b.mode==='eye') {
      b.mode = follow && this.canPursue() ? 'chase' : 'recall'
      b.age = 0
      b.start = {x:b.x,y:b.y}
      b.end = {x:p.x,y:p.y}
      b.seen.clear()
      if (b.mode==='chase') {
        this.spentChase = true
        p.wall = p.ground = false
        this.fx('chase', p, Math.atan2(p.y-b.y,b.x-p.x))
      } else this.fx('recall', b)
    }
  }

  jump(dir = 0) {
    const p = this.actor, e = this.ember
    if (this.bolt?.mode==='chase' || this.diving) return
    if (e && !this.spentJump && Math.abs(p.x-e.x)<=64 && Math.abs(p.y-30-e.y)<=56) {
      this.spentJump = true
      this.ember = null
      p.vx = (dir || p.face)*5
      this.fx('spring', e)
    } else if (p.wall) {
      p.vx = 8
      p.wall = false
      this.fx('kick', p)
    } else if (!p.ground) return
    p.vy = 10
    p.ground = false
  }

  hit(target, amount, close=false) {
    if (target.hp<=0) return
    target.hp = Math.max(0,target.hp-amount)
    target.flash = 9
    if (!target.hp) {
      this.effects.push({id:'kick', x:target.x, y:target.y, angle:-1, age:0})
      if (close && !this.spentJump) {
        this.ember = {x:target.x, y:target.y+target.half, age:0}
      }
    }
  }

  cut(heavy = false) {
    const p = this.actor
    if (this.slash || this.diving || this.bolt?.mode==='chase') return
    if (heavy && !p.ground) {
      p.wall = false
      p.vy = -14
      this.diving = true
      return
    }
    this.strike(heavy?'lift':'cut')
  }

  strike(style) {
    const p = this.actor, lift = style==='lift', dive = style==='dive'
    this.strikeAngle = lift ? -1.12 : dive ? 1.12 : 0
    this.slash = lift ? 18 : 13
    this.sound('swing')
    let connected = false
    for (const t of this.targets) {
      const d = (t.x-p.x)*p.face
      const within = dive ? Math.abs(d)<=66 : d>=-22 && d<=83
      if (t.hp && within && Math.abs(t.y-p.y)<t.half+(lift?55:29)) {
        this.hit(t,lift?8:dive?7:6,true)
        if (lift && t.hp && t.kind!==1) {
          t.rest ??= t.y
          t.vy = 8
        }
        connected = true
      }
    }
    if (connected) {
      this.lock = Math.max(0,this.lock-12)
      this.sound('hit')
    }
  }

  move(dir) {
    const p = this.actor
    if (dir) p.face = dir
    p.x = Math.max(139,Math.min(766,p.x+dir*4+p.vx))
    p.vx *= .87
    p.wall = !this.diving && p.x<=139 && p.y>94 && this.wallTime>0 && (dir<0 || p.wall && !dir)
    if (p.wall) {
      this.wallTime--
      p.y = Math.min(311,p.y+(dir<0?2.5:0))
      p.vy = 0
      p.face = 1
      return
    }
    p.vy -= .34
    if (p.y+p.vy>383) p.vy = 383-p.y
    p.ground = false
    for (const [l,r,y] of this.ledges) {
      if (p.x>=l && p.x<=r && p.y>=y+30 && p.y+p.vy<=y+30) {
        p.y = y+30
        p.vy = 0
        p.ground = true
        this.spentJump = this.spentChase = false
        this.wallTime = 72
        if (this.diving) {
          this.diving = false
          this.strike('dive')
        }
        break
      }
    }
    p.y += p.vy
  }

  advanceBolt() {
    const b = this.bolt, w = this.weapon, p = this.actor
    b.age++
    if (b.mode==='draw') {
      if (b.age>=w.steps) {
        Object.assign(b,{x:p.x,y:p.y,ox:p.x,oy:p.y,mode:'out',age:0})
        this.sound(w.id)
      }
    } else if (b.mode==='out') {
      const u = b.age/w.flight
      b.x = b.ox+b.face*w.delta[0]*u
      b.y = b.oy+w.delta[1]*(w.id==='anchor' ? u*u : u)
      for (const t of this.targets) {
        if (!t.hp || b.seen.has(t) || Math.abs(t.x-b.x)>26 || Math.abs(t.y-b.y)>t.half+8) continue
        this.hit(t,w.damage[0])
        b.seen.add(t)
        b.last = {x:t.x,y:t.y}
        if (w.id!=='wheel' || b.seen.size===2) break
      }
      const stop = b.age>=w.flight || b.x<110 || b.x>780 || b.y<64 || b.y>409
      if (b.last && (stop || w.id!=='wheel' || b.seen.size===2)) {
        Object.assign(b,b.last,{mode:'eye',age:0})
        this.sound('eye')
      } else if (stop) {
        this.bolt = null
        this.lock = 18
      }
    } else if (b.mode==='eye') {
      if (b.age>=96) this.finish()
    } else if (b.mode==='recall' && b.age>3) {
      const u = (b.age-3)/8
      const dx = (b.end.x-b.start.x)/8, dy = (b.end.y-b.start.y)/8
      const prevX = b.x, prevY = b.y
      b.x = b.start.x+dx*8*u
      b.y = b.start.y+dy*8*u
      // Test the whole swept segment, including the two caps.
      for (const t of this.targets) {
        if (!t.hp || b.seen.has(t)) continue
        const x = t.x-prevX, y = t.y-prevY
        const f = Math.max(0, Math.min(1, (x*dx+y*dy)/(dx*dx+dy*dy || 1)))
        if (Math.hypot(x-f*dx,y-f*dy) <= Math.min(23,t.half)+9) {
          b.seen.add(t)
          this.hit(t,w.damage[1])
        }
      }
      if (u>=1) this.finish()
    } else if (b.mode==='chase' && b.age>3) {
      const dx = b.x-p.x, dy = b.y-p.y, dist = Math.hypot(dx,dy)
      const k = Math.min(24,Math.max(0,dist-36))/(dist||1)
      p.x += dx*k
      p.y = Math.max(94,p.y+dy*k)
      p.face = Math.sign(dx) || p.face
      p.vy = p.vx = 0
      if (dist<=60 || b.age>=18) {
        this.strikeAngle = 0
        this.slash = 10
        for (const t of this.targets) {
          if (Math.hypot(t.x-p.x,t.y-p.y)<=50) this.hit(t,6,true)
        }
        if (w.id==='bell') p.vy = 6.6
        this.finish()
      }
    }
  }

  finish() {
    this.bolt = null
    this.lock = 30
  }

  tick(dir) {
    this.ticks++
    this.effects = this.effects.filter(e=>++e.age<(e.id==='collect'?32:16))
    for (const t of this.targets) {
      if (t.flash) t.flash--
      if (t.vy!=null && t.hp) {
        t.y = Math.max(t.rest,t.y+t.vy)
        t.vy = t.y===t.rest ? null : t.vy-.4
      }
    }
    if (this.ember && ++this.ember.age>=42) this.ember = null
    if (this.slash) this.slash--
    if (this.lock) this.lock--
    if (this.bolt?.mode!=='chase') this.move(dir)
    if (this.bolt) this.advanceBolt()
    if (!this.collected && Math.hypot(this.actor.x-668,this.actor.y-220)<46) {
      this.collected = true
      this.fx('collect',{x:668,y:220})
    }
  }
}
if (typeof module !== 'undefined') module.exports = RangeRoom
