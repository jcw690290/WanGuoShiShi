import {Component,Fragment,lazy,Suspense,useEffect,useRef,useState,type CSSProperties,type ReactNode} from 'react'
import {invoke} from '@tauri-apps/api/core'
import {hasExit,parseLayout,parseController,displayResource,uiKey,read,record,reports,visible,command,type ModuleInfo,
  type Live,type Run,type Layout,type View,type Action,type Sources,type Playback} from './layout.ts'
import {CanvasView} from './Drawing'
import {upgradeLegacy} from './legacyLayout.ts'
import {Decisions} from './Panels'
import {playback} from './clock.ts'
import {describe} from './bridge'
import {readDisplay,decodeJson} from './resources'
import type {PanelValues} from './panelState'
import type {Detail} from './map/Atlas'
import {parsePresentation,resolvePresentation,type Resolved} from './map/presentation.ts'
import './game.css'

const Atlas=lazy(()=>import('./map/Atlas'))
type Props={
  ui?:ModuleInfo;presentations:ModuleInfo[];available:ModuleInfo[];session:Live|null;showMap:boolean
  values:PanelValues;step:string;busy:boolean;stopped:boolean;run:Run
  error:string;notice:string;advance:(count:number)=>Promise<void>
  home:()=>void;save:()=>void;plugins:()=>void
}

type Loaded={layout:Layout;surfaces:Map<string,Resolved>;lookups:Sources}
async function controller({id,version}:ModuleInfo,layout:Layout,event:string,detail?:Sources){
  const input={event,state:layout.state,...(detail?{input:detail}:{})}
  const result=await invoke<unknown>('ui_event',{id,version,input})
  const state=parseController(result)
  if(!record(result)||result.view===undefined)return {...layout,state}
  // The controller can replace the view, never the layout's bindings or host capabilities.
  const next=parseLayout({...layout,state,view:result.view})
  if(next.schema!==2)throw Error('不兼容的界面响应')
  return next
}
export async function prepareInterface(ui:ModuleInfo,session:Live,
  {available,presentations,showMap}:Pick<Props,'available'|'presentations'|'showMap'>){

  const {id,version}=ui
  const raw=ui.role==='ui'?await invoke('read_definition',{id,version,path:'data/ui.layout.json'}):
    await invoke('read_ui_layout',{id,version})
  const source=parseLayout(raw)
  let layout=source.schema===1?upgradeLegacy(source):source
  if(layout.controller)layout=await controller(ui,layout,'mount')
  const surfaces=new Map<string,Resolved>()
  if(showMap)for(const m of presentations){
    const spec=parsePresentation(await invoke('read_definition',{id:m.id,version:m.version,path:'data/presentation.json'}))
    const matched=resolvePresentation(spec,available,session)
    if(!matched)continue
    if(surfaces.has(spec.slot))throw Error('同一展示区域启用了多个插件，请在插件页选择一个')
    surfaces.set(spec.slot,matched)
  }
  return {layout,surfaces}
}
async function load(ui:ModuleInfo,session:Live,props:Props):Promise<Loaded>{
  const {layout,surfaces}=await prepareInterface(ui,session,props)
  const {available}=props
  const lookups:Sources=Object.create(null)
  for(const [key,lookup] of Object.entries(layout.lookups??{})){
    const target=displayResource(lookup.source,available,session)
    if(!target)continue
    const items=read(decodeJson(await readDisplay(target)),lookup.items)
    if(record(items))lookups[key]=Object.fromEntries(Object.entries(items).map(([id,item])=>[id,read(item,lookup.field)]))
  }
  return {layout,surfaces,lookups}
}

class Boundary extends Component<{fail:(e:unknown)=>void;children:ReactNode}>{
  state={failed:false}
  static getDerivedStateFromError(){return {failed:true}}
  componentDidCatch(error:unknown){this.props.fail(error)}
  render(){return this.state.failed?null:this.props.children}
}
export function GameUI(props:Props){
  const {ui,session,busy,stopped}=props
  const [loaded,setLoaded]=useState<Loaded>()
  const [failure,setFailure]=useState('')
  const [revision,retry]=useState(0)
  const signature=JSON.stringify([ui&&uiKey(ui),props.showMap,props.presentations.map(uiKey),session?.versions])
  function fail(reason:unknown){setFailure(describe(reason)||'界面插件异常')}
  useEffect(()=>{
    if(!ui||!session)return
    let active=true
    setFailure('')
    setLoaded(undefined)
    load(ui,session,props).then(result=>{if(active)setLoaded(result)}).catch(e=>{if(active)fail(e)})
    return ()=>{active=false}
  },[signature,revision])
  if(!loaded||!ui||!session||failure||stopped)return <main className="ui-recovery">
    <h2>{failure?'界面已暂停':!ui?'请安装或选择游戏界面插件':stopped?'会话已暂停':'正在载入界面…'}</h2>
    {(failure||props.error)&&<p role="alert">{failure||props.error}</p>}
    {failure&&<p>界面已停止运行，模拟会话仍保留。可重试或选择其他插件。</p>}
    <fieldset disabled={busy}>
      <button onClick={props.home}>主菜单</button>
      <button onClick={props.plugins}>插件</button>
      <button disabled={stopped} onClick={props.save}>存档</button>
      {failure&&<button onClick={()=>retry(r=>r+1)}>重新加载界面</button>}
    </fieldset>
  </main>
  return <Boundary fail={fail}><Workspace {...props} ui={ui} session={session} loaded={loaded} fail={fail}/></Boundary>
}

