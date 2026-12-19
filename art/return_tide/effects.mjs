// Source for a 60 Hz sprite strip. Positions are relative to the contact point.
// Only render vector paths here. No portrait or item art enters this pass.
const ink = '#102341', pearl = '#fffce9', aqua = '#59fff1', gold = '#ffbf52', coral = '#ff5940'
const path = (d, fill, edge = 'none', width = 0) =>
  `<path d="${d}" fill="${fill}" stroke="${edge}" stroke-width="${width}"/>`
const group = (body, transform, opacity = 1) =>
  `<g transform="${transform}" opacity="${opacity}">${body}</g>`
const turn = (art, a) => group(art, `rotate(${a})`)
const at = (art, x, y, s = 1) => group(art, `translate(${x} ${y}) scale(${s})`)
const radial = (n, art) => Array.from({length: n}, (_, i) => turn(art(i), i * 360 / n)).join('')
const ring = (r, color, width) =>
  `<circle r="${r}" fill="none" stroke="${color}" stroke-width="${width}"/>`
const glint = (s, c = pearl) => at(path('M0-13Q1-1 10 0Q1 1 0 13Q-1 1-10 0Q-1-1 0-13', c), 0, 0, s)
const facet = (x, y, s, c) => at(path('M0-9 4 0 0 9-4 0Z', c, ink, 1.2), x, y, s)

// Hand-timed anticipation, contact, expansion and decay.
function eye(i) {
  const t = Math.cos(i * Math.PI / 4)
  const r = 31 + 3*t
  const arrow = path('M-13 5 0-10 13 5 0 0Z', gold, ink, 3)
  return ring(r, ink, 5) + ring(r, aqua, 2) +
    turn(radial(4, () => at(arrow, 0, -r)), i * 11.25) +
    path('M0-25 20 0 0 25-20 0Z', ink, pearl, 3) +
    path('M0-20 15 0 0 20-15 0Z', '#058c9c', aqua, 2) + glint(1.25 - t*.3)
}

function recall(i) {
  const radius = [49, 33, 13, 9, 18, 29, 40, 50][i]
  const arc = path('M-7-42Q44-46 42 10Q36-25-7-42', aqua, ink, 2) +
    path('M9-39Q36-34 40-6Q35-27 9-39', pearl)
  const flash = [0.3, 0.7, 2.0, 3.1, 2, 1, .35, .1][i]
  const blades = radial(2, () => arc + facet(0, -43, .8, gold))
  return group(turn(at(blades, 0, 0, radius / 45), i * 37), '', i < 6 ? 1 : (8-i)/3) +
    radial(8, j => facet(0, -(radius*.76 + j%2*9), flash*.28, aqua)) +
    group(glint(flash, ink) + glint(flash*.87, pearl), 'rotate(75) scale(1 1.43)')
}

function chase(i) {
  // Direction +X. The two hooks meet at the leading edge.
  const tip = [-9, 1, 25, 46, 55, 51, 44, 35][i]
  const h = [15, 25, 39, 47, 42, 33, 19, 10][i]
  const hook = path(`M${tip} 0 Q${tip-25} ${-h} -54 ${-h} Q${tip-47} ${-h*.7} ${tip-28} -7 L${tip-42} -6 Z`, aqua, ink, 3) +
    path(`M${tip-4} -3 Q${tip-25} ${-h+6} -42 ${-h+2} Q${tip-30} ${-h+5} ${tip-4} -3`, pearl)
  const flare = path(`M-60 0 ${tip-15} -4 ${tip} 0 ${tip-15} 4Z`, pearl, gold, 1.5)
  return group(hook + group(hook, 'scale(1 -1)') + flare +
    facet(tip-10, 0, 1.6, gold) + at(glint(1), tip-10, 0), '', [1,1,1,1,1,.8,.52,.29][i])
}

function spring(i) {
  const y = [15, 5, -13, -29, -37, -43, -48, -53][i]
  const s = [0.6, 1, 1.14, 1, .86, .68, .4, .25][i]
  const plume = path('M0 27Q-17 6-41 6Q-35 22-22 24L-33 24Q-13 31 0 48Z', coral, ink, 2) +
    path('M0 29Q-26 7-34 12L-15 26-20 26 0 44Z', gold) +
    path('M0 32-19 19 0 40Z', pearl)
  return at(plume + group(plume, 'scale(-1 1)'), 0, y, s) +
    at(glint(s*1.3), 0, y+22*s) +
    group(ring(16 + i*5, aqua, 4) + ring(10 + i*5, pearl, 2), 'translate(0 25) scale(1 .25)', 1-i/8) +
    [-1,1].map(k => facet(k*(12+4*i), 8-i*6, s, gold) +
      facet(k*(25+4*i), 21-i*4, s*.7, pearl)).join('')
}

function kick(i) {
  // A copper rail to the left. The point of contact stays at the cell centre.
  const s = [0.45,.8,1,.93,.72,.54,.32,.19][i]
  return at(glint(2*s, gold) + glint(1.5*s), 0, 0) +
    [-66, -40, -25, -8, 28, 53, 78].map((a,j) => {
      const x = 5 + i*5 + j%3*4
      return turn(path(`M${x} 0 l${s*13} ${-s*4} ${s*(20-j)} ${s*4} ${-s*20} ${s*3}Z`,
        j%2 ? pearl : gold, ink, 1.5*s) + facet(x-7, 0, s*.44, aqua), a+i*2)
    }).join('')
}

function collect(i) {
  const t = [0.35,.55,.84,1,.93,.81,.57,.28][i]
  const r = [10,18,26,34,41,46,50,55][i]
  return group(ring(r, ink, 4) + ring(r, gold, 2.5) + ring(r*.83, pearl, 1.5), '', t) +
    turn(radial(12, j => facet(0, -r, t*(j%3 ? .65 : 1.35), j%3 ? aqua : gold)), i*7) +
    glint(3*t, gold) + glint(2.25*t)
}

export const strips = [
  ['eye', eye, 4, true], ['recall', recall, 2, false], ['chase', chase, 2, false],
  ['spring', spring, 2, false], ['kick', kick, 2, false], ['collect', collect, 4, false]
]
export function effects() {
  const tiles = strips.map(([, draw], row) =>
    Array.from({length:8}, (_, i) => at(draw(i), 64 + i*128, 64 + row*128)).join('')
  ).join('\n')
  return `<svg xmlns="http://www.w3.org/2000/svg" width="1024" height="768" stroke-linejoin="round">${tiles}</svg>`
}
