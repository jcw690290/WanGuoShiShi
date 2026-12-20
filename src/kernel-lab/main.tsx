import { lazy, Suspense, useEffect, useState } from 'react'
import { flushSync } from 'react-dom'
import { createRoot } from 'react-dom/client'
import { invoke, isTauri } from '@tauri-apps/api/core'
import { readDisplay, decodeJson } from './resources'
import { Decisions, panelCall, queryPanel, type Panels } from './Panels'
import { readPanels, refreshPanels, type PanelValues } from './panelState'
import { Menu, type Page } from './Menu'
import {calendarClock} from './clock'
import {version as officialVersion} from '../../official plugins/atlas/world.json'
import {queryRegion,setTax} from './map/economy.ts'
import {GameUI} from './GameUI'
import {isLayout,uiKey,parseLayout} from './layout'
import './style.css'
import './menu.css'

export type Summary = {
  bundleError?: string | null
  smoke: boolean
  available: { id: string, name?:string, tag?:string, requires?:[string,string][], version: string, updates: boolean, display?: string[], identity?: {kind?:string}, missing?: [string,string][] }[]
  session: { panels: Panels, bindings: Record<string,{provider:string,version:number}>, unavailable: Record<string,Record<string,number>>, versions: Record<string,string>, enabled: string[], completed_step: string, fault: unknown } | null
}
const Atlas = lazy(() => import('./map/Atlas.tsx'))
const counter = 'fixture.counter'
const observer = 'fixture.observer'
const list = () => invoke<Summary>('list_modules')
async function message(module_id: string, name: string, amount?: number) {
  const payload = amount === undefined ? {} : { amount }
  const result = await invoke<Record<string, unknown>>(name === 'add' ? 'dispatch' : 'query',
    { message: { module_id, name, schema: 1, payload } })
  if (!('Applied' in result)) throw result
  return result.Applied
}
const advance = () => invoke('step', { count: 1 })
export type Selection = Record<string,string>
const official = ['map.earth','scenario.1913','calendar', 'world', 'ai', 'population', 'ui'].map(key => 'official.' + key)
const fixtures = { [counter]: '0.1.0', [observer]: '0.1.0' }
function create(versions: Selection, config: Record<string,unknown> = {}, updateOrder = [counter], providers: Record<string,string> = {}) {
  return invoke('create_session', { versions, updateOrder, providers, config: Object.fromEntries(
    Object.keys(versions).map(id => [id, Object.prototype.hasOwnProperty.call(config, id) ? config[id] : {}])) })
}
function install(bytes: Uint8Array) {
  let binary = ''
  for (let offset = 0; offset < bytes.length; offset += 16384) {
    binary += String.fromCharCode(...bytes.subarray(offset, offset + 16384))
  }
  return invoke('install_plugin', { zipBase64: btoa(binary) })
}
const start = (enabled: boolean) => create(enabled ? fixtures : { [counter]: '0.1.0' })
const save = () => invoke('save_session')
const load = () => invoke('load_session')
const close = () => invoke('close_session')
async function inspect(enabled: string[]) {
  const value = await message(counter, 'value') as { value: number, sample: string | null }
  const summary = enabled.includes(observer)
    ? await message(observer, 'summary') as { changes: { step: string, value: number, seq: string }[], confirmations: string[] }
    : null
  return { ...value, summary }
}
function describe(e: unknown) {
  return e instanceof Error ? e.message : JSON.stringify(e, null, 2)
}

