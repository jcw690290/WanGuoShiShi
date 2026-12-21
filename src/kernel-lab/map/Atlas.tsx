import {useEffect,useRef,useState,type ReactNode} from 'react'
import {invoke} from '@tauri-apps/api/core'
import type {PanelValues} from '../panelState.ts'
import {readDisplay,decodeJson,type DisplayResource} from '../resources.ts'
import {color,read,record,reportKey,type Run} from '../layout.ts'
import {layer,parseRegions,type Layer,type Point} from './geometry.ts'
import {column,indexAction,displayOrder,featureFacts,seriesColor,type Resolved} from './presentation.ts'
import type {mount} from './renderer.ts'
import {DistrictPanels} from './DistrictPanels.tsx'
import type {Panels} from '../Panels'
import './atlas.css'

type MapData={
  id:string;version:number;width:number;height:number;sha256:string
  regions:Record<string,{name:string}>
  districts:Record<string,string[]>
}
export type Detail={
  selection:{id:string;title:string;group:string;key:string}
  parts:Record<'facts'|'metrics'|'action'|'panels',ReactNode>
  close:()=>void
}
type Engine=Awaited<ReturnType<typeof mount>>
type Props={
  sea:string
  layers:DisplayResource[]
  presentation:Resolved
  panels:Panels
  run:Run
  values:PanelValues
  busy:boolean
  side:'left'|'right'
  detail?:(data:Detail)=>ReactNode
  fail:(cause:unknown)=>void
}

async function load({spec,metadata,catalog,geometry}:Resolved){
  const [meta,opening,bytes]=await Promise.all([metadata,catalog,geometry].map(readDisplay))
  const atlas:MapData=decodeJson(meta)
  const source=decodeJson(opening)
  const records=read(source,spec.catalog.items)
  if(!record(records)||source.map!==atlas.id||source.layout!==atlas.version||
    !Number.isSafeInteger(source.year)||![atlas.width,atlas.height].every(n=>Number.isFinite(n)&&n>0))
    throw Error('展示数据与地图不匹配')
  const groups=Object.entries(records).map(([id,item])=>{
    const name=read(item,spec.catalog.title),fill=read(item,spec.catalog.color)
    const marker=read(item,spec.catalog.marker) as Point
    if(typeof name!=='string'||typeof fill!=='string'||!color(fill)||![marker?.x,marker?.y].every(Number.isFinite))
      throw Error('地图分组数据无效')
    return {id,name,fill,marker}
  })
  const {regions}=atlas
  const ids=Object.keys(regions)
  const districts=Object.entries(atlas.districts)
  const districtIndex=new Map(districts.flatMap(([,members],i)=>members.map(id=>[id,i] as const)))
  if(!ids.length||districtIndex.size!==ids.length||districts.flatMap(([,members])=>members).length!==ids.length||
    ids.some(id=>!districtIndex.has(id)||typeof regions[id].name!=='string'))throw Error('地图地区索引无效')
  const digest=await crypto.subtle.digest('SHA-256',bytes)
  if(Array.from(new Uint8Array(digest),b=>b.toString(16).padStart(2,'0')).join('')!==atlas.sha256)
    throw Error('地图文件摘要不符')
  const options=ids.map(id=><option key={id} value={id}>{regions[id].name} · {id}</option>)
  return {atlas,regions,ids,districts,districtIndex,options,groups,year:source.year,shapes:parseRegions(decodeJson(bytes),ids)}
}

function report(values:PanelValues,id:string){
  const result=values[reportKey(id)]??values[id]
  return result&&'Applied' in result?result.Applied:null
}
type Loaded=Awaited<ReturnType<typeof load>>
export default function Atlas(props:Props){
  const [data,setData]=useState<Loaded>()
  useEffect(()=>{
    let closed=false
    void load(props.presentation).then(value=>{if(!closed)setData(value)}).catch(e=>{if(!closed)props.fail(e)})
    return ()=>{closed=true}
  },[])
  return data?<Ready {...props} data={data}/>:<p role="status">正在读取地图资源…</p>
}

