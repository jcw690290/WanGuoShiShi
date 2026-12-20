import {useEffect, useRef, useState} from 'react'
import type {PanelValues} from '../panelState.ts'
import {readDisplay, decodeJson, type DisplayResource} from '../resources.ts'
import {layer, parseRegions, type Layer, type Point} from './geometry.ts'
import type {mount} from './renderer.ts'
import './atlas.css'
import {DistrictPanels,type DistrictRun} from './DistrictPanels.tsx'
import type {Panels} from '../Panels'

type MapData={
  id:string;version:number;width:number;height:number;sha256:string
  regions:Record<string,{name:string;terrain:string;neighbors:string[];coastal:boolean}>
  districts:Record<string,string[]>
}
const palette=['#dceddc','#afd6bb','#6bad99','#388477','#15504e']
const noSelection:string[]=[]
const empty='#c4cdca'
type Country={name:string;color:string;capital:Point}
type Engine=Awaited<ReturnType<typeof mount>>
type Props={
  sea?:string
  layers:DisplayResource[]
  worldId:string
  populationId?:string
  panels:Panels
  run:DistrictRun
  values:PanelValues
  busy:boolean
  transfer:(region:string,owner:string|null)=>void
}

async function load(){
  const earth=(path:string)=>readDisplay({package:'official.map.earth',path})
  const [metadata,opening,bytes]=await Promise.all([
    earth('data/earth.json'),readDisplay({package:'official.scenario.1913',path:'data/countries.json'}),
    earth('data/earth.polygons')
  ])
  const atlas:MapData=decodeJson(metadata)
  const {map,layout,year,countries}:{map:string;layout:number;year:number;countries:Record<string,Country>}=decodeJson(opening)
  if(map!==atlas.id||layout!==atlas.version||year!==1913||![atlas.width,atlas.height].every(n=>Number.isFinite(n)&&n>0))
    throw Error('开局与地图不匹配')
  for(const c of Object.values(countries))
    if(typeof c.name!=='string'||!/^#[0-9a-f]{6}$/i.test(c.color)||![c.capital.x,c.capital.y].every(Number.isFinite))
      throw Error('国家资料无效')
  const {regions}=atlas
  const ids=Object.keys(regions)
  const districts=Object.entries(atlas.districts)
  const districtIndex=new Map(districts.flatMap(([,members],i)=>members.map(id=>[id,i] as const)))
  const districtOptions=ids.map(id=><option key={id} value={id}>{regions[id].name} · {id}</option>)
  if(!ids.length||districtIndex.size!==ids.length||districts.flatMap(([,members])=>members).length!==ids.length||
    ids.some(id=>!districtIndex.has(id)||typeof regions[id].name!=='string'||typeof regions[id].terrain!=='string'||
      !regions[id].neighbors.every(n=>districtIndex.has(n))))throw Error('地图地区索引无效')
  const digest=await crypto.subtle.digest('SHA-256',bytes)
  if(Array.from(new Uint8Array(digest),b=>b.toString(16).padStart(2,'0')).join('')!==atlas.sha256)
    throw Error('地图文件摘要不符')
  return {atlas,regions,ids,districts,districtIndex,districtOptions,countries,year,shapes:parseRegions(decodeJson(bytes),ids)}
}

function report(values:PanelValues,id:string){
  const result=values[id]
  return result&&'Applied' in result?result.Applied:null
}
type Loaded=Awaited<ReturnType<typeof load>>
export default function Atlas(props:Props){
  const [data,setData]=useState<Loaded>()
  const [error,setError]=useState('')
  useEffect(()=>{
    let closed=false
    void load().then(value=>{if(!closed)setData(value)}).catch(e=>{if(!closed)setError(String(e?.reason??e))})
    return ()=>{closed=true}
  },[])
  return data?<Ready {...props} data={data}/>:<p role="status">{error||'正在读取地图资源…'}</p>
}

function Ready({values,worldId,populationId,busy,transfer,layers,data,sea,panels,run}:Props & {data:Loaded}){
  const {atlas,regions,ids,districts,districtIndex,districtOptions,countries,year,shapes}=data
  function column(v:unknown):v is number[]{
    return Array.isArray(v)&&v.length===districts.length&&v.every(n=>Number.isSafeInteger(n)&&n>=0)
  }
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
    void import('./renderer.ts').then(async renderer=>{
      if(closed)return
      instance=await renderer.mount(container,atlas,shapes,select,setHover,sea)
      if(closed)instance.destroy()
      else setEngine(instance)
    }).catch(e=>{if(!closed)setError(String(e))})
    return ()=>{closed=true;instance?.destroy()}
  },[sea])
  const world=report(values,worldId), pop=populationId?report(values,populationId):null
  const codes=Object.keys(countries)
  const owners=world?.owners
  const valid=world&&world.map===atlas.id&&world.layout===atlas.version&&world.year===year&&column(owners)&&owners.every(n=>n<=codes.length)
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
  async function addLayer(source:File|DisplayResource){
    try{
      const file=source instanceof File?source:new Blob([await readDisplay(source)])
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
    <select aria-label="选择地区" value={selection??''} onChange={e=>select(e.target.value||null)}>
      <option value="">点击地图或选择地区</option>
      {districtOptions}
    </select>
    {selection&&valid&&<article>
      <button className="dismiss" aria-label="关闭地区" onClick={()=>select(null)}>×</button>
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
      <DistrictPanels panels={panels} key={JSON.stringify([districts[index][0],current])}
        region={districts[index][0]} owner={current??null} country={current?countries[current].name:undefined}
        values={values} busy={busy} run={run}/>
    </article>}
    <details className="legend"><summary>图例与图层</summary>
      <div>
        {metric?<small>0 {palette.map(c=><i key={c} style={{background:c}}/>)} {max.toLocaleString()} 人</small>
          :<small><i style={{background:empty}}/>{mode==='custom'?'未标注':'无主州'}　{markers?'● 首都':''}</small>}
        {layers.map(ref=><button key={ref.package+'/'+ref.path} onClick={()=>void addLayer(ref)}>{ref.package} · {ref.path}</button>)}
        <input type="file" aria-label="图层文件" accept=".json" onChange={e=>{
          const file=e.target.files?.[0];if(file)void addLayer(file);e.target.value=''
        }}/>
        {fileError&&<p role="alert">{fileError}</p>}
        <small>MapChart.net · MapChart Map · 已转换及重新着色 · CC BY-SA 4.0</small>
      </div>
    </details>
  </section>
}
