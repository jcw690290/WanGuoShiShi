// Offline, lossless capacity probe for the 1913 state slice used in claim.mjs.
import assert from 'node:assert/strict'
import {scenario} from '../../src/scenario/world-1913.ts'
import {createGame} from '../../src/game/engine.ts'

function pack(group) {
  const shapes = [], atoms = []
  const shapeIds = new Map(), atomIds = new Map()
  function intern(list, map, value) {
    const key = JSON.stringify(value)
    if (!map.has(key)) map.set(key, list.push(value) - 1)
    return map.get(key)
  }
  function encode(x) {
    // A single nonnegative index refers to a JSON literal stored as text.
    if (typeof x === 'string' || typeof x === 'number' && !Number.isSafeInteger(x)) {
      assert.ok(typeof x === 'string' || Number.isFinite(x))
      return [intern(atoms, atomIds, JSON.stringify(x))]
    }
    if (Array.isArray(x)) return [-1, ...x.map(encode)]
    if (x && typeof x === 'object') {
      const keys = Object.keys(x)
      return [-2 - intern(shapes, shapeIds, keys), ...keys.map(k => encode(x[k]))]
    }
    return x
  }
  // Keep a single row addressable without allocating the whole object graph.
  const rows = group.map(([id, society, data]) => {
    const {population = null, ...rest} = data ?? {}
    return [id, population, JSON.stringify(encode([society, data === null ? null : rest]))]
  })
  return {format:1, shapes, atoms, rows}
}

function unpack({format, shapes, atoms, rows}) {
  assert.equal(format, 1)
  function decode(x) {
    if (!Array.isArray(x)) return x
    const [tag, ...args] = x
    if (tag >= 0) return JSON.parse(atoms[tag])
    if (tag === -1) return args.map(decode)
    const keys = shapes[-2-tag]
    assert.equal(keys.length, args.length)
    return Object.fromEntries(keys.map((key, i) => [key, decode(args[i])]))
  }
  return rows.map(([id, population, text]) => {
    const [society, data] = decode(JSON.parse(text))
    return [id, society, data === null ? null : {population, ...data}]
  })
}

const game = createGame(scenario, 1913)
const ids = Object.keys(scenario.states).sort()
assert.equal(ids.length, 660)
const regions = Array.from({length:17}, (_, i) => {
  const group = ids.slice(Math.floor(i*ids.length/17), Math.floor((i+1)*ids.length/17))
    .map(id => [id, game.societies[id] ?? null, game.stateEconomies[id] ?? null])
  const state = pack(group)
  const text = JSON.stringify(state)
  assert.deepEqual(unpack(JSON.parse(text)), group)
  assert.ok(Buffer.byteLength(text) <= 128*1024)
  return state
})
const sizes = regions.map(x => Buffer.byteLength(JSON.stringify(x)))
console.error(JSON.stringify({sizes,total:sizes.reduce((a,b)=>a+b)}))
if (process.argv.includes('--emit')) console.log(JSON.stringify(regions))
