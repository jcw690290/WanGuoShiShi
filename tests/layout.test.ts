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
  const parsed=parseLayout(classic)
  assert.equal(parsed.schema,1)
  assert.equal(parsed.stage,'map')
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

test('schema 2 validates plugin actions, including a map-free controller',()=>{
  const plain=JSON.parse(readFileSync('official plugins/interfaces/plain/data/ui.layout.json','utf8'))
  assert.equal(parseLayout(plain).schema,2)
  for(const action of [{kind:'script'},{kind:'advance',count:1025},{kind:'event',name:''}]){
    assert.throws(()=>parseLayout({...plain,view:{kind:'button',label:'Bad',action}}))
  }
})

import {command,hasExit,type Action} from '../src/kernel-lab/layout.ts'

test('bound commands use scalar fields without changing provider or command identity',()=>{
  const plain=JSON.parse(readFileSync('official plugins/interfaces/plain/data/ui.layout.json','utf8'))
  const action:Extract<Action,{kind:'command'}>={kind:'command',source:'team',name:'join',schema:1,
    payload:{n:1},from:{code:'selection.key'}}
  const layout={...plain,bindings:{team:{service:'teams',version:1}},view:{kind:'button',label:'Join',action}}
  parseLayout(layout)
  const session={panels:{},bindings:{teams:{provider:'source',version:1}},versions:{}}
  assert.deepEqual(command(layout,session,action,{selection:{key:'x'}}),
    {module_id:'source',name:'join',schema:1,payload:{n:1,code:'x'}})
  assert.throws(()=>command(layout,session,action,{selection:{key:{}}}))
  assert.throws(()=>parseLayout({...layout,view:{...layout.view,action:{...action,from:{n:'state.n'}}}}))
  assert.equal(hasExit(layout.view,{}),false)
  assert.equal(hasExit(plain.view,{}),true)
  assert.equal(hasExit({kind:'button',label:'exit',action:{kind:'home'},when:{from:'hidden'}},{}),false)
  assert.throws(()=>parseLayout({...layout,view:{kind:'table',from:'team.data',columns:[]}}))
})

import {fraction,pngSize} from '../src/kernel-lab/graphics.ts'

test('view primitives stay within rendering and input limits',()=>{
  const base=JSON.parse(readFileSync('official plugins/interfaces/plain/data/ui.layout.json','utf8'))
  const rect={kind:'rect',x:0,y:0,width:220,height:20,color:'#336699',from:'mode.signed',max:2}
  const canvas={kind:'canvas',width:220,height:20,shapes:[rect],label:'进度',onPress:'choose',onKey:'navigate'}
  const dialog={kind:'dialog',label:'查看',children:[
    {kind:'list',from:'mode.countries',limit:10},canvas,{kind:'button',label:'退出',action:{kind:'home'}}
  ]}
  parseLayout({...base,onResize:'resize',view:dialog})
  assert.equal(hasExit(dialog as Parameters<typeof hasExit>[0],{}),false)
  assert.equal(fraction(1,2),0.5)
  assert.equal(fraction(3,2),1)
  assert.equal(fraction('3',2),0)
  assert.throws(()=>parseLayout({...base,controller:false,view:canvas}))
  assert.throws(()=>parseLayout({...base,controller:false,onResize:'resize',view:dialog.children[0]}))
  for(const view of [{...canvas,shapes:[{...rect,color:'url(remote)'}]},
    {...canvas,shapes:[{...rect,max:0}]},{...canvas,shapes:[{...rect,max:undefined}]},
    {...canvas,width:1025},
    {...canvas,shapes:Array(513).fill(rect)},{...canvas,background:{url:'https://example.test'}},
    {kind:'column',children:Array(3).fill({...canvas,width:1024,height:1024})},
    {kind:'list',from:'items',limit:257},{kind:'dialog',label:'',children:[]}]){
    assert.throws(()=>parseLayout({...base,view}))
  }
})

test('canvas checks PNG signature and dimensions before decoding',()=>{
  const data=new Uint8Array(33)
  const v=new DataView(data.buffer)
  for(const [i,n] of [0x89504e47,0x0d0a1a0a,13,0x49484452,128,64].entries())v.setUint32(i*4,n)
  assert.deepEqual(pngSize(data),{width:128,height:64})
  assert.throws(()=>pngSize(data.slice(1)))
  v.setUint32(16,1025)
  assert.throws(()=>pngSize(data))
})
