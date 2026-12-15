import {test} from 'node:test'
import assert from 'node:assert/strict'
import {readFileSync} from 'node:fs'
import {createHash} from 'node:crypto'
import {camera,local,pick,parseRegions,layer,overviewRing} from '../src/kernel-lab/map/geometry.ts'
import earth from '../official plugins/atlas/data/earth.json' with {type:'json'}
import early from '../official plugins/atlas/data/1820.json' with {type:'json'}
import late from '../official plugins/atlas/data/1913.json' with {type:'json'}

const ids=Object.keys(earth.regions)
const bytes=readFileSync(new URL('../official plugins/atlas/data/earth.polygons',import.meta.url))
const regions=parseRegions(JSON.parse(bytes.toString()),ids)

test('两代归属共用一份几何与邻接图，地理单元不重不漏',()=>{
  assert.equal(createHash('sha256').update(bytes).digest('hex'),earth.sha256)
  assert.equal(ids.length,660)
  assert.deepEqual(Object.values(earth.districts).flat().sort(),ids.slice().sort())
  assert.equal(Object.keys(early.countries).length,29)
  assert.equal(Object.keys(late.countries).length,47)
  assert.equal(Object.keys(early.owners).length,544)
  assert.equal(Object.keys(late.owners).length,650)
  for(const pack of [early,late]){
    assert.equal(pack.map,earth.id)
    for(const [id,owner] of Object.entries(pack.owners)){
      assert.ok(Object.hasOwn(earth.districts,id))
      assert.ok(Object.hasOwn(pack.countries,owner))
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
