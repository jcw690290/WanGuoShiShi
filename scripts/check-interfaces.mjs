// Feed the installed public definitions through the same readers as the launcher.
import assert from 'node:assert/strict'
import {readFileSync} from 'node:fs'
import {checkSelection, parseCollection} from '../src/kernel-lab/collections.ts'
import {isLayout, isPresentation, parseLayout, uiKey} from '../src/kernel-lab/layout.ts'
import {parsePresentation, resolvePresentation} from '../src/kernel-lab/map/presentation.ts'

const {available, definitions, cases} = JSON.parse(readFileSync(0, 'utf8'))
const find = ref => available.find(m => uiKey(m) === uiKey(ref))
for (const {collection, override} of cases) {
  const {versions, providers, ui, presentations, updateOrder} = parseCollection(collection)
  assert.deepEqual(checkSelection(available, versions, updateOrder, providers).problems, [])
  const layout = find(override ?? ui)
  assert(layout && isLayout(layout))
  const view = parseLayout(definitions[uiKey(layout)])
  assert.equal(view.schema, 2)
  if (view.controller) assert(layout.display.includes('assets/ui.wasm'))
  const live = {versions, bindings: {}, panels: {}}
  for (const [id, version] of Object.entries(versions)) {
    const m = find({id, version})
    assert(m && ['data', 'mode', 'simulation'].includes(m.role), id)
    if (m.panel) live.panels[id] = m.panel
    for (const [service, v] of Object.entries(m.services.provides)) {
      if (!providers[service] || providers[service] === id)
        live.bindings[service] = {provider:id, version:v}
    }
  }
  assert(live.bindings['game.mode'])
  assert(presentations.length)
  for (const ref of presentations) {
    const m = find(ref)
    assert(m && isPresentation(m))
    const map = resolvePresentation(parsePresentation(definitions[uiKey(m)]), available, live)
    assert(map)
    assert.deepEqual(map.layers.map(x => x.field), ['residents', 'workers'])
  }
}
