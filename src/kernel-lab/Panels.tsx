import type { DistrictPanel } from './map/districtPanel.ts'
import type { PanelResult, PanelValues } from './panelState'
import { useState } from 'react'
import { invoke } from '@tauri-apps/api/core'

type Text = { zh: string; en: string }
type Panel = {
  query?:string
  slot: 'decision'
  district?: DistrictPanel
  title: Text
  metrics: Record<string, Text>
  action?: { label: Text; field: Text; success: Text; errors: Record<string,Text> } | null
}
export type Panels = Record<string, Panel>
export const queryPanel = (id: string) => invoke<PanelResult>('panel_call', { id })
export async function panelCall(id:string, amount:number) {
  const result = await invoke<PanelResult>('panel_call',{id, amount})
  if ('Applied' in result) return result.Applied
  throw Error('Rejected' in result ? result.Rejected.reason : result.Fault.reason)
}
type Props = {
  panels: Panels
  values: PanelValues
  busy: boolean
  run: (label:string,action:()=>Promise<unknown>)=>Promise<void>
}
export function Decisions({panels,values,busy,run}:Props) {
  const [lang,setLang]=useState<'zh'|'en'>('zh')
  return <section className="decisions">
    <header><h2>{lang==='zh'?'本局决策':'Decisions'}</h2>
      <button type="button" onClick={()=>setLang(lang==='zh'?'en':'zh')}>{lang==='zh'?'English':'中文'}</button>
    </header>
    <div className="grid">{Object.entries(panels).map(([id,p])=>{
      const action=p.action
      const result=values[id]
      return <article key={id} data-panel={id}>
        <small>{id}</small><h3>{p.title[lang]}</h3>
        {result && 'Rejected' in result && <p role="status">
          {lang==='zh'?'查询被拒绝':'Query rejected'} · {result.Rejected.reason}
        </p>}
        <dl>{Object.entries(p.metrics).map(([key,label])=>{
          const v=result && 'Applied' in result ? result.Applied?.[key] : undefined
          return <div key={key}><dt>{label[lang]}</dt><dd>{typeof v==='number'?v.toLocaleString(lang):'—'}</dd></div>
        })}</dl>
        {action && <form onSubmit={e=>{
          e.preventDefault()
          const amount=Number(new FormData(e.currentTarget).get('amount'))
          void run(action.success[lang],async()=>{
            try {await panelCall(id,amount)}
            catch(e) {
              if (e instanceof Error && Object.prototype.hasOwnProperty.call(action.errors, e.message)) throw Error(action.errors[e.message][lang])
              throw e
            }
          })
        }}>
          <label>{action.field[lang]} <input required type="number" name="amount" min="1" max="4294967295" defaultValue="20" disabled={busy}/></label>
          <button disabled={busy}>{action.label[lang]}</button>
        </form>}
      </article>
    })}</div>
  </section>
}
