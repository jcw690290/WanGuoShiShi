// Run under Node 24. Record measurements, never gate CI on shared runner speed.
import assert from 'node:assert/strict'
import { createHash } from 'node:crypto'
import { cpus } from 'node:os'
import { scenario } from '../../src/scenario/world-1913.ts'
import { createGame, dispatch, getGameDate } from '../../src/game/engine.ts'
import { parseSave, saveVersion } from '../../src/game/storage.ts'

const seed = 1913
const countryId = 'country_30'
const days = 28
const start = () => dispatch(scenario, createGame(scenario, seed), { type: 'selectCountry', countryId })
const advance = state => dispatch(scenario, state, { type: 'advanceDay' })
const times = []
const totals = []
// Save validation rebuilds objects in schema order. Keep array order significant.
const digest = game => createHash('sha256').update(JSON.stringify(game, (_, value) =>
  value && typeof value === 'object' && !Array.isArray(value)
    ? Object.fromEntries(Object.keys(value).sort().map(key => [key, value[key]]))
    : value
)).digest('hex')
let game = start()
for (let day = 0; day < days; day++) {
  if (day === days / 2) {
    const save = { version: saveVersion, scenarioId: scenario.id, state: game }
    game = parseSave(scenario, JSON.parse(JSON.stringify(save)))
  }
  game = advance(game)
}
assert.equal(getGameDate(scenario, game).toISOString().slice(0, 10), '1913-01-29')
const expected = digest(game)
for (let run = 0; run < 3; run++) {
  game = start()
  let total = 0
  for (let day = 0; day < days; day++) {
    const t = performance.now()
    game = advance(game)
    const ms = performance.now() - t
    times.push(ms)
    total += ms
  }
  totals.push(Math.round(total))
  assert.equal(digest(game), expected, 'uninterrupted and resumed states differ')
}
times.sort((a, b) => a - b)
console.log(JSON.stringify({
  platform: process.platform, arch: process.arch, cpu: cpus()[0].model, node: process.version,
  scenario: scenario.id, seed, countryId, days, totalsMs: totals,
  p95StepMs: Math.ceil(times[Math.ceil(times.length * 0.95) - 1]),
  maxRssKiB: process.resourceUsage().maxRSS, stateSha256: expected
}, null, 2))
