import test from 'node:test'
import assert from 'node:assert/strict'
import {readFileSync} from 'node:fs'
import {parseLayout,isLayout,uiKey} from '../src/kernel-lab/layout.ts'

const classic=JSON.parse(readFileSync('official plugins/classic/data/ui.layout.json','utf8'))

test('discover standalone layout data separately from simulation modules',()=>{
  const ui={id:'my.ui',version:'1',display:['data/ui.layout.json'],identity:{kind:'data'}}
  assert.equal(uiKey(ui),'my.ui@1')
  assert.ok(isLayout(ui))
  assert.ok(!isLayout({...ui,identity:{kind:'mixed'}}))
  assert.ok(!isLayout({...ui,requires:[['world','2']]}))
  assert.ok(!isLayout({...ui,display:[]}))
})

test('classic and a map-free layout share schema 1',()=>{
  assert.equal(parseLayout(classic).stage,'map')
  const other={...classic,stage:'panels',bar:'bottom',controls:['home','save']}
  assert.deepEqual(parseLayout(other),other)
})

test('reject malformed themes, unsafe controls and invalid step counts',()=>{
  for(const change of [
    {schema:2},{controls:['home']},{controls:['home','save','script']},
    {controls:['home','save','save']},{colors:{...classic.colors,sea:'url(external)'}},
    {spans:[-1]},{spans:[1025]},{spans:[0.5]},{spans:[]},{title:null},{labels:null},
  ])assert.throws(()=>parseLayout({...classic,...change}))
})
