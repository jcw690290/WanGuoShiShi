import {displayResource,provider,requireValid,record,label,token,color,reference,read,type ModuleInfo,type Live,type Reference} from '../layout.ts'

type Series={source:Reference;field:string;title:string;label:string;unit:string;palette:string[];scale?:'linear'|'sqrt'|'log'}
export type Presentation={
  schema:1;kind:'polygon';slot:string
  resources:{metadata:Reference;geometry:Reference;catalog:Reference}
  catalog:{items:string;title:string;color:string;marker:string}
  index:{source:Reference;field:string;title:string;empty:string;emptyColor:string}
  layers:Series[]
  facts?:{field:string;label:string;yes?:string;no?:string;references?:boolean}[]
  highlight?:'feature'|'group'
  action?:{name:string;schema:number;label:string;key:string;value?:string;success:string
    target?:Reference;subject?:'feature'|'group';allowEmpty?:boolean}
  labels:{title:string;marker:string;neighbors:string;coast:string;inland:string;select:string;attribution:string}
}
export function parsePresentation(input:unknown){
  const p=input as Presentation
  requireValid(p?.schema===1&&p.kind==='polygon'&&token(p.slot)&&
    reference(p.resources?.metadata)&&reference(p.resources?.geometry)&&reference(p.resources?.catalog)&&
    [p.catalog?.items,p.catalog?.title,p.catalog?.color,p.catalog?.marker].every(token)&&
    reference(p.index?.source)&&token(p.index.field)&&label(p.index.title)&&label(p.index.empty)&&color(p.index.emptyColor)&&
    Array.isArray(p.layers)&&p.layers.length<=16&&p.layers.every(m=>reference(m?.source)&&token(m.field)&&
      (!m.scale||['linear','sqrt','log'].includes(m.scale))&&label(m.title)&&label(m.label)&&label(m.unit)&&Array.isArray(m.palette)&&m.palette.length>=2&&m.palette.length<=24&&m.palette.every(color))&&
    record(p.labels)&&['title','marker','neighbors','coast','inland','select','attribution'].every(k=>label(p.labels[k as keyof Presentation['labels']])))
  if(p.highlight!==undefined)requireValid(p.highlight==='feature'||p.highlight==='group')
  if(p.facts!==undefined)requireValid(Array.isArray(p.facts)&&p.facts.length<=16&&p.facts.every(f=>
    token(f?.field)&&label(f.label)&&(f.references===undefined||typeof f.references==='boolean')&&
    ((f.yes===undefined&&f.no===undefined)||(label(f.yes)&&label(f.no)))))
  const a=p.action
  if(a!==undefined)requireValid(a&&token(a.name)&&Number.isSafeInteger(a.schema)&&a.schema>0&&label(a.label)&&
    token(a.key)&&(a.value===undefined||token(a.value)&&a.key!==a.value)&&label(a.success)&&
    (a.subject===undefined||a.subject==='feature'||a.subject==='group')&&
    (a.allowEmpty===undefined||typeof a.allowEmpty==='boolean')&&
    (a.target===undefined||reference(a.target)))
  return p
}

export function resolvePresentation(spec:Presentation,available:ModuleInfo[],live:Live){
  const resource=(ref:Reference)=>displayResource(ref,available,live)
  const metadata=resource(spec.resources.metadata),geometry=resource(spec.resources.geometry),catalog=resource(spec.resources.catalog)
  const source=provider(live,spec.index.source)
  const readable=(id:string)=>live.panels[id]||live.reports?.includes(id)
  if(!source||!readable(source)||!metadata||!geometry||!catalog)return null
  const layers=spec.layers.flatMap(series=>{
    const id=provider(live,series.source)
    return id&&readable(id)?[{...series,id}]:[]
  })
  const target=spec.action?.target?provider(live,spec.action.target):source
  return {spec,metadata,geometry,catalog,source,layers,target}
}
export type Resolved=NonNullable<ReturnType<typeof resolvePresentation>>
export function indexAction({spec,target}:Pick<Resolved,'spec'|'target'>,group:string,feature:string,value:string|null){
  const a=spec.action
  if(!a||!target)throw Error('当前图层只读')
  if(a.value&&a.allowEmpty===false&&!value)throw Error('请选择一项')
  const payload:Record<string,string|null>={[a.key]:a.subject==='feature'?feature:group}
  if(a.value)payload[a.value]=value
  return {module_id:target,name:a.name,schema:a.schema,payload}
}

export function column(report:unknown,field:string,layout:{id:string;version:number},year:number,length:number){
  if(!record(report)||report.map!==layout.id||report.layout!==layout.version||report.year!==year)return
  const v=read(report,field)
  return Array.isArray(v)&&v.length===length&&v.every(n=>Number.isSafeInteger(n)&&n>=0)?v as number[]:undefined
}

// Check a bijection before interpreting any integer column. Earlier world
// reports without either ID vector retain their original ordering contract.
export function displayOrder(report:unknown,districts:string[],groups:string[]){
  const index=(keys:string[],order:unknown)=>{
    if(!Array.isArray(order)||order.length!==keys.length||new Set(order).size!==keys.length||new Set(keys).size!==keys.length)
      throw Error('展示目录与模拟 ID 数量不符或重复')
    const positions=new Map(order.map((id,i)=>[id,i]))
    return keys.map(id=>{
      const i=positions.get(id)
      if(i===undefined)throw Error('展示目录与模拟 ID 不匹配 · '+id)
      return i
    })
  }
  if(!record(report)||(!('district_ids' in report)&&!('country_ids' in report)))
    return {rows:districts.map((_,i)=>i),groups:groups.map((_,i)=>i)}
  const rows=index(districts,report.district_ids)
  const positions=index(groups,report.country_ids)
  const catalog:number[]=[]
  positions.forEach((position,i)=>{catalog[position]=i})
  return {rows,groups:catalog}
}

export function seriesColor(series:Series,value:number,max:number){
  const transform=series.scale==='sqrt'?Math.sqrt:series.scale==='log'?Math.log1p:(n:number)=>n
  const n=series.palette.length
  return series.palette[Math.min(n-1,Math.floor(transform(value)*n/transform(Math.max(1,max))))]
}

export function featureFacts(spec:Presentation,regions:Record<string,{name:string}>,id:string){
  // Schema 1 packages published before declarative facts.
  const facts:NonNullable<Presentation['facts']>=spec.facts??[
    {field:'terrain',label:''},
    {field:'coastal',label:'',yes:spec.labels.coast,no:spec.labels.inland},
    {field:'neighbors',label:spec.labels.neighbors+'　',references:true}
  ]
  return facts.map(f=>{
    const v=read(regions[id],f.field)
    if(f.references){
      if(!Array.isArray(v)||!v.every(key=>typeof key==='string'&&Object.prototype.hasOwnProperty.call(regions,key)))
        throw Error('展示数据引用无效 · '+f.field)
      return f.label+(v.map(key=>regions[key].name).join('、')||'—')
    }
    if(typeof v==='boolean')return f.label+((v?f.yes:f.no)??String(v))
    return f.label+(typeof v==='string'||typeof v==='number'?String(v):'—')
  })
}
