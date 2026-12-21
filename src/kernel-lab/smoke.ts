// Loaded only on request by the test host. All fixtures are installed via IPC.
import {GameUI} from './GameUI'
import {createElement} from 'react'
import {flushSync} from 'react-dom'
import {createRoot} from 'react-dom/client'
import {invoke} from '@tauri-apps/api/core'
import {readDisplay,decodeJson} from './resources'
import {Decisions, panelCall, queryPanel} from './Panels'
import {readPanels,refreshPanels,type PanelValues} from './panelState'
import {parseCollection,sessionArgs,type CatalogItem} from './collections'
import {calendarClock} from './clock'
import {isLayout,parseLayout,uiKey} from './layout'
import {list,create,install,advance,save,load,close,describe} from './bridge'

const counter = 'fixture.counter'
const observer = 'fixture.observer'
async function message(module_id: string, name: string, amount?: number) {
  const payload = amount === undefined ? {} : { amount }
  const result = await invoke<Record<string, unknown>>(name === 'add' ? 'dispatch' : 'query',
    { message: { module_id, name, schema: 1, payload } })
  if (!('Applied' in result)) throw result
  return result.Applied
}
const official = ['map.earth','scenario.1913','calendar', 'world', 'ai', 'population', 'ui'].map(key => 'official.' + key)
const fixtures = { [counter]: '0.1.0', [observer]: '0.1.0' }
const defaultSelection=()=>Object.fromEntries(official.map(id=>[id,'3.1.0']))
const start=(enabled:boolean)=>create(enabled?fixtures:{[counter]:'0.1.0'},{},[counter])
async function inspect(enabled: string[]) {
  const value = await message(counter, 'value') as { value: number, sample: string | null }
  const summary = enabled.includes(observer)
    ? await message(observer, 'summary') as { changes: { step: string, value: number, seq: string }[], confirmations: string[] }
    : null
  return { ...value, summary }
}
async function waitFor(host:HTMLElement,key:string,matches:()=>boolean){
  for(let tries=0;tries<400;tries++){
    if(matches())return
    await new Promise(resolve=>setTimeout(resolve,25))
  }
  throw Error('界面超时 '+key+' '+host.textContent?.slice(0,160))
}

// The relocated SDK kit is installed in a separate process with no bundled games.
async function council(available:CatalogItem[],preset:CatalogItem){
  const c=parseCollection(await invoke('read_definition',{id:preset.id,version:preset.version,path:'data/collection.json'}))
  const ui=available.find(m=>uiKey(m)===uiKey(c.ui))
  if(!ui||available.filter(isLayout).length!==1)throw Error('需要独立示例界面')
  const args=sessionArgs(c.versions,c.config,c.updateOrder,c.providers,true)
  await invoke('validate_session',args)
  await invoke('create_session',args)
  const noop=()=>{}
  for(let signed=0;signed<=2;signed++){
    let values:PanelValues={}
    const {session}=await refreshPanels(list,queryPanel,noop,v=>{values=v},id=>invoke('ui_report',{id}))
    const id=session?.mode
    if(!session||!id||session.panels[id]||!session.reports?.includes(id))throw Error('未公开独立模式报告')
    const host=document.createElement('div')
    document.body.appendChild(host)
    const root=createRoot(host)
    let action:Promise<unknown>|undefined
    try{
      root.render(createElement(GameUI,{ui,available,presentations:[],session,values,
        showMap:false,step:session.completed_step,busy:false,stopped:false,
        run:async(_label,fn)=>{action=fn();await action},advance:async()=>{},
        error:'',notice:'',home:noop,save:noop,plugins:noop}))
      await waitFor(host,uiKey(ui),()=>host.querySelectorAll('tbody tr').length===2)
      const sign=Array.from(host.querySelectorAll('button')).find(b=>b.textContent==='邀请签署')
      if(signed===2){
        if(sign||!host.textContent?.includes('协约生效'))throw Error('签署终局未显示')
      }else{
        sign?.click()
        if(!action)throw Error('签署按钮没有提交命令')
        await action
        const result=await invoke<{Applied?:{signed:number}}>('ui_report',{id})
        if(result.Applied?.signed!==signed+1)throw Error('签署进度错误')
        await save()
        await close()
        await load()
      }
    }finally{root.unmount();host.remove()}
  }
  await close()
}

