import test from 'node:test'
import assert from 'node:assert/strict'
import {parseCollection,checkSelection,sessionArgs,type CatalogItem} from '../src/kernel-lab/collections.ts'

const preset={schema:1,default:true,description:'demo',versions:{mode:'1',a:'1'},providers:{},
  updateOrder:['a'],config:{},ui:{id:'view',version:'2'},presentations:[]}
const modules:CatalogItem[]=[
  {id:'mode',version:'1',role:'mode',updates:false,services:{requires:{map:1}}},
  ...['a','b'].map(id=>({id,version:'1',role:'data',updates:true,services:{provides:{map:1}}}))
]

test('presets keep visual plugins out of simulation requests',()=>{
  const p=parseCollection(preset)
  assert.deepEqual(sessionArgs(p.versions,{old:{}},p.updateOrder,p.providers,true),
    {versions:p.versions,config:{mode:{},a:{}},updateOrder:['a'],providers:{},game:true})
  for(const bad of [{providers:{map:'unknown'}},{updateOrder:['a','a']},{config:{extra:{}}},{ui:null}]){
    assert.throws(()=>parseCollection({...preset,...bad}))
  }
})

test('games require one mode and compatible, unambiguous service bindings',()=>{
  const check=(versions:Record<string,string>,order:string[],map?:string)=>
    checkSelection(modules,versions,order,map?{map}:{}).problems.join()
  assert.equal(check(preset.versions,['a']),'')
  assert.match(check({a:'1'},['a']),/模式/)
  assert.match(check({mode:'1'},[]),/需要服务 map v1/)
  const both={...preset.versions,b:'1'}
  assert.match(check(both,['a','b']),/请选择服务提供者/)
  assert.equal(check(both,['a','b'],'b'),'')
  assert.match(check(both,['a'],'b'),/更新顺序/)
  assert.match(check(preset.versions,['a'],'b'),/不可用/)
})