// Debug host only, with a separate file. Exercise the same calls as the controls.
async function smoke() {
  try {
    await start(false)
    const solo = await list()
    await start(true)
    await save()
    await message(counter, 'add', 7)
    const before = await inspect([counter, observer])
    await save()
    await close()
    await load()
    await advance()
    const first = await inspect([counter, observer])
    await advance()
    const second = await inspect([counter, observer])
    const status = await list()
    const passed = solo.session!.enabled.join() === counter && before.value === 7 && before.summary!.changes.length === 0 &&
      first.summary!.changes[0].value === 7 && first.summary!.changes[0].seq === '1' &&
      first.summary!.changes[0].step === '1' && first.summary!.confirmations.length === 0 &&
      second.summary!.confirmations[0] === '2' && status.session!.completed_step === '2'
    await close()
    const packages = await invoke<number[][]>('smoke_packages')
    let wasm: unknown = null
    if (packages.length) {
      for (const bytes of packages) await install(new Uint8Array(bytes))
      const available = (await list()).available
      if (available.some(m => m.id === 'official.scenario.1913')) {
        const ui=available.find(isLayout)
        if(ui)parseLayout(await invoke('read_ui_layout',{id:ui.id,version:ui.version}))
        await create(defaultSelection(), {}, ['official.calendar'])
        const beijing=await queryRegion('Beijing')
        if(!beijing.owner)throw Error('北京开局缺少所属国')
        const rate=beijing.tax===17?18:17
        await setTax(beijing.owner,rate)
        const earth = {package:'official.map.earth', path:'data/earth.polygons'}
        const regions = Object.keys(decodeJson(await readDisplay(earth))).length
        const denied = await readDisplay({package:'official.population', path:'data/rates.json'})
          .then(() => false, () => true)
        await advance()
        await invoke('save_session',{index:2})
        const slots=await invoke<(number|null)[]>('list_saves')
        if(slots.length!==3||!slots[1])throw Error('第二个存档未写入')
        await close()
        await invoke('load_session',{index:2})
        await advance()
        if((await queryRegion('Beijing',beijing.owner)).tax!==rate)throw Error('销售税率恢复失败')
        const time=await queryPanel('official.calendar')
        if(!('Applied' in time)||time.Applied?.ticks!==2||calendarClock(time.Applied).hour!=='12:00')
          throw Error('历法 tick 恢复失败')
        const year = decodeJson(await readDisplay({package:'official.scenario.1913', path:'data/countries.json'})).year
        await invoke('smoke_result', {
          passed: passed && regions === 660 && year === 1913 && denied,
          report: JSON.stringify({regions, year, denied, layout:ui?.id})
        })
        return
      }
      if (available.some(m=>m.id==='load.r00')) {
        const years=await (await import('./scale')).measureScale()
        await invoke('smoke_result',{passed,report:JSON.stringify({years})})
        return
      }
      if(available.some(m=>m.id==='example.observer'&&m.version==='1.1.0')){
        await create({'example.counter':'1.0.0','example.observer':'1.1.0'}, {}, [])
      }else{
        await create({ [counter]: '0.1.0', 'example.counter': '1.0.0', 'example.observer': '1.0.0' })
      }
      await message('example.counter','add',7)
      await save()
      await close()
      await load()
      if (await message('example.observer','summary') !== null) throw Error('过早投递')
      await advance()
      wasm = await message('example.observer','summary')
      if (JSON.stringify(wasm) !== JSON.stringify({seq:'1',step:'1',value:7})) throw Error(describe(wasm))
      await close()
    }
    let inventory: unknown = null
    if (packages.length > 2) {
      const stock = { 'stock.a': '1.0.0', 'stock.b': '1.0.0', 'stock.consumer': '1.0.0' }
      await create(stock, {}, [], {inventory: 'stock.b'})
      await message('stock.b', 'add', 8)
      await message('stock.a', 'add', 3)
      await save()
      await close()
      await load()
      if (await message('stock.consumer','available') !== null) throw Error('库存事件提前投递')
      await advance()
      inventory = await message('stock.consumer','available')
      const active = (await list()).session!
      if (inventory !== 5 || active.bindings.inventory.provider !== 'stock.b' ||
          active.unavailable['stock.consumer'].stats !== 1) throw Error('库存服务恢复失败')
      await close()
    }
    let awards: unknown = null
    if (packages.length > 5) {
      const ids=['world.production','world.warehouse','world.a','world.b','world.c','school.education']
      const versions=Object.fromEntries(ids.map(id=>[id,'1.0.0']))
      const order=[ids[0],ids[1],ids[5]]
      await create({...versions,'school.scholarship':'1.0.0'},{},order)
      await invoke('dispatch',{message:{module_id:ids[0],name:'produce',schema:1,payload:{}}})
      const host=document.createElement('div')
      document.body.appendChild(host)
      const root=createRoot(host)
      const mounted=(await list()).session!.panels
      const initial=await readPanels(mounted,queryPanel)
      let submitted:Promise<unknown>|undefined
      flushSync(()=>root.render(<Decisions panels={mounted} values={initial} busy={false}
        run={async (_label,action)=>{submitted=action()}}/>))
      if(host.querySelectorAll('article').length!==2) throw Error('missing panel')
      host.querySelector<HTMLButtonElement>('form button')!.click()
      if(!submitted) throw Error('missing grant action')
      await submitted
      root.unmount()
      host.remove()
      let denied=false
      try { await panelCall(ids[5],99) } catch(e){denied=e instanceof Error && e.message==='insufficient_budget'}
      if(!denied) throw Error('invalid grant accepted')
      await invoke('step',{count:30})
      await save()
      await close()
      await load()
      await advance()
      const panels=(await list()).session!.panels
      const values=await readPanels(panels,queryPanel)
      const grants=values['school.scholarship'], school=values[ids[5]]
      awards='Applied' in grants ? grants.Applied?.awards : null
      if(awards!==2 || !('Applied' in school) || school.Applied?.budget!==80) throw Error(describe(values))
      await create(versions,{},order)
      if(Object.keys((await list()).session!.panels).join()!==ids[5]) throw Error('stale panel')
      await close()
    }
    await invoke('smoke_result', { passed, report: JSON.stringify({ before, first, second, wasm, inventory, awards }) })
  } catch (e) {
    await invoke('smoke_result', { passed: false, report: describe(e) })
  }
}