// Debug host only, with a separate file. Exercise the same calls as the controls.
export async function smoke() {
  try {
    await start(false)
    const solo = await list()
    await start(true)
    await save()
    await invoke('select_lab',{lab:true})
    if((await list()).session)throw Error('实验局读取了正式会话')
    await invoke('load_session',{importLegacy:true})
    await message(counter, 'add', 1)
    await save()
    await close()
    await invoke('select_lab',{lab:false})
    if((await inspect([counter,observer])).value!==0)throw Error('实验局改写了正式局')
    await load()
    if((await inspect([counter,observer])).value!==0)throw Error('实验局覆盖了存档')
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
      const presets=available.filter(m=>m.role==='collection')
      if(presets.length===1&&presets[0].id==='sample.collection.council'){
        await council(available,presets[0])
        await invoke('smoke_result',{passed,report:JSON.stringify({council:true})})
        return
      }
      if(presets.length){
        let uiCounter=0, runs=0
        const digest=async()=>(await invoke<{digest:string}>('bench_status')).digest
        for(const {id,version} of presets){
          const c=parseCollection(await invoke('read_definition',{id,version,path:'data/collection.json'}))
          const args=sessionArgs(c.versions,c.config,c.updateOrder,c.providers,true)
          await invoke('validate_session',args)
          await invoke('create_session',args)
          await advance()
          await save()
          const initial=await digest()
          await advance()
          const expected=await digest()
          await close()
          const layouts=[uiKey(c.ui)]
          if(c.versions['official.map.earth'])layouts.push(c.versions['official.mode.leader']?
            'official.ui.classic@2.0.0':'test.ui.plain@1.0.0')
          const presentations=available.filter(m=>c.presentations.some(ref=>uiKey(m)===uiKey(ref)))
          if(presentations.length!==c.presentations.length)throw Error('缺少展示包 '+id)
          for(const key of layouts){
            await load()
            const restored=(await list()).session
            const mode=available.find(m=>m.role==='mode'&&c.versions[m.id]===m.version)
            if(!mode||restored?.mode!==mode.id||restored.completed_step!=='1'||await digest()!==initial)
              throw Error('组合存档恢复失败 '+id)
            const ui=available.find(m=>uiKey(m)===key)
            if(!ui)throw Error('缺少界面 '+key)
            const plain=ui.id==='test.ui.plain'
            const host=document.createElement('div')
            document.body.appendChild(host)
            const root=createRoot(host)
            const noop=()=>{}
            let action:Promise<unknown>|undefined
            try{
              const values=await readPanels(restored.panels,queryPanel)
              root.render(createElement(GameUI,{ui,available,presentations,session:restored,
                values,showMap:!plain,step:restored.completed_step,busy:false,stopped:false,
                run:async(_label,fn)=>{await fn()},advance:async count=>{
                  action=invoke('step',{count})
                  await action
                },error:'',notice:'',home:noop,save:noop,plugins:noop}))
              const button=(label:string)=>Array.from(host.querySelectorAll('button')).find(b=>b.textContent===label)
              if(plain){
                await waitFor(host,key,()=>!!button('本地计数 +1'))
                button('本地计数 +1')!.click()
                await waitFor(host,key,()=>host.querySelector('.view-card .view-text')?.textContent?.endsWith('1')===true)
                uiCounter++
              }else{
                await waitFor(host,key,()=>!!host.querySelector('.advance'))
                button('地图')?.click()
                await waitFor(host,key,()=>!!host.querySelector('.atlas>select'))
              }
              if(await digest()!==initial)throw Error('切换界面改变了模拟 '+key)
              const step=plain?button('下一步'):host.querySelector<HTMLButtonElement>('.advance')
              step?.click()
              if(!action)throw Error('未通过界面推进 '+key)
              await action
              if(await digest()!==expected)throw Error('界面回放不一致 '+key)
              runs++
            }finally{root.unmount();host.remove()}
            await close()
          }
        }
        await invoke('smoke_result',{passed:passed&&uiCounter===1&&runs===6,
          report:JSON.stringify({compositions:presets.length,uiCounter,runs})})
        return
      }
      if (available.some(m => m.id === 'official.scenario.1913')) {
        const ui=available.find(isLayout)
        if(ui)parseLayout(await invoke('read_ui_layout',{id:ui.id,version:ui.version}))
        await create(defaultSelection(), {}, ['official.calendar'])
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
        await create({ [counter]: '0.1.0', 'example.counter': '1.0.0', 'example.observer': '1.0.0' }, {}, [counter])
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
      flushSync(()=>root.render(createElement(Decisions,{panels:mounted,values:initial,busy:false,
        run:async (_label,action)=>{submitted=action()}})))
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
