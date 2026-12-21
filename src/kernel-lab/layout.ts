import type {Drawing} from './graphics.ts'
import type {Panels} from './Panels'
import type {PanelValues} from './panelState'
import {legacyResource,parseLegacyLayout,type LegacyLayout} from './legacyLayout.ts'

export type ModuleInfo={
  id:string;version:string;name?:string;display?:string[];identity?:{kind?:string;package_format?:number};requires?:[string,string][]
  role?:string;exports?:Record<string,string>
}
export type Live={
  reports?:string[];panels:Panels;bindings:Record<string,{provider:string,version:number}>;versions:Record<string,string>
}
export type Run=(label:string,action:()=>Promise<unknown>)=>Promise<void>
export const uiKey=(m:ModuleInfo)=>m.id+'@'+m.version
const standalone=(m:ModuleInfo,path:string)=>m.identity?.kind==='data'&&!m.requires?.length&&!!m.display?.includes(path)
export function isLayout(m:ModuleInfo){
  return (!m.role||m.role==='ui'||(m.role==='data'&&m.identity?.package_format===2))&&standalone(m,'data/ui.layout.json')
}
export function isPresentation(m:ModuleInfo){
  return m.role==='presentation'&&standalone(m,'data/presentation.json')
}

export type Reference={service:string;version:number}
export type Fields=Record<string,string|number|boolean>
export type Lookup={source:Reference;items:string;field:string}
export type Sources=Record<string,unknown>
export type Action=
  |{kind:'home'|'save'|'plugins'|'close'}
  |{kind:'advance';count:number}
  |{kind:'set';key:string;value:Fields[string]}
  |{kind:'event';name:string}
  |{kind:'command';source:string;name:string;schema:number;payload:Fields;from?:Record<string,string>}
export type Playback={
  kind:'playback';spans:number[];rates:number[];date?:string;ticks?:string;factor?:string;hours?:string[]
  labels:{single:string;unit:string;step:string;play:string;pause:string;continuous:string;speed:string}
}
type Condition={from:string;equals?:Fields[string];not?:boolean}
export type View={when?:Condition}&(
  |{kind:'row'|'column'|'grid'|'card'|'toolbar'|'stage'|'scroll';children:View[]}
  |{kind:'text'|'title'|'badge';label:string;from?:string;lookup?:string}
  |{kind:'button';label:string;action:Action}
  |{kind:'list';from:string;field?:string;limit?:number}
  |{kind:'dialog';label:string;children:View[]}
  |Drawing
  |{kind:'table';from:string;columns:{label:string;field?:string}[];limit?:number}
  |{kind:'panels'}
  |{kind:'surface';slot:string;select:'inspect'|'highlight';side:'left'|'right';detail:View;fallback:View}
  |{kind:'extension';part:'facts'|'metrics'|'action'|'panels'}
  |Playback
)
export type Layout={
  schema:2;colors:LegacyLayout['colors'];state:Fields;bindings:Record<string,Reference>;view:View
  lookups?:Record<string,Lookup>;controller?:boolean;onResize?:string;layers?:'top'|'bottom'
}

export function requireValid(test:unknown):asserts test{
  if(!test)throw Error('界面定义无效或版本不兼容')
}
export function record(x:unknown):x is Record<string,unknown>{
  return !!x&&typeof x==='object'&&!Array.isArray(x)
}
export const label=(x:unknown)=>typeof x==='string'&&x.length<=128
export const color=(x:unknown)=>typeof x==='string'&&/^#[a-f0-9]{6}$/i.test(x)
export const token=(x:unknown)=>typeof x==='string'&&/^[a-zA-Z][a-zA-Z0-9_-]{0,63}$/.test(x)
const path=(x:unknown)=>typeof x==='string'&&x.length<=160&&x.split('.').every(k=>token(k)||/^\d+$/.test(k))
const scalar=(x:unknown)=>label(x)||Number.isSafeInteger(x)||typeof x==='boolean'
const count=(n:number,max=1024)=>Number.isSafeInteger(n)&&n>0&&n<=max
export const reference=(x:Reference)=>!!x&&path(x.service)&&count(x.version,0xffffffff)
const fields=(x:unknown):x is Fields=>record(x)&&Object.keys(x).length<=64&&
  Object.entries(x).every(([k,v])=>token(k)&&scalar(v))
