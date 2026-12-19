// Original mono Foley and pitched transients. Synthesise in memory at 48 kHz.
export const rate = 48000
const tau = 2 * Math.PI
const length = {dart:.24, wheel:.41, bell:.62, anchor:.49, eye:.29, recall:.32,
  chase:.34, spring:.45, kick:.21, collect:1.15}

export function synth(name) {
  const out = new Float32Array(Math.round(rate * length[name]))
  let seed = 63504
  const noise = () => (seed = Math.imul(1664525, seed) + 1013904223 >>> 0) / 2147483648 - 1

  function tone(start, gain, hz, decay, bend = 0, attack = .0015) {
    for (let n = Math.round(start*rate); n < out.length; n++) {
      const t = n/rate - start
      const phase = hz*t + bend*.034*(1 - Math.exp(-t/.034))
      out[n] += gain*Math.sin(tau*phase)*Math.exp(-t/decay)*(1-Math.exp(-t/attack))
    }
  }
  // Short band-limited air bursts, with separate attack and release.
  function air(start, gain, low, high, attack, decay) {
    let a = 0, b = 0
    const l = 1 - Math.exp(-tau*low/rate), h = 1 - Math.exp(-tau*high/rate)
    for (let n = Math.round(start*rate); n < out.length; n++) {
      const t = n/rate - start
      const s = noise()
      a += (s-a)*h
      b += (s-b)*l
      out[n] += gain*(a-b)*(1-Math.exp(-t/attack))*Math.exp(-t/decay)
    }
  }
  function metal(start, gain, hz, decay) {
    for (const [ratio, volume, life] of [[1,1,1],[2.006,.38,.7],[2.79,.21,.36],[4.13,.11,.16]]) {
      tone(start, gain*volume, hz*ratio, decay*life, hz*.022)
    }
    air(start,.7*gain,1500,9600,.0005,.009)
  }
  switch (name) {
    case 'dart':
      air(0,1.1,600,8700,.004,.028)
      tone(.002,.31,850,.039,2500)
      tone(.014,.45,230,.031,245)
      break
    case 'wheel':
      for (let i=0; i<4; i++) {
        air(i*.076,.95-i*.17,320,3800,.008,.042)
        tone(i*.076,.21-i*.035,440+i*36,.036,540)
      }
      metal(.006,.09,1760,.066)
      break
    case 'bell':
      air(0,.65,320,5000,.007,.064)
      metal(.009,.27,1174.66,.135)
      metal(.058,.16,1760,.107)
      break
    case 'anchor':
      tone(0,.7,72,.097,142)
      air(.001,1,60,2100,.002,.085)
      for (const t of [.012,.057,.095]) metal(t,.17,349+1200*t,.05)
      break
    case 'eye':
      metal(.002,.21,880,.062)
      tone(.023,.19,1320,.047,-350)
      break
    case 'recall':
      air(.001,.7,500,5800,.026,.057)
      tone(.005,.16,1240,.072,-1000,.016)
      metal(.128,.32,587.33,.045)
      air(.126,.81,450,9500,.001,.023)
      break
    case 'chase':
      air(0,1.6,120,1800,.012,.053)
      tone(0,.46,116,.081,480)
      air(.083,.87,800,9000,.002,.035)
      tone(.093,.32,77,.042,207)
      break
    case 'spring':
      tone(0,.62,230,.077,-170)
      air(0,1.1,250,4500,.002,.04)
      metal(.025,.19,587.33,.081)
      metal(.077,.13,880,.078)
      break
    case 'kick':
      air(0,1.5,180,4500,.001,.033)
      tone(.004,.6,113,.036,260)
      metal(.013,.15,440,.027)
      break
    case 'collect':
      for (const [i,hz] of [587.33,880,1174.66,1468.32,1760].entries()) {
        metal(.086*i,.21-.024*i,hz,.185)
        tone(.086*i,.11,hz/2,.19,0,.019)
      }
      air(0,.19,1600,7400,.045,.19)
      break
    default: throw new Error(name)
  }
  const peak = out.reduce((value, x) => Math.max(value, Math.abs(x)), 0)
  const gain = (name === 'eye' ? .27 : .49) / peak
  for (let n=0; n<out.length; n++) {
    out[n] *= gain * Math.min(1, (out.length-n-1)/(.021*rate))
  }
  return out
}
