import {useEffect, useRef, useState} from 'react'
import type {PanelValues} from '../panelState.ts'
import atlas from '../../../official plugins/atlas/data/earth.json'
import early from '../../../official plugins/atlas/data/1820.json'
import late from '../../../official plugins/atlas/data/1913.json'
import url from '../../../official plugins/atlas/data/earth.polygons?url&no-inline'
import {layer, parseRegions, type Layer, type Point} from './geometry.ts'
import type {mount} from './renderer.ts'
import './atlas.css'

const regions: Record<string,{name:string;terrain:string;neighbors:string[];coastal:boolean}> = atlas.regions
const ids=Object.keys(regions)
const districts=Object.entries(atlas.districts)
const districtIndex=new Map(districts.flatMap(([,members],i)=>members.map(id=>[id,i] as const)))
const districtOptions=ids.map(id=><option key={id} value={id}>{regions[id].name} · {id}</option>)
const palette=['#dceddc','#afd6bb','#6bad99','#388477','#15504e']
const noSelection:string[]=[]
const empty='#c4cdca'
type Country={name:string;color:string;capital:Point}
type Engine=Awaited<ReturnType<typeof mount>>
type Props={
  worldId:string
  populationId?:string
  values:PanelValues
  busy:boolean
  transfer:(region:string,owner:string|null)=>void
}

async function geometry(){
  const response=await fetch(url)
  if(!response.ok)throw Error('地图读取失败 '+response.status)
  const bytes=await response.arrayBuffer()
  if(bytes.byteLength>16*1024*1024)throw Error('地图资源超过上限')
  const digest=await crypto.subtle.digest('SHA-256',bytes)
  if(Array.from(new Uint8Array(digest),b=>b.toString(16).padStart(2,'0')).join('')!==atlas.sha256)
    throw Error('地图文件摘要不符')
  return parseRegions(JSON.parse(new TextDecoder().decode(bytes)),ids)
}

function report(values:PanelValues,id:string){
  const result=values[id]
  return result&&'Applied' in result?result.Applied:null
}
function column(v:unknown):v is number[]{
  return Array.isArray(v)&&v.length===districts.length&&v.every(n=>Number.isSafeInteger(n)&&n>=0)
}

