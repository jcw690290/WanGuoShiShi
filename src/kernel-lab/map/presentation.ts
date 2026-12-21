import {displayResource,provider,requireValid,record,label,token,color,reference,read,type ModuleInfo,type Live,type Reference} from '../layout.ts'

type Series={source:Reference;field:string;title:string;label:string;unit:string;palette:string[]}
export type Presentation={
  schema:1;kind:'polygon';slot:string
  resources:{metadata:Reference;geometry:Reference;catalog:Reference}
  catalog:{items:string;title:string;color:string;marker:string}
  index:{source:Reference;field:string;title:string;empty:string;emptyColor:string}
  layers:Series[]
  action?:{name:string;schema:number;label:string;key:string;value:string;success:string}
  labels:{title:string;marker:string;neighbors:string;coast:string;inland:string;select:string;attribution:string}
}
export function parsePresentation(input:unknown){
  const p=input as Presentation
  requireValid(p?.schema===1&&p.kind==='polygon'&&token(p.slot)&&
    reference(p.resources?.metadata)&&reference(p.resources?.geometry)&&reference(p.resources?.catalog)&&
    [p.catalog?.items,p.catalog?.title,p.catalog?.color,p.catalog?.marker].every(token)&&
    reference(p.index?.source)&&token(p.index.field)&&label(p.index.title)&&label(p.index.empty)&&color(p.index.emptyColor)&&
    Array.isArray(p.layers)&&p.layers.length<=16&&p.layers.every(m=>reference(m?.source)&&token(m.field)&&
      label(m.title)&&label(m.label)&&label(m.unit)&&Array.isArray(m.palette)&&m.palette.length>=2&&m.palette.length<=24&&m.palette.every(color))&&
    record(p.labels)&&['title','marker','neighbors','coast','inland','select','attribution'].every(k=>label(p.labels[k as keyof Presentation['labels']])))
  const a=p.action
  if(a!==undefined)requireValid(a&&token(a.name)&&Number.isSafeInteger(a.schema)&&a.schema>0&&label(a.label)&&
    token(a.key)&&token(a.value)&&a.key!==a.value&&label(a.success))
  return p
}

export function resolvePresentation(spec:Presentation,available:ModuleInfo[],live:Live){
  const resource=(ref:Reference)=>displayResource(ref,available,live)
  const metadata=resource(spec.resources.metadata),geometry=resource(spec.resources.geometry),catalog=resource(spec.resources.catalog)
  const source=provider(live,spec.index.source)
  if(!source||!live.panels[source]||!metadata||!geometry||!catalog)return null
  const layers=spec.layers.flatMap(series=>{
    const id=provider(live,series.source)
    return id&&live.panels[id]?[{...series,id}]:[]
  })
  return {spec,metadata,geometry,catalog,source,layers}
}
export type Resolved=NonNullable<ReturnType<typeof resolvePresentation>>
export function indexAction({spec,source}:Resolved,key:string,value:string|null){
  const a=spec.action
  if(!a)throw Error('当前图层只读')
  return {module_id:source,name:a.name,schema:a.schema,payload:{[a.key]:key,[a.value]:value}}
}

export function column(report:unknown,field:string,layout:{id:string;version:number},year:number,length:number){
  if(!record(report)||report.map!==layout.id||report.layout!==layout.version||report.year!==year)return
  const v=read(report,field)
  return Array.isArray(v)&&v.length===length&&v.every(n=>Number.isSafeInteger(n)&&n>=0)?v as number[]:undefined
}
