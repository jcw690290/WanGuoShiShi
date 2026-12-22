// Use the same selection, report binding and command builder as the launcher.
import assert from 'node:assert/strict'
import {readFileSync} from 'node:fs'
import {parseCollection, checkSelection} from '../src/kernel-lab/collections.ts'
import {isLayout, parseLayout, command, reportKey, reports, visible, uiKey} from '../src/kernel-lab/layout.ts'

const {available, collection, layout, view} = JSON.parse(readFileSync(0, 'utf8'))
const c = parseCollection(collection)
assert.deepEqual(checkSelection(available, c.versions, c.updateOrder, c.providers).problems, [])
assert(isLayout(available.find(m => uiKey(m) === uiKey(c.ui))))
const mode = available.find(m => m.role === 'mode')
assert(!mode.panel)
const live = {versions:c.versions, panels:{}, reports:[mode.id],
  bindings:{'game.mode':{provider:mode.id,version:mode.services.provides['game.mode']}}}
const l = parseLayout(layout)
const data = reports(l.bindings, live, {[reportKey(mode.id)]:view})
function buttons(v) {
  if (!visible(data, v.when)) return []
  if ('children' in v) return v.children.flatMap(buttons)
  return v.action?.kind === 'command' ? [command(l, live, v.action, data)] : []
}
process.stdout.write(JSON.stringify(buttons(l.view)))
