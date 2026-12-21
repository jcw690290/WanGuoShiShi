import {useEffect, useState} from 'react'
import {invoke, isTauri} from '@tauri-apps/api/core'
import {isLayout,isPresentation,uiKey,type ModuleInfo} from './layout'
import {groupPlugins} from './pluginTags'
import {Landscape} from './Landscape'
import {describe,type Summary} from './bridge'
import {checkSelection,sessionArgs,type CatalogItem,type Preset,type Selection} from './collections'

const icons={
  start:'M3 20V4m0 1c6-5 11 5 18 0v11c-7 5-12-5-18 0',
  plugins:'M3 4h6a3 3 0 1 1 6 0h6v6a3 3 0 1 0 0 6v5h-6a3 3 0 1 0-6 0H3v-5a3 3 0 1 0 0-6Z',
  settings:'M4 6h4m4 0h8M4 12h10m4 0h2M4 18h2m4 0h10M8 4h4v4H8zm6 6h4v4h-4zm-8 6h4v4H6z',
  saves:'M3 4h18v4H3zM5 8v12h14V8m-9 5h4',
  exit:'M11 3H4v18h7m-1-9h11m-5-5 5 5-5 5',
  resume:'M6 3v18l14-9z'
}
function Icon({id}:{id:keyof typeof icons}){
  return <svg viewBox="0 0 24 24" width="21" height="21" fill="none" stroke="currentColor" strokeWidth="1.6" strokeLinejoin="round" strokeLinecap="round" aria-hidden><path d={icons[id]}/></svg>
}
const titles={start:'新游戏',plugins:'插件',settings:'设置',saves:'存档',save:'保存游戏',exit:'退出游戏'}
export type Page='home'|'game'|'lab'|keyof typeof titles
type Props={
  page:Exclude<Page,'game'|'lab'>; go:(page:Page)=>void; busy:boolean; error:string; notice:string
  info?:Summary; selection:Selection; change:(id:string,version:string,updates:boolean)=>void
  reset:()=>void; start:()=>Promise<void>; install:(files:File[])=>Promise<void>
  presets:Preset[]; presetKey:string; apply:(p?:Preset)=>void; presetWarnings:string[]
  order:string[]; providers:string; setProviders:(s:string)=>void; config:string
  presentations:CatalogItem[]; toggleView:(m:CatalogItem,on:boolean)=>void
  ui?:ModuleInfo; chooseUI:(key:string)=>void
  map:boolean; toggleMap:()=>void
  run:(label:string,action:()=>Promise<unknown>)=>Promise<void>
}