function Dialog({label,children,busy,open}:{label:string;children:ReactNode;busy:boolean;open:()=>void}){
  const ref=useRef<HTMLDialogElement>(null)
  const [shown,show]=useState(false)
  return <>
    <button disabled={busy} onClick={()=>{open();show(true);ref.current?.showModal()}}>{label}</button>
    <dialog ref={ref} aria-label={label} className="view-dialog" onClose={()=>show(false)}>
      <header><strong>{label}</strong><button onClick={()=>ref.current?.close()}>关闭</button></header>
      {shown&&children}
    </dialog>
  </>
}

function Workspace(props:Props&{ui:ModuleInfo;session:Live;loaded:Loaded;fail:(e:unknown)=>void}){
  const {loaded,session,values,step,error,notice,available,run,advance,ui,fail}=props
  const [layout,setLayout]=useState(loaded.layout)
  const [pending,setPending]=useState(false)
  const busy=props.busy||pending
  const [dismissed,dismiss]=useState('')
  const [rate,play]=useState(0)
  const lastTick=useRef(0)
  useEffect(()=>{
    dismiss('')
    if(!notice)return
    const timer=setTimeout(()=>dismiss(notice),2400)
    return ()=>clearTimeout(timer)
  },[notice])
  useEffect(()=>{
    if(error)play(0)
    if(!rate||busy||error)return
    const interval=1000/rate
    const delay=lastTick.current?Math.max(0,lastTick.current+interval-performance.now()):interval
    const timer=setTimeout(()=>{
      if(document.hidden){play(0);return}
      lastTick.current=performance.now()
      void advance(1)
    },delay)
    return ()=>clearTimeout(timer)
  },[rate,busy,error,step,advance])
  useEffect(()=>{
    function pause(){if(document.hidden)play(0)}
    function exit(e:KeyboardEvent){
      if(e.key==='Escape'&&!document.querySelector('dialog[open]')){play(0);if(!busy)props.home()}
    }
    document.addEventListener('visibilitychange',pause)
    document.addEventListener('keydown',exit)
    return ()=>{
      document.removeEventListener('visibilitychange',pause)
      document.removeEventListener('keydown',exit)
    }
  },[busy,props.home])
  const sources:Sources={...reports(layout.bindings,session,values),state:layout.state,
    session:{step,surface:loaded.surfaces.size>0}}
  const layers=available.filter(m=>session.versions[m.id]===m.version).flatMap(m=>
    (m.display??[]).filter(path=>path.endsWith('.layer.json')).map(path=>({package:m.id,path})))
  const c=layout.colors
  const theme={'--bar':c.bar,'--text':c.text,'--gold':c.gold,'--paper':c.paper,
    '--ink':c.ink,'--line':c.line,'--sea':c.sea} as CSSProperties
  const sending=useRef(false)
  async function emit(name:string,input?:Sources){
    if(busy||sending.current)return
    sending.current=true
    setPending(true)
    try{setLayout(await controller(ui,layout,name,input))}
    catch(e){fail(e)}
    finally{sending.current=false;setPending(false)}
  }
  useEffect(()=>{
    const name=layout.onResize
    if(!name)return
    let timer=0
    function resize(){
      clearTimeout(timer)
      timer=window.setTimeout(()=>void emit(name!,{width:window.innerWidth,height:window.innerHeight}),150)
    }
    window.addEventListener('resize',resize)
    return ()=>{window.removeEventListener('resize',resize);clearTimeout(timer)}
  },[layout,busy])
  async function act(action:Action,detail?:Detail){
    if(busy)return
    play(0)
    switch(action.kind){
      case 'home':return props.home()
      case 'save':return props.save()
      case 'plugins':return props.plugins()
      case 'close':return detail?.close()
      case 'advance':return advance(action.count)
      case 'set':return setLayout({...layout,state:{...layout.state,[action.key]:action.value}})
      case 'event':return emit(action.name)
      case 'command':
        return run('',async()=>{
          const result=await invoke<Record<string,unknown>>('dispatch',{message:command(layout,session,action,{...sources,selection:detail?.selection})})
          if(!('Applied' in result))throw result
        })
    }
  }
  function render(node:View,detail?:Detail):ReactNode{
    const data=detail?{...sources,selection:detail.selection}:sources
    if(!visible(data,node.when))return null
    if('children' in node){
      const children=node.children.map((child,i)=><Fragment key={i}>{render(child,detail)}</Fragment>)
      if(node.kind==='dialog')return <Dialog label={node.label} busy={busy} open={()=>play(0)}>{children}</Dialog>
      return node.kind==='toolbar'?<header>{children}</header>:<div className={'view-'+node.kind}>{children}</div>
    }
    switch(node.kind){
      case 'title':case 'text':case 'badge':{
        const v=read(data,node.from)
        const lookup=node.lookup&&loaded.lookups[node.lookup]
        const resolved=typeof v==='string'&&record(lookup)&&Object.prototype.hasOwnProperty.call(lookup,v)?lookup[v]:v
        const suffix=['string','number','boolean'].includes(typeof resolved)?String(resolved):node.from?'—':''
        return <span className={'view-'+node.kind}>{node.label}{suffix}</span>
      }
      case 'button':return <button disabled={busy} onClick={()=>void act(node.action,detail).catch(fail)}>{node.label}</button>
      case 'canvas':return <CanvasView node={node} data={data} emit={emit} fail={fail}
        background={node.background&&displayResource(node.background,available,session)}/>
      case 'list':{
        const rows=read(data,node.from)
        if(!Array.isArray(rows))return null
        return <ul className="view-list">{rows.slice(0,node.limit??100).map((row,i)=>{
          const v=node.field?read(row,node.field):row
          return <li key={i}>{['string','number','boolean'].includes(typeof v)?String(v):'—'}</li>
        })}</ul>
      }
      case 'table':{
        const rows=read(data,node.from)
        if(!Array.isArray(rows))return null
        return <div className="view-table"><table><thead><tr>
          {node.columns.map((col,i)=><th key={i}>{col.label}</th>)}
        </tr></thead><tbody>{rows.slice(0,node.limit??100).map((row,i)=><tr key={i}>
          {node.columns.map((col,j)=>{
            const value=col.field?read(row,col.field):row
            return <td key={j}>{['string','number','boolean'].includes(typeof value)?String(value):'—'}</td>
          })}
        </tr>)}</tbody></table></div>
      }
      case 'panels':return <Decisions panels={session.panels} values={values} busy={busy} run={run}/>
      case 'playback':return <Timeline spec={node} sources={data} step={step} busy={busy} running={!!rate}
        advance={advance} play={n=>{lastTick.current=0;play(n)}}/>
      case 'extension':return detail?.parts[node.part]
      case 'surface':{
        const presentation=loaded.surfaces.get(node.slot)
        if(!presentation)return render(node.fallback)
        return <Suspense fallback={<p>正在载入展示插件…</p>}>
          <Atlas presentation={presentation} sea={c.sea} layers={layers} panels={session.panels} values={values}
            busy={busy} run={run} side={node.side} fail={fail}
            detail={node.select==='inspect'?context=>render(node.detail,context):undefined}/>
        </Suspense>
      }
    }
  }
  return <main className="workspace" style={theme} data-layers={layout.layers}>
    {render(layout.view)}
    {!hasExit(layout.view,sources)&&<button className="host-exit" disabled={busy} onClick={props.home}>返回主菜单</button>}
    {(error||notice!==dismissed)&&<output role={error?'alert':'status'}>{error||notice}</output>}
  </main>
}