function Ready({values,presentation,busy,layers,data,sea,panels,run,side,detail,fail}:Props & {data:Loaded}){
  const {atlas,regions,ids,districts,districtIndex,options,groups,year,shapes}=data
  const {spec,source}=presentation
  const {labels,index:base,action}=spec
  const host=useRef<HTMLDivElement>(null)
  const [engine,setEngine]=useState<Engine>()
  const [selection,select]=useState<string|null>(null)
  const [hover,setHover]=useState<string|null>(null)
  const [mode,setMode]=useState('base')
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
    }).catch(e=>{if(!closed)fail(e)})
    return ()=>{closed=true;instance?.destroy()}
  },[sea])
  const result=report(values,source)
  const order=displayOrder(result,districts.map(([id])=>id),groups.map(g=>g.id))
  const columnValues=column(result,base.field,atlas,year,districts.length)
  const indices=columnValues&&order.rows.map(i=>columnValues[i])
  const valid=indices&&indices.every(n=>n<=groups.length)
  const group=(i:number)=>valid?groups[order.groups[indices[i]-1]]:undefined
  const series=presentation.layers.flatMap((l,i)=>{
    const data=column(report(values,l.id),l.field,atlas,year,districts.length)
    return data?[{...l,data:order.rows.map(row=>data[row]),key:String(i)}]:[]
  })
  const metric=series.find(m=>m.key===mode)
  const max=metric?metric.data.reduce((a,b)=>Math.max(a,b),1):1
  useEffect(()=>{
    if(!engine||!valid)return
    const colors=ids.map(id=>{
      const i=districtIndex.get(id)!
      if(mode==='custom'&&extra)return extra.colors[id]??base.emptyColor
      if(metric)return seriesColor(metric,metric.data[i],max)
      return group(i)?.fill??base.emptyColor
    })
    engine.paint({colors,selected:selection?(spec.highlight==='feature'?[selection]:districts[districtIndex.get(selection)!][1]):[],markers:markers?groups.map(g=>g.marker):[]})
  },[engine,values,mode,selection,markers,extra])

  const index=selection?districtIndex.get(selection)!:-1
  const current=group(index)
  const visible=hover?group(districtIndex.get(hover)!):undefined
  async function addLayer(source:File|DisplayResource){
    try{
      const file=source instanceof File?source:new Blob([await readDisplay(source)])
      if(file.size>256*1024)throw Error('图层不能超过 256 KiB')
      setExtra(layer(JSON.parse(await file.text()),atlas.id,new Set(ids)))
      setMode('custom')
      setFileError('')
    }catch(e){setFileError(String(e))}
  }
  function inspect(id:string){
    if(!detail)return null
    const key=districts[index][0]
    const facts=<p>{featureFacts(spec,regions,id).map((text,i)=><span key={i}>{text}　</span>)}</p>
    const metrics=<div className="map-metrics">{series.map(m=><span key={m.key}>{m.label} {m.data[index].toLocaleString()}{m.unit}</span>)}</div>
    const form=action&&presentation.target&&<form key={JSON.stringify([id,key,current?.id])} onSubmit={e=>{
      e.preventDefault()
      const code=String(new FormData(e.currentTarget).get('value')??'')
      if(action.value&&!action.target&&code===(current?.id??''))return
      void run(action.success,async()=>{
        const result=await invoke<Record<string,unknown>>('dispatch',{message:indexAction(presentation,key,id,code||null)})
        if(!('Applied' in result))throw result
      })
    }}>
      {action.value&&<select name="value" aria-label={base.title} defaultValue={current?.id??''} required={action.allowEmpty===false}>
        <option disabled={action.allowEmpty===false} value="">{base.empty}</option>
        {groups.map(g=><option key={g.id} value={g.id}>{g.name}</option>)}
      </select>}
      <button disabled={busy}>{action.label}</button>
    </form>
    const contributions=<DistrictPanels panels={panels} key={JSON.stringify([key,current?.id])}
      region={key} owner={current?.id??null} country={current?.name} values={values} busy={busy} run={run}/>
    return <article data-side={side}>{detail({
      selection:{id,title:regions[id].name,group:current?.name??base.empty,key},
      close:()=>select(null),parts:{facts,metrics,action:form,panels:contributions}
    })}</article>
  }
  return <section className="atlas" aria-label={labels.title}>
    <header>
      <select aria-label="地图模式" value={mode} onChange={e=>setMode(e.target.value)}>
        <option value="base">{base.title}</option>
        {series.map(m=><option key={m.key} value={m.key}>{m.title}</option>)}
        {extra&&<option value="custom">{extra.name}</option>}
      </select>
      <label><input type="checkbox" checked={markers} onChange={e=>setMarkers(e.target.checked)}/>{labels.marker}</label>
    </header>
    <div className="atlas-screen">
      <div className="atlas-canvas" style={{visibility:valid?'visible':'hidden'}} ref={host}/>
      {(!engine||!valid)&&<p role="status">{!valid?'地图与地区数据不匹配':'正在加载地图…'}</p>}
      <div className="atlas-camera">
        <button aria-label="放大" onClick={()=>engine?.zoom(1.6)}>＋</button>
        <button aria-label="缩小" onClick={()=>engine?.zoom(1/1.6)}>−</button>
        <button onClick={()=>engine?.reset()}>全图</button>
      </div>
      {hover&&<span className="atlas-hover">{regions[hover].name}{visible?' · '+visible.name:''}</span>}
    </div>
    <select aria-label="选择地区" value={selection??''} onChange={e=>select(e.target.value||null)}>
      <option value="">{labels.select}</option>{options}
    </select>
    {selection&&valid&&inspect(selection)}
    <details className="legend"><summary>图例与图层</summary>
      <div>
        {metric?<small>0 {metric.palette.map((c,i)=><i key={i} style={{background:c}}/>)} {max.toLocaleString()} {metric.unit}</small>
          :<small><i style={{background:base.emptyColor}}/>{mode==='custom'?'未标注':base.empty}　{markers?'● '+labels.marker:''}</small>}
        {layers.map(ref=><button key={ref.package+'/'+ref.path} onClick={()=>void addLayer(ref)}>{ref.package} · {ref.path}</button>)}
        <input type="file" aria-label="图层文件" accept=".json" onChange={e=>{
          const file=e.target.files?.[0];if(file)void addLayer(file);e.target.value=''
        }}/>
        {fileError&&<p role="alert">{fileError}</p>}
        <small>{labels.attribution}</small>
      </div>
    </details>
  </section>
}
