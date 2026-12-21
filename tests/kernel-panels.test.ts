import test from 'node:test'
import assert from 'node:assert/strict'
import { refreshPanels, type PanelValues } from '../src/kernel-lab/panelState.ts'

test('a rejected view cannot hide a committed step or a healthy sibling', async () => {
  let step = 0
  let displayed = 0
  let views: PanelValues = { unavailable: { Applied: { old: 1 } } }
  const advance = () => { step++ }
  advance()
  await refreshPanels(
    async () => ({ session: { completed_step: step, panels: { unavailable: {}, healthy: {} }, fault: null } }),
    async id => id === 'healthy' ? { Applied: { n: step } } : { Rejected: { reason: 'not_ready' } },
    state => { displayed = state.session.completed_step },
    next => { views = next },
  )
  assert.equal(displayed, 1)
  assert.deepEqual(views.healthy, { Applied: { n: 1 } })
  assert.deepEqual(views.unavailable, { Rejected: { reason: 'not_ready' } })
})

test('a query fault reloads session metadata and stops further queries', async () => {
  let fault: string | null = null
  const states: (string | null)[] = []
  const seen: string[] = []
  await refreshPanels(
    async () => ({ session: { panels: { broken: {}, later: {} }, fault } }),
    async id => {
      seen.push(id)
      fault = 'stopped'
      return { Fault: { reason: fault } }
    },
    state => states.push(state.session.fault),
    values => assert.deepEqual(values, {}),
  )
  assert.deepEqual(seen, ['broken'])
  assert.deepEqual(states, [null, 'stopped'])
})

import {reports} from '../src/kernel-lab/layout.ts'

test('mode reports remain available without panel declarations',async()=>{
  const session={panels:{},reports:['policy'],versions:{policy:'1.0.0'},
    bindings:{'game.mode':{provider:'policy',version:1}},fault:null}
  let values:PanelValues={}
  await refreshPanels(async()=>({session}),async()=>assert.fail('no panel'),()=>{},v=>{values=v},
    async id=>({Applied:{id,won:1}}))
  assert.deepEqual(reports({mode:{service:'game.mode',version:1}},session,values),{mode:{id:'policy',won:1}})
})