const defaultSelection=():Selection=>({
  ...Object.fromEntries(official.map(id=>[id,officialVersion])),
  'official.economy.1913':'0.1.0'
})
function Client() {
  const [page,setPage]=useState<Page>('home')
  function go(next:Page){
    setNotice('')
    setError('')
    setPage(next)
    window.scrollTo(0,0)
  }
  const [info, setInfo] = useState<Summary>()
  const [busy, setBusy] = useState(true)
  const [showMap,setShowMap]=useState(()=>localStorage.getItem('show-map')!=='false')
  function toggleMap(){
    localStorage.setItem('show-map', String(!showMap))
    setShowMap(!showMap)
  }
  const [preferred,setPreferred]=useState(()=>localStorage.getItem('game-ui'))
  const layouts=info?.available.filter(isLayout)??[]
  const ui=layouts.find(m=>uiKey(m)===preferred)??layouts.find(m=>m.id==='official.ui.classic')??layouts[0]
  function chooseUI(key:string){
    localStorage.setItem('game-ui',key)
    setPreferred(key)
  }
  const [selection, select] = useState<Selection>(defaultSelection)
  const [providers, setProviders] = useState('{}')
  const [config, setConfig] = useState('{}')
  const [order, setOrder] = useState<string[]>(['official.calendar'])
  const [envelope, setEnvelope] = useState('{"module_id":"official.world","name":"neighbors","schema":1,"payload":"Beijing"}')
  const [reply, setReply] = useState<unknown>()
  const send = async (op: string) => {
    setReply(undefined)
    const result = await invoke(op,{message:JSON.parse(envelope)})
    setReply(result)
  }
  const [values,setValues]=useState<PanelValues>({})
  const [notice, setNotice] = useState('')
  const [error, setError] = useState('')
  async function refresh() {
    // Publish the next complete set together so the map stays visible between ticks.
    let reports:PanelValues={}
    try {
      const state = await refreshPanels(list, queryPanel, setInfo, next=>{reports=next})
      if (state.smoke) await smoke()
    } finally {
      setValues(reports)
    }
  }
  async function run(label: string, action?: () => Promise<unknown>) {
    setBusy(true)
    setNotice('')
    setError('')
    try {
      if (action) await action()
      setNotice(label)
    } catch (e) {
      setError(describe(e))
    } finally {
      try { await refresh() } catch (e) { setError(describe(e)) }
      setBusy(false)
    }
  }
  useEffect(() => { if(!isTauri()){setBusy(false);return} refresh().catch(e => setError(describe(e))).finally(() => setBusy(false)) }, [])
  const live = info?.session
  const layers=info?.available.filter(m=>live?.versions[m.id]===m.version)
    .flatMap(m=>(m.display??[]).filter(path=>path.endsWith('.layer.json')).map(path=>({package:m.id,path})))??[]
  const world = live?.bindings['official.world']
  const population = live?.bindings['official.population']
  function change(id:string,version:string,updates:boolean){
    const next={...selection}
    if(version) next[id]=version
    else delete next[id]
    select(next)
    const ids=order.filter(key=>key!==id)
    if(version&&updates)ids.push(id)
    setOrder(ids)
  }
  function reset(){
    select(defaultSelection())
    setOrder(['official.calendar'])
    setProviders('{}')
    setConfig('{}')
  }
  function importPackage(file:File){
    return run('已校验并安装',async()=>{
      if(!file.name.toLowerCase().endsWith('.wgss-plugin'))throw Error('请选择 .wgss-plugin 文件')
      if(file.size>2200000)throw Error('插件包超过 2,200,000 字节')
      await install(new Uint8Array(await file.arrayBuffer()))
    })
  }
  function newGame(){
    return run('',async()=>{
      await create(selection,JSON.parse(config),order,JSON.parse(providers))
      go('game')
    })
  }
  if(page!=='game'&&page!=='lab')return <Menu page={page} go={go} busy={busy} notice={notice} error={error}
    info={info} selection={selection} change={change} reset={reset} start={newGame}
    ui={ui} chooseUI={chooseUI} install={importPackage} run={run} map={showMap} toggleMap={toggleMap}/>
  const hasMap=live && !live.fault && world?.version===2 && live.panels[world.provider] &&
    live.versions['official.map.earth'] && live.versions['official.scenario.1913']
  const map=(sea?:string)=>hasMap && showMap && <Suspense fallback={<p>正在载入地图服务…</p>}>
        <Atlas sea={sea} key={JSON.stringify(live.versions)} layers={layers} values={values} worldId={world.provider}
          economyRun={live.versions['official.economy.1913']==='0.1.0'?run:undefined}
          populationId={population?.version===2 ? population.provider : undefined} busy={busy} transfer={(region,owner)=>void run('归属已更新',async()=>{
          const result=await invoke<Record<string, unknown>>('dispatch',{message:{
            module_id:world.provider,name:'transfer',schema:1,payload:{region,owner}
          }})
          if(!('Applied' in result)) throw result
        })}/>
      </Suspense>
  const panels=live && !live.fault && Object.keys(live.panels).length>0 &&
    <Decisions panels={live.panels} values={values} busy={busy} run={run}/>
  const calendar=values[live?.bindings['official.calendar']?.provider??'official.calendar']
  const clock=calendarClock(calendar&&'Applied' in calendar?calendar.Applied:null)
  if(page==='game')return <GameUI key={ui&&uiKey(ui)} ui={ui} busy={busy} stopped={!live||!!live.fault}
    clock={clock} step={live?.completed_step??'0'}
    error={live?.fault?describe(live.fault):error} notice={notice} map={hasMap&&showMap?map:undefined} panels={panels}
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
        if(file)void importPackage(file)
      }}/></label></fieldset>
      {info?.bundleError && <p role="alert">官方插件安装失败 · {info.bundleError}</p>}
      {info && !info.bundleError && !info.smoke && <fieldset disabled={busy}>
        <button onClick={reset}>选用官方插件（7 项）</button>
        <small>1913 年 · 660 州 · 5 个玩法与界面插件、2 个数据包。选用后点击「新建会话」。</small>
      </fieldset>}
      <p>勾选新会话的模块和版本。安装不会替换当前会话。</p>
      {info?.available.filter(m=>!isLayout(m)).map(m => <div className="module" key={m.id+'@'+m.version}>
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
        <button disabled={!live || !!live.fault} onClick={() => run('已保存', save)}>保存</button>
        <button onClick={() => run('已读取', load)}>读取</button>
        <button disabled={!live} onClick={() => run('已关闭', close)}>关闭</button>
      </fieldset>
    </section>
    {hasMap&&<fieldset><label><input type="checkbox" checked={showMap} onChange={toggleMap}/>显示地图</label></fieldset>}
    {map()}
    {panels}
    <section><h2>命令与查询</h2>
      <fieldset disabled={busy || !live || !!live.fault}>
        <button onClick={() => run('已推进一步', advance)}>推进一步</button>
        {live?.enabled.includes('official.calendar') && [3, 30].map(count =>
          <button key={count} onClick={() => run('已推进 ' + count + ' 天', () => invoke('step', { count:count*clock.ticksPerDay }))}>
            推进 {count} 天
          </button>)}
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