export function Menu({page,go,busy,error,notice,info,selection,change,reset,start,install,map,toggleMap,run,ui,chooseUI,
  presets,presetKey,apply,presetWarnings,order,providers,setProviders,config,presentations,toggleView}:Props){
  const [category,setCategory]=useState('')
  const available=info?.available??[]
  const groups=groupPlugins(available)
  const [removing,setRemoving]=useState('')
  const [validation,setValidation]=useState({key:'',message:''})
  const current=presets.find(p=>p.key===presetKey)
  const count=Object.keys(selection).length
  const standalone=!isTauri()
  let choices:Selection={}
  let request=''
  try{
    choices=JSON.parse(providers)
    if(!choices||typeof choices!=='object'||Array.isArray(choices))throw Error()
    request=JSON.stringify(sessionArgs(selection,JSON.parse(config),order,choices,true))
  }catch{choices={}}
  const {problems,alternatives}=checkSelection(available,selection,order,choices)
  if(!request)problems.push('请在开发者工具修正配置，或重新选择游戏组合')
  if(!ui)problems.push('请先安装游戏界面插件')
  const validate=page==='start'&&!standalone&&!problems.length
  useEffect(()=>{
    if(!validate)return
    let active=true
    const timer=setTimeout(()=>{
      invoke('validate_session',JSON.parse(request)).then(
        ()=>{if(active)setValidation({key:request,message:''})},
        e=>{if(active)setValidation({key:request,message:describe(e)})})
    },150)
    return ()=>{active=false;clearTimeout(timer)}
  },[validate,request,info])
  const pending=validate&&request!==validation.key
  if(validate&&!pending&&validation.message)problems.push(validation.message)
  function pick(key:string,value:string){
    const next={...choices}
    if(value)next[key]=value
    else delete next[key]
    setProviders(JSON.stringify(next))
  }
  const picker=<label className="preset-selector">游戏组合
    <select value={current?.key??''} onChange={e=>apply(presets.find(p=>p.key===e.target.value))}>
      <option value="">自定义组合</option>
      {presets.map(p=><option key={p.key} value={p.key}>{p.name} · {p.key.split('@')[1]}</option>)}
    </select>
  </label>
  const warnings=[...(info?.warnings??[]),...presetWarnings]
  if(current){
    const has=(ref:{id:string;version:string})=>available.some(m=>uiKey(m)===uiKey(ref))
    if(!has(current.ui))warnings.push('缺少推荐界面 '+uiKey(current.ui)+'，可另选已安装界面')
    if(map)for(const ref of current.presentations)if(!has(ref))
      warnings.push('缺少展示插件 '+uiKey(ref)+'，可安装或使用备用视图')
  }
  function remove(m:CatalogItem){
    void run('已卸载 '+(m.name??m.id),async()=>{
      await invoke('remove_plugin',{id:m.id,version:m.version})
      if(selection[m.id]===m.version)change(m.id,'',m.updates)
      setRemoving('')
    })
  }
  const [slots,setSlots]=useState<(number|null)[]>([])
  const [warning,setWarning]=useState('')
  const [confirm,setConfirm]=useState<number>()
  const [closing,setClosing]=useState(false)
  const [large,setLarge]=useState(()=>localStorage.getItem('menu-large')==='true')
  const live=!!info?.session
  const back=()=>go(page==='save'?'game':'home')
  useEffect(()=>{
    setConfirm(undefined)
    setClosing(false)
    setWarning('')
    setSlots([])
    setCategory('')
    setRemoving('')
    if((page==='save'||page==='saves')&&isTauri()){
      let active=true
      invoke<(number|null)[]>('list_saves').then(v=>{if(active)setSlots(v)})
        .catch(()=>{if(active)setWarning('无法读取存档目录')})
      return ()=>{active=false}
    }
  },[page])
  useEffect(()=>{
    function escape(e:KeyboardEvent){
      if(e.key==='Escape'&&!busy){
        if(confirm!==undefined)setConfirm(undefined)
        else if(page!=='home')back()
        else if(live)go('game')
      }
    }
    window.addEventListener('keydown',escape)
    return ()=>window.removeEventListener('keydown',escape)
  })
  function choose(index:number){
    const saving=page==='save'
    if((saving?slots[index]!==null:live)&&confirm!==index){setConfirm(index);return}
    void run(saving?'已保存至存档 '+(index+1):'已读取存档',async()=>{
      await invoke(saving?'save_session':'load_session',{index:index+1})
      go('game')
    })
  }
  return <main className={'menu'+(large?' large':'')+(page==='plugins'?' plugin-page':'')}>
    <Landscape/>
    <div className="frame" aria-hidden><i/><i/><i/><i/></div>
    {page==='home'?<>
      <div className="brand">
        <h1>万国史诗</h1><div lang="en">Epic of the World</div>
        <svg className="crown-divider" viewBox="0 0 420 32" aria-hidden fill="currentColor">
          <path d="M0 17l178-1 5-3 5 4-5 4-5-3zM420 17l-178-1-5-3-5 4 5 4 5-3z"/>
          <path d="M195 10l9 6 6-12 6 12 9-6-4 15h-22zm5 17h20v2h-20z"/>
          <path d="M210 13l3 6-3 4-3-4z" fill="#7a532a"/>
          <circle cx="210" cy="3" r="2"/><circle cx="194" cy="9" r="1.6"/><circle cx="226" cy="9" r="1.6"/>
        </svg>
      </div>
      <nav aria-label="主菜单">
        {live&&<button onClick={()=>go('game')}><Icon id="resume"/>返回游戏</button>}
        {(['start','plugins','settings','saves'] as const).map(key=>
          <button key={key} onClick={()=>go(key)}><Icon id={key}/>{titles[key]}</button>)}
      </nav>
      <footer><span>v0.1.0</span>{!standalone&&<button onClick={()=>go('exit')}><Icon id="exit"/>退出游戏</button>}</footer>
    </>:<div className="parchment">
      <header><button disabled={busy} onClick={back}>‹ 返回</button><h1>{titles[page]}</h1></header>
      <fieldset disabled={busy} key={page}>
        {page==='start'&&<>
          {picker}
          {current&&<p className="summary">{current.description}</p>}
          <label className="preset-selector">游戏界面
            <select value={ui?uiKey(ui):''} onChange={e=>chooseUI(e.target.value)}>
              {!ui&&<option value="">未安装</option>}
              {available.filter(isLayout).map(m=><option key={uiKey(m)} value={uiKey(m)}>{m.name??m.id} · {m.version}</option>)}
            </select>
          </label>
          <button className="row" onClick={()=>go('plugins')}>已选 {count} 个模拟与数据插件 <span>调整 ›</span></button>
          {alternatives.map(({service,options})=><label className="preset-selector" key={service}>{service}
            <select value={choices[service]??''} onChange={e=>pick(service,e.target.value)}>
              <option value="">选择服务提供者</option>
              {options.map(m=><option key={m.id} value={m.id}>{m.name??m.id} · {m.services?.provides?.[service]}</option>)}
            </select>
          </label>)}
          {Object.keys(choices).length>0&&<button onClick={()=>setProviders('{}')}>清除指定的服务提供者</button>}
          {problems.length>0&&<div role="alert">{problems.map(x=><p key={x}>{x}</p>)}</div>}
          {live&&<p role="alert">开始新游戏会替换当前进度，请先保存。</p>}
          <button className="primary" disabled={!ui||!count||!!problems.length||standalone||pending} onClick={start}>
            {pending?'正在检查组合…':live?'替换当前游戏并开始':'开始游戏'}
          </button>
        </>}
        {page==='plugins'&&<>
          <div className="plugin-tools">
            {picker}
            <div className="actions">
              <select aria-label="插件分类" value={category} onChange={e=>setCategory(e.target.value)}>
                <option value="">全部分类（{available.length}）</option>
                {groups.map(([tag,items])=><option key={tag} value={tag}>{tag}（{items.length}）</option>)}
              </select>
              <button disabled={!presets.length} onClick={reset}>默认组合</button>
              <button disabled={standalone} onClick={()=>run('已恢复随附插件',()=>invoke('restore_bundled'))}>恢复随附包</button>
              <label>导入插件<input multiple disabled={standalone} type="file" accept=".wgss-plugin" onChange={e=>{
                const files=Array.from(e.target.files??[]);e.target.value='';if(files.length)void install(files).then(()=>setCategory(''))
              }}/></label>
            </div>
          </div>
          <div key={category} className="plugin-list" role="region" tabIndex={0} aria-label="插件列表">
            {groups.filter(([tag])=>!category||tag===category).map(([tag,items])=>
              <div className="plugin-group" key={tag}>
                <h2>{tag}<small>{items.length}</small></h2>
                {items.map(m=>{
                  const key=uiKey(m),layout=isLayout(m),view=isPresentation(m),collection=m.role==='collection'
                  const preset=presets.find(p=>p.key===key)
                  const selected=layout?!!ui&&uiKey(ui)===key:view?presentations.some(p=>uiKey(p)===key):
                    collection?presetKey===key:selection[m.id]===m.version
                  const active=info?.session?.versions[m.id]===m.version
                  return <div key={key} className="package">
                    <label className="row">
                      <input type={layout||collection?'radio':'checkbox'} name={layout?'game-ui':collection?'preset':undefined}
                        disabled={collection&&!preset} checked={selected}
                        onChange={e=>layout?chooseUI(key):view?toggleView(m,e.target.checked):collection?apply(preset):
                          change(m.id,e.target.checked?m.version:'',m.updates)}/>
                      <span>{m.name??m.id}<small>{m.id} · {m.version}</small></span>
                      <em>{active?'本局':layout?'游戏界面':view?'展示':collection?'组合':m.role==='mode'?'模式':
                        ({mixed:'混合',data:'数据',code:'代码'} as Record<string,string>)[m.identity?.kind??'code']}</em>
                    </label>
                    {m.identity&&<button className="uninstall" disabled={active} aria-label={'卸载 '+key}
                      title={active?'请先关闭当前会话':'卸载插件'} onClick={()=>setRemoving(removing===key?'':key)}>卸载</button>}
                    {removing===key&&<div className="confirm-remove">
                      <span>依赖此版本的存档将需要重新安装原包。</span>
                      <button onClick={()=>remove(m)}>确认卸载</button>
                      <button onClick={()=>setRemoving('')}>取消</button>
                    </div>}
                  </div>
                })}
              </div>)}
            {!groups.length&&!busy&&<p>暂无已安装插件，可一次导入多个安装包。</p>}
          </div>
          <div className="plugin-bottom">
            <span>已选 {count} 项 · 下次开局生效</span>
            <button className="primary" disabled={standalone} onClick={()=>go('start')}>检查组合并开局</button>
          </div>
        </>}
        {page==='settings'&&<>
          <label className="row"><input type="checkbox" checked={large} onChange={()=>{localStorage.setItem('menu-large',String(!large));setLarge(!large)}}/>放大菜单文字</label>
          <label className="row"><input type="checkbox" checked={map} onChange={toggleMap}/>启用展示插件</label>
          <button className="row" disabled={standalone} onClick={()=>go('lab')}>开发者工具 <span>Kernel Lab ›</span></button>
          {live&&<button className="row" onClick={()=>setClosing(!closing)}>{closing?'取消关闭':'关闭当前游戏'}</button>}
          {live&&closing&&<button className="primary" onClick={()=>run('当前游戏已关闭',()=>invoke('close_session'))}>确认关闭并放弃未保存的进度</button>}
        </>}
        {(page==='saves'||page==='save')&&<>
          {slots.map((date,i)=><button className="row" key={i} disabled={confirm!==undefined||(page==='saves'&&date===null)} onClick={()=>choose(i)}>
            存档 {i+1}<span>{date===null?'空存档':new Date(date).toLocaleString('zh-CN')}</span>
          </button>)}
          {confirm!==undefined&&<><p role="alert">{page==='save'?'将覆盖已有存档。':'将替换当前游戏，未保存的进度会丢失。'}</p>
            <button className="primary" onClick={()=>choose(confirm)}>确认{page==='save'?'覆盖':'读取'}存档 {confirm+1}</button>
            <button onClick={()=>setConfirm(undefined)}>取消</button></>}
        </>}
        {page==='exit'&&<><p>{live?'未保存的游戏进度会丢失。':'确定退出万国史诗？'}</p>
          <button className="primary" onClick={()=>invoke('exit_game')}>确认退出</button></>}
      </fieldset>
      {standalone&&page!=='settings'&&<p>请在桌面或手机客户端中使用此功能。</p>}
      {busy?<p role="status">处理中…</p>:notice&&<p role="status">{notice}</p>}
      {(error||warning||info?.bundleError||warnings.length>0)&&<p role="alert">{error||warning||info?.bundleError||warnings.join('，')}</p>}
    </div>}
  </main>
}
