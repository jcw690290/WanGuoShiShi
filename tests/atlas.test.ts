import {test} from 'node:test'
import assert from 'node:assert/strict'
import {readFileSync} from 'node:fs'
import {createHash} from 'node:crypto'
import {camera,local,pick,parseRegions,layer,overviewRing} from '../src/kernel-lab/map/geometry.ts'
const earth=JSON.parse(readFileSync('official plugins/atlas/data/earth.json','utf8'))
const late=JSON.parse(readFileSync('official plugins/atlas/data/1913.json','utf8'))

const ids=Object.keys(earth.regions)
const bytes=readFileSync(new URL('../official plugins/atlas/data/earth.polygons',import.meta.url))
const regions=parseRegions(JSON.parse(bytes.toString()),ids)

test('1913 年归属与邻接图，地理单元不重不漏',()=>{
  assert.equal(createHash('sha256').update(bytes).digest('hex'),earth.sha256)
  assert.equal(ids.length,660)
  assert.deepEqual(Object.values(earth.districts).flat().sort(),ids.slice().sort())
  assert.equal(Object.keys(late.countries).length,47)
  assert.equal(Object.keys(late.owners).length,650)
  { const pack=late
    assert.equal(pack.map,earth.id)
    for(const [id,owner] of Object.entries(pack.owners)){
      assert.ok(Object.hasOwn(earth.districts,id))
      assert.ok(typeof owner==='string' && Object.hasOwn(pack.countries,owner))
    }
  }
  assert.equal(pick(regions,late.countries.country_01.capital),'Beijing')
  assert.equal(pick(regions,{x:400,y:540}),null)
  const rings=regions.flatMap(r=>r.polygons.flat())
  const full=rings.reduce((n,r)=>n+r.length/2,0)
  const overview=rings.reduce((n,r)=>n+overviewRing(r).length/2,0)
  assert.ok(overview<full)
  console.log({full,overview})
})

test('缩放保持锚点，孔洞不可选，多岛共用 ID',()=>{
  const screen={width:720,height:400}
  const a={x:250,y:200}
  const fit=camera(earth,screen,1,{x:600,y:287.5},{x:360,y:200})
  const point=local(fit,a)
  assert.deepEqual(local(camera(earth,screen,4,point,a),a),point)
  const island=parseRegions({x:[[[0,0,10,0,10,10,0,10],[2,2,4,2,4,4,2,4]],[[15,15,18,15,18,18]]]},['x'])
  assert.equal(pick(island,{x:3,y:3}),null)
  assert.equal(pick(island,{x:17,y:16}),'x')
  assert.throws(()=>parseRegions({x:[[[0,0,1,1,NaN,4]]]},['x']))
})
test('纯数据图层限制地图、ID 和颜色',()=>{
  const valid={map:earth.id,name:'测试',colors:{Beijing:'#112233'}}
  const parse=(v:unknown)=>layer(v,earth.id,new Set(ids))
  assert.deepEqual(parse(valid),valid)
  assert.throws(()=>parse({...valid,map:'other'}))
  assert.throws(()=>parse({...valid,colors:{unknown:'#112233'}}))
  assert.throws(()=>parse({...valid,colors:{Beijing:'url(example)'}}))
})

import {displayOrder,featureFacts,indexAction,parsePresentation,seriesColor} from '../src/kernel-lab/map/presentation.ts'

test('reordered catalogs and district metadata keep the simulation ID mapping',()=>{
  const report={country_ids:['aurora','dusk'],district_ids:['Dawn','Cove','Reef'],owners:[1,2,0]}
  const countries=['dusk','aurora']
  const order=displayOrder(report,['Reef','Cove','Dawn'],countries)
  assert.deepEqual(order.rows,[2,1,0])
  assert.equal(countries[order.groups[report.owners[order.rows[2]]-1]],'aurora')
  for(const keys of [['Dawn','Dawn','Reef'],['Dawn','Cove','Wrong'],['Dawn']])
    assert.throws(()=>displayOrder(report,keys,countries))
  assert.throws(()=>displayOrder({...report,country_ids:['dusk','dusk']},report.district_ids,countries))
  assert.deepEqual(displayOrder({},['old'],['a','b']),{rows:[0],groups:[0,1]})
})

test('presentation chooses feature facts and numeric scale',()=>{
  const spec=parsePresentation(JSON.parse(readFileSync('official plugins/interfaces/map/data/presentation.json','utf8')))
  const map=JSON.parse(readFileSync('official plugins/atlas/v4/data/islands.json','utf8'))
  assert.deepEqual(featureFacts(spec,map.regions,'Dawn'),['山地','沿海','相邻地区　暮湾'])
  assert.deepEqual(featureFacts({...spec,facts:[]},map.regions,'Dawn'),[])
  const layer={...spec.layers[0],palette:['#000000','#ffffff']}
  assert.equal(seriesColor(layer,25,100),'#000000')
  assert.equal(seriesColor({...layer,scale:'sqrt'},25,100),'#ffffff')
  assert.throws(()=>parsePresentation({...spec,layers:[{...layer,scale:'unknown'}]}))
})

test('presentation can address a feature at a separate service without an ownership form',()=>{
  const existing=JSON.parse(readFileSync('official plugins/interfaces/map/data/presentation.json','utf8'))
  const action={target:{service:'game.mode',version:1},subject:'feature',name:'mark',key:'point',
    schema:1,label:'标记',success:'已标记'}
  const spec=parsePresentation({...existing,action})
  assert.deepEqual(indexAction({spec,target:'mode'},'group','point-a',null),
    {module_id:'mode',name:'mark',schema:1,payload:{point:'point-a'}})
  assert.throws(()=>indexAction({spec,target:undefined},'g','p',null))
  assert.throws(()=>parsePresentation({...existing,action:{...action,subject:'unknown'}}))
  assert.deepEqual(indexAction({spec:existing,target:'world'},'g','p','new').payload,{region:'g',owner:'new'})
  const required=parsePresentation({...existing,action:{...existing.action,allowEmpty:false}})
  assert.throws(()=>indexAction({spec:required,target:'world'},'g','p',null))
})