function Timeline({spec,sources,step,busy,running,advance,play}:{
  spec:Playback;sources:Sources;step:string;busy:boolean;running:boolean
  advance:(n:number)=>Promise<void>;play:(n:number)=>void
}){
  const {time,hour,options}=playback(spec,sources,step)
  const [span,setSpan]=useState(options[0].count)
  const [speed,setSpeed]=useState(spec.rates[0])
  const count=span&& !options.some(o=>o.count===span)?options[0].count:span
  const l=spec.labels
  return <div className="timeline">
    <time>{time}{hour&&<strong> {hour}</strong>}</time>
    <select aria-label="推进跨度" value={count} disabled={busy||running} onChange={e=>setSpan(Number(e.target.value))}>
      {options.map(o=><option key={o.count} value={o.count}>{o.label}</option>)}
      <option value={0}>{l.continuous}</option>
    </select>
    {!count&&<select aria-label="推进速度" value={speed} disabled={busy||running} onChange={e=>setSpeed(Number(e.target.value))}>
      {spec.rates.map(n=><option key={n} value={n}>{n} {l.speed}</option>)}
    </select>}
    <button className="advance" disabled={busy&&!running} onClick={()=>{
      if(count)void advance(count)
      else play(running?0:speed)
    }}>{running?'Ⅱ '+l.pause:'▶ '+l.play}</button>
  </div>
}
