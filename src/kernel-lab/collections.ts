// A preset is just an editable launch request. Only the host can create a session.
import type {ModuleInfo} from './layout.ts'

export type Selection=Record<string,string>
type PackageRef={id:string;version:string}
export type CatalogItem=ModuleInfo & {
  tag?:string; updates:boolean; missing?:[string,string][]
  services?:{provides?:Record<string,number>;requires?:Record<string,number>;conflicts?:string[]}
}
export type Collection={
  schema:1; description:string; default:boolean
  versions:Selection; providers:Selection; updateOrder:string[]; config:Record<string,unknown>
  ui:PackageRef; presentations:PackageRef[]
}
export type Preset=Collection & {key:string;name:string}
const record=(x:unknown):x is Record<string,unknown>=>!!x&&typeof x==='object'&&!Array.isArray(x)
const id=(s:unknown):s is string=>typeof s==='string'&&/^[a-z][a-z0-9_.-]{0,127}$/.test(s)
const version=(s:unknown):s is string=>typeof s==='string'&&/^[0-9][a-zA-Z0-9.+-]{0,127}$/.test(s)
const ref=(x:unknown):x is PackageRef=>record(x)&&id(x.id)&&version(x.version)
const own=(o:object,k:string)=>Object.prototype.hasOwnProperty.call(o,k)

export function parseCollection(input:unknown):Collection{
  const c=input as Collection
  if(!record(c)||c.schema!==1||typeof c.default!=='boolean'||typeof c.description!=='string'||c.description.length>256||
    !ref(c.ui)||!Array.isArray(c.presentations)||!c.presentations.every(ref)||
    new Set(c.presentations.map(p=>p.id)).size!==c.presentations.length||
    !record(c.versions)||!Object.keys(c.versions).length||Object.keys(c.versions).length>64||
    Object.entries(c.versions).some(([k,v])=>!id(k)||!version(v))||
    !record(c.providers)||Object.entries(c.providers).some(([k,v])=>!id(k)||!id(v)||!own(c.versions,v))||
    !record(c.config)||Object.keys(c.config).some(k=>!own(c.versions,k))||
    !Array.isArray(c.updateOrder)||c.updateOrder.some(k=>!id(k)||!own(c.versions,k))||
    new Set(c.updateOrder).size!==c.updateOrder.length)throw Error('组合清单无效或协议不兼容')
  return c
}

export function sessionArgs(versions:Selection, config:Record<string,unknown>, updateOrder:string[], providers:Selection, game:boolean){
  return {versions,updateOrder,providers,game,config:Object.fromEntries(
    Object.keys(versions).map(k=>[k,own(config,k)?config[k]:{}]))}
}

export function checkSelection(available:CatalogItem[],versions:Selection,order:string[],choices:Selection){
  const active=available.filter(p=>versions[p.id]===p.version)
  const problems=new Set<string>()
  const services=new Map<string,CatalogItem[]>()
  for(const [key,v] of Object.entries(versions)){
    if(!active.some(p=>p.id===key))problems.add('缺少插件 '+key+' @ '+v)
  }
  if(active.filter(p=>p.role==='mode').length!==1)problems.add('请选择一个游戏模式')
  for(const p of active){
    if(['ui','collection','presentation'].includes(p.role??''))problems.add('请从模拟列表移除 '+p.id)
    for(const [id,v] of p.requires??[])if(versions[id]!==v)problems.add((p.name??p.id)+' 需要 '+id+' @ '+v)
    for(const id of p.services?.conflicts??[])if(own(versions,id))problems.add(p.id+' 与 '+id+' 冲突')
    for(const key of Object.keys(p.services?.provides??{}))services.set(key,[...(services.get(key)??[]),p])
    if(!!p.updates!==order.includes(p.id))problems.add('更新顺序不匹配 · '+p.id)
  }
  if(order.some(key=>!own(versions,key))||new Set(order).size!==order.length)problems.add('更新顺序包含重复或未选的插件')
  const alternatives: {service:string;options:CatalogItem[]}[]=[]
  for(const [service,options] of services){
    if(options.length>1){
      alternatives.push({service,options})
      if(!choices[service])problems.add('请选择服务提供者 · '+service)
    }
  }
  for(const [key,value] of Object.entries(choices)){
    if(!services.get(key)?.some(p=>p.id===value))problems.add('服务提供者不可用 · '+key+' → '+value)
  }
  for(const p of active)for(const [key,v] of Object.entries(p.services?.requires??{})){
    const options=services.get(key)??[]
    if(!options.some(m=>(!choices[key]||m.id===choices[key])&&m.services!.provides![key]===v))
      problems.add((p.name??p.id)+' 需要服务 '+key+' v'+v)
  }
  return {problems:[...problems],alternatives}
}