export function parseController(result:unknown){
  requireValid(record(result)&&fields(result.state))
  return result.state
}
function validAction(a:Action,l:Layout,detail:boolean){
  switch(a.kind){
    case 'home':case 'save':case 'plugins':return true
    case 'close':return detail
    case 'set':return token(a.key)&&scalar(a.value)
    case 'advance':return count(a.count)
    case 'event':return l.controller&&token(a.name)
    case 'command':return Object.prototype.hasOwnProperty.call(l.bindings,a.source)&&token(a.name)&&count(a.schema,0xffffffff)&&fields(a.payload)&&
      (a.from===undefined||(record(a.from)&&Object.keys(a.from).length+Object.keys(a.payload).length<=64&&
        Object.entries(a.from).every(([k,v])=>token(k)&&!Object.prototype.hasOwnProperty.call(a.payload,k)&&path(v))))
    default:return false
  }
}
export function parseLayout(input:unknown):LegacyLayout|Layout{
  if(record(input)&&input.schema===1)return parseLegacyLayout(input)
  const l=input as Layout
  requireValid(l?.schema===2&&record(l.colors)&&['bar','text','gold','ink','paper','line','sea'].every(k=>color(l.colors[k as keyof Layout['colors']]))&&
    fields(l.state)&&record(l.bindings)&&Object.entries(l.bindings).every(([k,v])=>token(k)&&!['state','session','selection'].includes(k)&&reference(v))&&
    (l.controller===undefined||typeof l.controller==='boolean')&&(!l.layers||['top','bottom'].includes(l.layers)))
  if(l.lookups!==undefined)requireValid(record(l.lookups)&&Object.keys(l.lookups).length<=8&&
    Object.entries(l.lookups).every(([k,v])=>token(k)&&reference(v?.source)&&token(v.items)&&token(v.field)))
  const event=(value:unknown)=>value===undefined||(l.controller===true&&token(value))
  requireValid(event(l.onResize))
  let remaining=192, pixels=2*1024*1024, shapes=512, canvases=8
  function validate(v:View,depth:number,detail:boolean){
    requireValid(depth<=12&&--remaining>=0&&record(v)&&(!v.when||path(v.when.from)&&
      (v.when.equals===undefined||scalar(v.when.equals))&&(v.when.not===undefined||typeof v.when.not==='boolean')))
    switch(v.kind){
      case 'row':case 'column':case 'grid':case 'card':case 'stage':case 'toolbar':case 'scroll':
        requireValid(Array.isArray(v.children)&&v.children.length)
        for(const c of v.children)validate(c,depth+1,detail)
        break
      case 'text':case 'title':case 'badge':requireValid(label(v.label)&&(v.from===undefined||path(v.from))&&
        (v.lookup===undefined||token(v.lookup)&&l.lookups&&Object.prototype.hasOwnProperty.call(l.lookups,v.lookup)));break
      case 'button':requireValid(label(v.label)&&v.label.trim()&&v.action&&validAction(v.action,l,detail));break
      case 'list':
        requireValid(path(v.from)&&(v.field===undefined||path(v.field))&&(v.limit===undefined||count(v.limit,256)))
        break
      case 'dialog':
        requireValid(label(v.label)&&v.label.trim()&&Array.isArray(v.children)&&v.children.length)
        for(const child of v.children)validate(child,depth+1,detail)
        break
      case 'canvas':{
        const coord=(n:number)=>Number.isSafeInteger(n)&&n>=0&&n<=1024
        requireValid(label(v.label)&&v.label.trim()&&count(v.width)&&count(v.height)&&
          --canvases>=0&&(pixels-=v.width*v.height)>=0&&event(v.onPress)&&event(v.onKey)&&
          (v.background===undefined||reference(v.background))&&
          (v.animate===undefined||typeof v.animate==='boolean')&&
          Array.isArray(v.shapes)&&(shapes-=v.shapes.length)>=0&&v.shapes.every(s=>
            color(s?.color)&&coord(s.x)&&coord(s.y)&&(
              (s.kind==='rect'&&count(s.width)&&count(s.height)&&
                (s.from===undefined||(path(s.from)&&s.max!==undefined&&count(s.max,Number.MAX_SAFE_INTEGER))))||
              (s.kind==='circle'&&count(s.radius))||
              (s.kind==='line'&&coord(s.endX)&&coord(s.endY)))))
        break
      }
      case 'table':
        requireValid(path(v.from)&&Array.isArray(v.columns)&&v.columns.length>0&&v.columns.length<=16&&
          v.columns.every(c=>label(c?.label)&&(c.field===undefined||path(c.field)))&&
          (v.limit===undefined||count(v.limit,256)))
        break
      case 'panels':break
      case 'surface':
        requireValid(!detail&&token(v.slot)&&['left','right'].includes(v.side)&&['inspect','highlight'].includes(v.select))
        validate(v.detail,depth+1,true)
        validate(v.fallback,depth+1,false)
        break
      case 'extension':requireValid(detail&&['facts','metrics','action','panels'].includes(v.part));break
      case 'playback':
        requireValid(Array.isArray(v.spans)&&v.spans.length&&v.spans.length<=16&&v.spans.every(n=>count(n))&&
          Array.isArray(v.rates)&&v.rates.length&&v.rates.length<=12&&v.rates.every(n=>count(n,16))&&
          [v.date,v.ticks,v.factor].every(x=>x===undefined||path(x))&&
          (!v.hours||Array.isArray(v.hours)&&v.hours.length<=96&&v.hours.every(label))&&record(v.labels)&&
          ['single','unit','step','play','pause','continuous','speed'].every(k=>label(v.labels[k as keyof Playback['labels']])))
        break
      default:requireValid(false)
    }
  }
  validate(l.view,1,false)
  return l
}
export function provider(live:Live,ref:Reference){
  const binding=live.bindings[ref.service]
  return binding?.version===ref.version?binding.provider:undefined
}
export function displayResource(ref:Reference,available:ModuleInfo[],live:Live){
  const id=provider(live,ref)
  if(!id)return !live.bindings[ref.service]&&ref.version===1?legacyResource(ref.service,available,live):undefined
  const m=available.find(m=>m.id===id&&m.version===live.versions[id])
  const path=m?.exports?.[ref.service]
  if(path&&m?.display?.includes(path))return {package:id,path}
}
// A report and a custom decision panel can expose different queries.
export const reportKey=(id:string)=>'@report/'+id
export function reports(refs:Layout['bindings'],live:Live,values:PanelValues):Sources{
  return Object.fromEntries(Object.entries(refs).map(([key,ref])=>{
    const id=provider(live,ref)
    const result=id&&(values[reportKey(id)]??values[id])
    return [key,result&&'Applied' in result?result.Applied:null]
  }))
}
// Select own fields only. Strings are rendered as text, never interpreted as JS or markup.
export function read(data:unknown,path?:string):unknown{
  if(!path)return undefined
  for(const key of path.split('.')){
    if(!data||typeof data!=='object'||!Object.prototype.hasOwnProperty.call(data,key))return undefined
    data=(data as Sources)[key]
  }
  return data
}
export function visible(data:Sources,c?:Condition){
  if(!c)return true
  const value=read(data,c.from)
  const show=c.equals===undefined?!!value:c.equals===value
  return c.not?!show:show
}
export function hasExit(node:View,data:Sources):boolean{
  if(!visible(data,node.when)||node.kind==='dialog')return false
  if('children' in node)return node.children.some(c=>hasExit(c,data))
  return node.kind==='button'&&node.action.kind==='home'
}
export function command(l:Layout,live:Live,action:Extract<Action,{kind:'command'}>,data:Sources={}){
  const module_id=provider(live,l.bindings[action.source])
  if(!module_id)throw Error('服务不可用')
  const bound=Object.entries(action.from??{}).map(([k,path])=>{
    const value=read(data,path)
    requireValid(scalar(value))
    return [k,value]
  })
  return {module_id,name:action.name,schema:action.schema,payload:{...action.payload,...Object.fromEntries(bound)}}
}
