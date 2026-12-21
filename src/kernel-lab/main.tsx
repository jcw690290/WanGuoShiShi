import {useEffect, useRef, useState} from 'react'
import {createRoot} from 'react-dom/client'
import {invoke, isTauri} from '@tauri-apps/api/core'
import {Decisions, queryPanel} from './Panels'
import {refreshPanels, type PanelValues} from './panelState'
import {Menu, type Page} from './Menu'
import {GameUI,prepareInterface} from './GameUI'
import {isLayout, isPresentation, type Live, uiKey} from './layout'
import {advance, close, create, describe, install, list, load, save, type Summary} from './bridge'
import {parseCollection, sessionArgs, type CatalogItem, type Preset, type Selection} from './collections'
import './style.css'
import './menu.css'

async function readPreset(m:CatalogItem):Promise<Preset>{
  const {id,version}=m
  const input=await invoke('read_definition',{id,version,path:'data/collection.json'})
  return {...parseCollection(input),key:uiKey(m),name:m.name??m.id}
}

function Client(){
  const [page,setPage]=useState<Page>('home')
  function go(next:Page){
    setNotice('')
    setError('')
    if((next==='lab')!==(page==='lab')){
      void run('',async()=>{
        await invoke('select_lab',{lab:next==='lab'})
        setPage(next)
        window.scrollTo(0,0)
      })
      return
    }
    setPage(next)
    window.scrollTo(0,0)
  }
  const [info,setInfo]=useState<Summary>()
  const [busy,setBusy]=useState(true)
  const [showMap,setShowMap]=useState(()=>localStorage.getItem('show-map')!=='false')
  function toggleMap(){
    localStorage.setItem('show-map',String(!showMap))
    setShowMap(!showMap)
  }
  const [preferred,setPreferred]=useState(()=>localStorage.getItem('game-ui'))
  const [views,setViews]=useState<string[]|null>(()=>{
    try{
      const input=JSON.parse(localStorage.getItem('game-presentations')??'null')
      return Array.isArray(input)&&input.every(k=>typeof k==='string')?input:null
    }catch{return null}
  })
  const available=info?.available??[]
  const layouts=available.filter(isLayout)
  const ui=layouts.find(m=>uiKey(m)===preferred)??layouts.find(m=>m.role==='ui')??layouts[0]
  const presentations=available.filter(m=>isPresentation(m)&&(!views||views.includes(uiKey(m))))
  function chooseUI(key:string){
    localStorage.setItem('game-ui',key)
    setPreferred(key)
  }
  function chooseViews(keys:string[]){
    localStorage.setItem('game-presentations',JSON.stringify(keys))
    setViews(keys)
  }
  function toggleView(m:CatalogItem,enabled:boolean){
    const other=presentations.filter(p=>p.id!==m.id).map(uiKey)
    chooseViews(enabled?[...other,uiKey(m)]:other)
  }
  const [selection,select]=useState<Selection>({})
  const [providers,setProviders]=useState('{}')
  const [config,setConfig]=useState('{}')
  const [order,setOrder]=useState<string[]>([])
  const [presets,setPresets]=useState<Preset[]>([])
  const [presetKey,setPresetKey]=useState('')
  const [presetWarnings,setPresetWarnings]=useState<string[]>([])
  const lastCatalog=useRef<string | undefined>(undefined)
  function apply(p:Preset|undefined,initial=false){
    select(p?.versions??{})
    setOrder(p?.updateOrder??[])
    setProviders(JSON.stringify(p?.providers??{}))
    setConfig(JSON.stringify(p?.config??{}))
    setPresetKey(p?.key??'')
    if(p){
      if(!initial||!preferred)chooseUI(uiKey(p.ui))
      if(!initial||views===null)chooseViews(p.presentations.map(uiKey))
    }
  }
  function reset(){apply(presets.find(p=>p.default)??presets[0])}
  async function updatePresets(state:Summary){
    const packages=state.available.filter(m=>m.role==='collection')
    const signature=JSON.stringify(packages.map(m=>m.identity))
    if(lastCatalog.current===signature)return
    const results=await Promise.allSettled(packages.map(readPreset))
    const next:Preset[]=[], warnings:string[]=[]
    results.forEach((r,index)=>{
      if(r.status==='fulfilled')next.push(r.value)
      else warnings.push(packages[index].id+' · '+describe(r.reason))
    })
    next.sort((a,b)=>Number(b.default)-Number(a.default)||a.name.localeCompare(b.name,'zh-CN')||
      b.key.localeCompare(a.key,'en',{numeric:true}))
    setPresets(next)
    setPresetWarnings(warnings)
    if(lastCatalog.current===undefined||(!presets.length&&!Object.keys(selection).length))apply(next[0],true)
    else if(!next.some(p=>p.key===presetKey))setPresetKey('')
    lastCatalog.current=signature
  }
  const [envelope,setEnvelope]=useState('{"module_id":"","name":"report","schema":1,"payload":{}}')
  const [reply,setReply]=useState<unknown>()
  async function send(op:string){
    setReply(undefined)
    setReply(await invoke(op,{message:JSON.parse(envelope)}))
  }
  const [values,setValues]=useState<PanelValues>({})
  const [notice,setNotice]=useState('')
  const [error,setError]=useState('')
  async function refresh(){
    let reports:PanelValues={}
    try{
      const state=await refreshPanels(list,queryPanel,setInfo,next=>{reports=next},id=>invoke('ui_report',{id}))
      if(state.smoke)await (await import('./smoke')).smoke()
      else {
        if(state.lab)setPage('lab')
        await updatePresets(state)
      }
    }finally{setValues(reports)}
  }
  async function run(label:string,action?:()=>Promise<unknown>){
    setBusy(true)
    setNotice('')
    setError('')
    try{
      if(action)await action()
      setNotice(label)
    }catch(e){setError(describe(e))}
    finally{
      try{await refresh()}catch(e){setError(describe(e))}
      setBusy(false)
    }
  }
  useEffect(()=>{
    if(!isTauri()){setBusy(false);return}
    refresh().catch(e=>setError(describe(e))).finally(()=>setBusy(false))
  },[])
  const live=info?.session
  function change(id:string,version:string,updates:boolean){
    const next={...selection}
    if(version)next[id]=version
    else delete next[id]
    select(next)
    const ids=order.filter(key=>key!==id)
    if(version&&updates)ids.push(id)
    setOrder(ids)
    setPresetKey('')
    if(!version){
      try{
        const choices=JSON.parse(providers) as Selection
        setProviders(JSON.stringify(Object.fromEntries(Object.entries(choices).filter(([,m])=>m!==id))))
      }catch{/* Lab keeps malformed input visible until corrected. */}
    }
  }
  function importPackages(files:File[]){
    return run('已校验并安装 '+files.length+' 项',async()=>{
      const failures=[]
      for(const file of files){
        try{
          if(!file.name.toLowerCase().endsWith('.wgss-plugin'))throw Error('请选择 .wgss-plugin 文件')
          if(file.size>2200000)throw Error('插件包超过 2,200,000 字节')
          await install(new Uint8Array(await file.arrayBuffer()))
        }catch(e){failures.push(file.name+' · '+describe(e))}
      }
      if(failures.length)throw Error(failures.join('，'))
    })
  }
  function newGame(){
    return run('',async()=>{
      if(!ui)throw Error('请先选择界面插件')
      const args=sessionArgs(selection,JSON.parse(config),order,JSON.parse(providers),true)
      const candidate=await invoke<Live>('validate_session',args)
      await prepareInterface(ui,candidate,{available,presentations,showMap})
      await invoke('create_session',args)
      go('game')
    })
  }
  if(page!=='game'&&page!=='lab')return <Menu page={page} go={go} busy={busy} notice={notice} error={error}
    info={info} selection={selection} change={change} reset={reset} start={newGame}
    ui={ui} chooseUI={chooseUI} install={importPackages} run={run} map={showMap} toggleMap={toggleMap}
    presets={presets} presetKey={presetKey} apply={apply} presetWarnings={presetWarnings}
    order={order} providers={providers} setProviders={setProviders} config={config}
    presentations={presentations} toggleView={toggleView}/>
  if(page==='game')return <GameUI key={ui&&uiKey(ui)} ui={ui} busy={busy} stopped={!live||!!live.fault}
    session={live??null} available={available} presentations={presentations} showMap={showMap}
    values={values} run={run} step={live?.completed_step??'0'}
    error={live?.fault?describe(live.fault):error} notice={notice}
    home={()=>go('home')} save={()=>go('save')} plugins={()=>go('plugins')}
    advance={count=>run('',()=>invoke('step',{count}))}/>
  return <main>
    <button onClick={()=>go('home')} disabled={busy}>‹ 主菜单</button>
    <header><div><small>万国史诗　/　KERNEL LAB　0.2 DRAFT</small><h1>内核验证</h1></div>
      <strong>{live ? live.fault ? '故障停止' : '运行中' : '未创建'}　·　步数 {live?.completed_step ?? '—'}</strong>
    </header>
    <section><h2>插件与会话</h2>
      <fieldset disabled={busy}><label>导入本地插件包（.wgss-plugin）　<input type="file" onChange={e => {
        const file = e.currentTarget.files?.[0]
        e.currentTarget.value = ''
        if(file)void importPackages([file])
      }}/></label></fieldset>
      {info?.bundleError && <p role="alert">官方插件安装失败 · {info.bundleError}</p>}
      <fieldset disabled={busy}>
        <button onClick={reset}>加载默认组合</button>
        <button onClick={()=>{select({});setOrder([]);setProviders('{}');setConfig('{}');setPresetKey('')}}>清空选择</button>
      </fieldset>
      <p>实验局与正式局分别运行和保存。插件安装与开局配置共用。</p>
      {info?.available.filter(m=>!isLayout(m)&&!isPresentation(m)&&m.role!=='collection').map(m => <div className="module" key={m.id+'@'+m.version}>
        <input type="checkbox" disabled={busy} aria-label={m.id+' '+m.version}
          checked={selection[m.id]===m.version} onChange={e=>change(m.id,e.target.checked?m.version:'',m.updates)}/>
        <details><summary>{m.id}　v{m.version} {m.identity?.kind && ({code:'代码',mixed:'混合',data:'数据'} as Record<string,string>)[m.identity.kind]} 　{live?.versions[m.id]===m.version ? '运行中' : ''}
          {m.missing?.length ? '缺少依赖 '+m.missing.map(pair=>pair.join('@')).join('、') : ''}</summary>
          <pre>{describe(m)}</pre></details></div>)}
      <fieldset disabled={busy}>
        <label>配置（按模块 ID）<textarea value={config} onChange={e=>setConfig(e.target.value)}/></label>
        <label>服务提供者（服务名 → 模块 ID，单个候选可留空对象）
          <textarea value={providers} onChange={e=>setProviders(e.target.value)}/>
        </label>
        {live && <details><summary>当前会话的服务绑定和缺失的可选服务</summary>
          <pre>{describe({bindings:live.bindings,unavailable:live.unavailable})}</pre></details>}
        <label>更新顺序（按勾选顺序）<pre>{order.join(' → ') || '仅事件'}</pre></label>
      </fieldset>
      <fieldset disabled={busy}>
        <button disabled={!Object.keys(selection).length} onClick={() => run('已新建会话', () => create(selection,JSON.parse(config),order,JSON.parse(providers)))}>新建会话</button>
        <button disabled={!live || !!live.fault} onClick={() => run('已保存实验局', save)}>保存实验局</button>
        <button onClick={() => run('已读取实验局', load)}>读取实验局</button>
        <button onClick={() => run('已将第一格副本读入实验局',()=>invoke('load_session',{importLegacy:true}))}>读取第一格副本</button>
        <button disabled={!live} onClick={() => run('已关闭', close)}>关闭</button>
      </fieldset>
    </section>
    {live && !live.fault && <Decisions panels={live.panels} values={values} busy={busy} run={run}/>}
    <section><h2>命令与查询</h2>
      <fieldset disabled={busy || !live || !!live.fault}>
        <button onClick={() => run('已推进一步', advance)}>推进一步</button>
        <textarea aria-label="消息 JSON" value={envelope} onChange={e=>setEnvelope(e.target.value)}/>
        <button onClick={()=>run('已收到命令结果',()=>send('dispatch'))}>发送命令</button>
        <button onClick={()=>run('已收到查询结果',()=>send('query'))}>发送查询</button>
      </fieldset>
      {reply !== undefined && <pre>{describe(reply)}</pre>}
      <p role="status">{busy ? '处理中…' : notice}</p>
      {(error || live?.fault) ? <pre role="alert">{live?.fault ? describe(live.fault) : error}</pre> : null}
    </section>
  </main>
}
createRoot(document.getElementById('root')!).render(<Client/>)
