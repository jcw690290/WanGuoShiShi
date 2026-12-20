import {test} from 'node:test'
import assert from 'node:assert/strict'
import {readRegion,setTax} from '../src/kernel-lab/map/economy.ts'

const region={region:'A',owner:'B',workers:10,residents:25,production:[1,2,3,4,5],
  months:4,treasury:150,tax:10,grain:16,food_gap:0}

test('经济数据绑定行政州和当前所属国，接受无主州',()=>{
  assert.equal(readRegion(region,'A','B').tax,10)
  assert.equal(readRegion({...region,owner:null,tax:0},'A',null).owner,null)
  assert.throws(()=>readRegion(region,'C','B'))
  assert.throws(()=>readRegion(region,'A',null))
  assert.throws(()=>readRegion({...region,production:[10]},'A','B'))
  assert.throws(()=>readRegion({...region,grain:'16'},'A','B'))
})

test('发送命令之前拒绝非法税率',async()=>{
  for(const rate of [-1,1.5,51,NaN])await assert.rejects(setTax('B',rate),/销售税率/)
})
