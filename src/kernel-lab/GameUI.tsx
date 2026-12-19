import {useEffect,useState,useRef,type CSSProperties,type ReactNode} from 'react'
import {invoke} from '@tauri-apps/api/core'
import {parseLayout, type Layout, type ModuleInfo} from './layout'
import type {calendarClock} from './clock'
import './game.css'

type Props={
  ui?:ModuleInfo; clock:ReturnType<typeof calendarClock>; step:string; busy:boolean; stopped:boolean
  error:string; notice:string; map?:(sea:string)=>ReactNode; panels:ReactNode
  advance:(count:number)=>Promise<void>; home:()=>void; save:()=>void; plugins:()=>void
}
export function GameUI(props:Props){
  const [layout,setLayout]=useState<Layout>()
  const [failure,setFailure]=useState('')
  const id=props.ui?.id, version=props.ui?.version
  useEffect(()=>{
    if(!id)return
    let active=true
    invoke('read_ui_layout',{id,version}).then(parseLayout).then(value=>{
      if(active)setLayout(value)
    }).catch(()=>{if(active)setFailure('无法读取界面，请检查插件版本与布局。')})
    return ()=>{active=false}
  },[id,version])
  if(!layout)return <main><p>{!id?'请安装游戏界面插件。':failure||'正在载入界面…'}</p>
    <button onClick={props.home}>主菜单</button> <button onClick={props.plugins}>插件</button>
    <button disabled={props.busy||props.stopped} onClick={props.save}>存档</button></main>
  return <Workspace {...props} layout={layout}/>
}

function Workspace({layout:l,clock,step,busy,stopped,error,notice,map,panels,advance,home,save}:Props&{layout:Layout}){
  const {date,hour,ticksPerDay}=clock
  const [span,setSpan]=useState(hour?1:l.spans[0])
  const [rate,setRate]=useState(2)
  const lastTick=useRef(0)
  const [running,setRunning]=useState(false)
  const [dismissed,dismiss]=useState('')
  useEffect(()=>{
    dismiss('')
    if(!notice)return
    const timer=setTimeout(()=>dismiss(notice),2400)
    return ()=>clearTimeout(timer)
  },[notice])
  const dialog=useRef<HTMLDialogElement>(null)
  const locked=busy||stopped
  const mapActive=l.stage==='map'&&!!map
  const stage=mapActive?map(l.colors.sea):panels
  const c=l.colors
  const theme={'--bar':c.bar,'--text':c.text,'--gold':c.gold,'--paper':c.paper,
    '--ink':c.ink,'--line':c.line,'--sea':c.sea} as CSSProperties
  useEffect(()=>{
    if(stopped||error)setRunning(false)
    if(!running||locked||error)return
    const interval=1000/rate
    const delay=lastTick.current?Math.max(0,lastTick.current+interval-performance.now()):interval
    const timer=setTimeout(()=>{
      lastTick.current=performance.now()
      void advance(1)
    },delay)
    return ()=>clearTimeout(timer)
  },[running,locked,error,step,advance,stopped,rate])
  useEffect(()=>{
    function pause(){if(document.hidden)setRunning(false)}
    document.addEventListener('visibilitychange',pause)
    return ()=>document.removeEventListener('visibilitychange',pause)
  },[])
  const widgets={
    brand:<div className="insignia"><span>{l.seal}</span><b>{l.title}</b></div>,
    clock:<div className="timeline">
      <small>{running?'推进中':'已暂停'}</small>
      <time>{date?String(date).replace(/(....)(..)(..)/,'$1 年 $2 月 $3 日'):'第 '+step+' 步'}{hour&&<strong> {hour}</strong>}</time>
      <select aria-label="推进跨度" value={span} disabled={locked||running} onChange={e=>setSpan(Number(e.target.value))}>
        {hour&&<option value={1}>1 tick</option>}
        {l.spans.filter(n=>n*ticksPerDay<=1024).map(n=><option key={n} value={n*ticksPerDay}>{n} {date?'天':'步'}</option>)}
        <option value={0}>持续推进</option>
      </select>
      {!span&&hour&&<select aria-label="推进速度" value={rate} onChange={e=>setRate(Number(e.target.value))}>
        {[1,2,4,8].map(n=><option key={n} value={n}>{n} tick/秒</option>)}
      </select>}
      <button className="advance" disabled={locked&&!running} onClick={()=>{
        if(span)void advance(span)
        else {lastTick.current=0;setRunning(!running)}
      }}>
        {running?'Ⅱ 暂停':'▶ 推进'}</button>
    </div>,
    panels:<button onClick={()=>{setRunning(false);dialog.current?.showModal()}}>{l.labels.panels}</button>,
    save:<button disabled={locked} onClick={save}>{l.labels.save}</button>,
    home:<button disabled={busy} onClick={home}>{l.labels.home}</button>
  }
  return <main className="workspace" style={theme} data-bar={l.bar} data-layers={l.layers}>
    <header>{l.controls.filter(key=>mapActive||key!=='panels').map(key=><div key={key} data-control={key}>{widgets[key]}</div>)}</header>
    <div className="stage">{stage||<p>当前组合没有可用面板。</p>}</div>
    {(error||notice!==dismissed)&&<output role={error?'alert':'status'}>{error||notice}</output>}
    {mapActive&&<dialog ref={dialog} data-side={l.drawer} aria-label={l.labels.panels}>
      <header><strong>{l.labels.panels}</strong><button aria-label="关闭" onClick={()=>dialog.current?.close()}>×</button></header>
      {panels||<p>暂无可用面板</p>}
    </dialog>}
  </main>
}
