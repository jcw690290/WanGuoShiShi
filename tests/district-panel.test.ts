import test from 'node:test'
import assert from 'node:assert/strict'
import {districtReport, metricValue, districtCommand} from '../src/kernel-lab/map/districtPanel.ts'

const label = {zh:'拨款',en:'Fund'}
const action = {
  command:'fund', scope:'region', target:'district', input:'units', value:'funds',
  min:0, max:20, field:label, label, success:label,
} as const

test('district data is tied to the selection and any reported owner', () => {
  const data = {region:'A',owner:'B',seats:[3,5]}
  assert.equal(districtReport(data,'A','B'),data)
  assert.equal(districtReport(data,'A',null),null)
  assert.equal(districtReport(data,'C','B'),null)
  assert.equal(metricValue(data,{field:'seats',index:1,label}),5)
  assert.equal(metricValue(data,{field:'seats',index:2,label}),null)
})

test('district actions bind the active module and the declared scope', () => {
  assert.deepEqual(districtCommand('school',action,'A',null,0),{
    module_id:'school', name:'fund', schema:1, payload:{district:'A',units:0}
  })
  const national = {...action,scope:'owner',target:'state'} as const
  assert.deepEqual(districtCommand('school',national,'A','B',20).payload,{state:'B',units:20})
  assert.throws(()=>districtCommand('school',national,'A',null,1))
  for (const n of [-1,1.2,21]) assert.throws(()=>districtCommand('school',action,'A','B',n))
})
