import {useEffect, useState} from 'react'
import {invoke, isTauri} from '@tauri-apps/api/core'
import {isLayout,uiKey,type ModuleInfo} from './layout'
import {groupPlugins} from './pluginTags'
import {Landscape} from './Landscape'
import type {Summary,Selection} from './main'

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
  reset:()=>void; start:()=>Promise<void>; install:(file:File)=>Promise<void>
  ui?:ModuleInfo; chooseUI:(key:string)=>void
  map:boolean; toggleMap:()=>void
  run:(label:string,action:()=>Promise<unknown>)=>Promise<void>
}

export function Menu({page,go,busy,error,notice,info,selection,change,reset,start,install,map,toggleMap,run,ui,chooseUI}:Props){
  const [category,setCategory]=useState('')
  const groups=groupPlugins(info?.available??[])
  const [slots,setSlots]=useState<(number|null)[]>([])
  const [warning,setWarning]=useState('')
  const [confirm,setConfirm]=useState<number>()
  const [large,setLarge]=useState(()=>localStorage.getItem('menu-large')==='true')
  const live=!!info?.session
  const back=()=>go(page==='save'?'game':'home')
  useEffect(()=>{
    setConfirm(undefined)
    setWarning('')
    setSlots([])
    setCategory('')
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
  const count=Object.keys(selection).length
  const missing=info?.available.filter(m=>selection[m.id]===m.version).flatMap(m=>
    (m.requires??[]).filter(([id,v])=>selection[id]!==v).map(([id,v])=>(m.name??m.id)+' 需要 '+id+' '+v))??[]
  const standalone=!isTauri()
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
          {selection['official.scenario.1913']?<><h2>1913 年</h2><p>47 个国家　·　660 个行政州</p></>:<h2>自定义开局</h2>}
          <p>{ui?'游戏界面 · '+(ui.name??ui.id):'请先导入游戏界面插件'}</p>
          <button className="row" onClick={()=>go('plugins')}>已选 {count} 个插件 <span>调整 ›</span></button>
          {missing.length>0&&<p role="alert">{missing.join('，')}</p>}
          {live&&<p role="alert">开始新游戏会替换当前进度，请先保存。</p>}
          <button className="primary" disabled={!ui||!count||!!missing.length||standalone} onClick={start}>{live?'替换当前游戏并开始':'开始游戏'}</button>
        </>}
        {page==='plugins'&&<>
          <div className="actions">
            <select aria-label="插件分类" value={category} onChange={e=>setCategory(e.target.value)}>
              <option value="">全部分类（{info?.available.length??0}）</option>
              {groups.map(([tag,items])=><option key={tag} value={tag}>{tag}（{items.length}）</option>)}
            </select>
            <button onClick={reset}>恢复官方组合</button>
            <label>导入插件<input disabled={standalone} type="file" accept=".wgss-plugin" onChange={e=>{
              const file=e.target.files?.[0];e.target.value='';if(file)void install(file).then(()=>setCategory(''))
            }}/></label>
          </div>
          <div key={category} className="plugin-list" role="region" tabIndex={0} aria-label="插件列表">
            {groups.filter(([tag])=>!category||tag===category).map(([tag,items])=>
              <div className="plugin-group" key={tag}>
                <h2>{tag}<small>{items.length}</small></h2>
                {items.map(m=>{
                  const layout=isLayout(m)
                  const selected=layout?!!ui&&uiKey(ui)===uiKey(m):selection[m.id]===m.version
                  return <label key={uiKey(m)} className="row">
                    <input type={layout?'radio':'checkbox'} name={layout?'game-ui':undefined}
                      checked={selected} onChange={e=>layout?chooseUI(uiKey(m)):change(m.id,e.target.checked?m.version:'',m.updates)}/>
                    <span>{m.name??m.id}<small>{m.id} · {m.version}</small></span>
                    <em>{layout?'游戏界面':({mixed:'混合',data:'数据',code:'代码'} as Record<string,string>)[m.identity?.kind??'code']}</em>
                  </label>
                })}
              </div>)}
            {!groups.length&&!busy&&<p>暂无已安装插件</p>}
          </div>
          <div className="plugin-bottom">
            <span>已选 {count} 项 · 下次新游戏生效</span>
            <button className="primary" disabled={standalone} onClick={()=>go('start')}>前往新游戏</button>
          </div>
        </>}
        {page==='settings'&&<>
          <label className="row"><input type="checkbox" checked={large} onChange={()=>{localStorage.setItem('menu-large',String(!large));setLarge(!large)}}/>放大菜单文字</label>
          <label className="row"><input type="checkbox" checked={map} onChange={toggleMap}/>显示游戏地图</label>
          <button className="row" disabled={standalone} onClick={()=>go('lab')}>开发者工具 <span>Kernel Lab ›</span></button>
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
      {(error||warning||info?.bundleError)&&<p role="alert">{error||warning||info?.bundleError}</p>}
    </div>}
  </main>
}