export default function Atlas({values,worldId,populationId,busy,transfer}:Props){
  const host=useRef<HTMLDivElement>(null)
  const [engine,setEngine]=useState<Engine>()
  const [error,setError]=useState('')
  const [selection,select]=useState<string|null>(null)
  const [hover,setHover]=useState<string|null>(null)
  const [mode,setMode]=useState('owners')
  const [markers,setMarkers]=useState(true)
  const [extra,setExtra]=useState<Layer>()
  const [fileError,setFileError]=useState('')
  useEffect(()=>{
    let closed=false, instance:Engine|undefined
    const container=host.current!
    void Promise.all([import('./renderer.ts'),geometry()]).then(async ([renderer,shapes])=>{
      if(closed)return
      instance=await renderer.mount(container,atlas,shapes,select,setHover)
      if(closed)instance.destroy()
      else setEngine(instance)
    }).catch(e=>{if(!closed)setError(String(e))})
    return ()=>{closed=true;instance?.destroy()}
  },[])
  const world=report(values,worldId), pop=populationId?report(values,populationId):null
  const countries:Record<string,Country>=world?.year===1820?early.countries:late.countries
  const codes=Object.keys(countries)
  const owners=world?.owners
  const valid=world&&world.map===atlas.id&&world.layout===atlas.version&&(world.year===1913||world.year===1820)&&column(owners)&&owners.every(n=>n<=codes.length)
  const owner=(i:number)=>valid?codes[owners[i]-1]:undefined
  const population=pop&&pop.map===atlas.id&&pop.layout===atlas.version&&pop.year===world?.year&&column(pop.residents)&&column(pop.workers)
    ? {residents:pop.residents,workers:pop.workers}:null
  const metric=mode==='residents'||mode==='workers'?population?.[mode]:undefined
  const max=metric?Math.max(1,...metric):1
  useEffect(()=>{
    if(!engine||!valid)return
    const colors=ids.map(id=>{
      const i=districtIndex.get(id)!
      if(mode==='custom'&&extra)return extra.colors[id]??empty
      if(metric)return palette[Math.min(4,Math.floor(metric[i]*5/max))]
      const code=owner(i)
      return code?countries[code].color:empty
    })
    engine.paint({colors,selected:selection?districts[districtIndex.get(selection)!][1]:noSelection,markers:markers?Object.values(countries).map(c=>c.capital):[]})
  },[engine,world,pop,mode,selection,markers,extra])

  const index=selection?districtIndex.get(selection)!:-1
  const current=owner(index)
  const visibleOwner=hover?owner(districtIndex.get(hover)!):undefined
  async function addLayer(file:File){
    try{
      if(file.size>256*1024)throw Error('图层不能超过 256 KiB')
      setExtra(layer(JSON.parse(await file.text()),atlas.id,new Set(ids)))
      setMode('custom')
      setFileError('')
    }catch(e){setFileError(String(e))}
  }
  return <section className="atlas" aria-label="世界地图">
    <header><h2>世界地图 · {ids.length} 个地区</h2>
      <select aria-label="地图模式" value={mode} onChange={e=>setMode(e.target.value)}>
        <option value="owners">政治归属</option>
        {population&&<><option value="residents">人口分布</option><option value="workers">劳动力分布</option></>}
        {extra&&<option value="custom">{extra.name}</option>}
      </select>
      <label><input type="checkbox" checked={markers} onChange={e=>setMarkers(e.target.checked)}/>首都</label>
    </header>
    <div className="atlas-screen">
      <div className="atlas-canvas" style={{visibility:valid?'visible':'hidden'}} ref={host} />
      {(!engine||!valid)&&<p role="status">{error||(world&&!valid?'地图与地区数据不匹配':'正在加载地图…')}</p>}
      <div className="atlas-camera">
        <button aria-label="放大" onClick={()=>engine?.zoom(1.6)}>＋</button>
        <button aria-label="缩小" onClick={()=>engine?.zoom(1/1.6)}>−</button>
        <button onClick={()=>engine?.reset()}>全图</button>
      </div>
      {hover&&<span className="atlas-hover">{regions[hover].name}{visibleOwner?' · '+countries[visibleOwner].name:''}</span>}
    </div>
    {metric?<small>0 {palette.map(c=><i key={c} style={{background:c}}/>)} {max.toLocaleString()} 人</small>
      :<small><i style={{background:empty}}/>{mode==='custom'?'未标注':'无主州'}　{markers?'● 首都':''}</small>}
    <select aria-label="选择地区" value={selection??''} onChange={e=>select(e.target.value||null)}>
      <option value="">点击地图或选择地区</option>
      {districtOptions}
    </select>
    {selection&&valid&&<article>
      <strong>{regions[selection].name} · {current?countries[current].name:'无主州'}</strong>
      <p>{regions[selection].terrain}　{regions[selection].coastal?'沿海':'内陆'}
        {population&&<>　人口 {population.residents[index].toLocaleString()}　劳动力 {population.workers[index].toLocaleString()}</>}</p>
      <small>相邻地区　{regions[selection].neighbors.map(n=>regions[n].name).join('、')||'无'}</small>
      <form key={selection+current} onSubmit={e=>{
        e.preventDefault()
        const code=String(new FormData(e.currentTarget).get('owner'))
        if(code!==(current??''))transfer(districts[index][0],code||null)
      }}>
        <select name="owner" aria-label="行政州归属" defaultValue={current??''}>
          <option value="">无主州</option>
          {codes.map(id=><option key={id} value={id}>{countries[id].name}</option>)}
        </select>
        <button disabled={busy}>更改归属</button>
      </form>
    </article>}
    <details><summary>加载纯数据图层 · 本次显示</summary>
      <input type="file" aria-label="图层文件" accept=".json" onChange={e=>{
        const file=e.target.files?.[0];if(file)void addLayer(file);e.target.value=''
      }}/>
      {fileError&&<p role="alert">{fileError}</p>}
    </details>
    <small>MapChart.net · MapChart Map · 已转换及重新着色 · CC BY-SA 4.0</small>
  </section>
}
