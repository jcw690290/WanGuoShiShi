import {useEffect, useState} from 'react'
import {invoke} from '@tauri-apps/api/core'
import type {Panels} from '../Panels'
import type {PanelResult, PanelValues} from '../panelState'
import {districtCommand, districtReport, metricValue, type DistrictPanel} from './districtPanel.ts'

export type DistrictRun = (label: string, action: () => Promise<unknown>) => Promise<void>
type Props = {
  region: string; owner: string | null; country?: string
  values: PanelValues; busy: boolean; run: DistrictRun
}

export function DistrictPanels({panels, ...props}: Props & {panels: Panels}) {
  return <>{Object.entries(panels).map(([id, panel]) => panel.district &&
    <Contribution key={id} id={id} spec={panel.district} {...props}/>)}</>
}

function Contribution({id, spec, region, owner, country, values, busy, run}: Props & {id: string; spec: DistrictPanel}) {
  const [data, setData] = useState<Record<string, unknown> | null>()
  const [lang, setLang] = useState<'zh' | 'en'>('zh')
  useEffect(() => {
    let active = true
    const message = {module_id: id, name: spec.query, schema: 1, payload: {region}}
    invoke<PanelResult>('query', {message}).then(result => {
      if (active) setData('Applied' in result ? districtReport(result.Applied, region, owner) : null)
    }).catch(() => { if (active) setData(null) })
    return () => { active = false }
  }, [id, spec.query, region, owner, values])
  if (!data) return <p role="status">{spec.title[lang]} · {data === null ? '暂无匹配数据' : '读取中…'}</p>

  const action = spec.action
  const current = action && data[action.value]
  const showOwner = owner !== null && data.owner === owner
  return <section className="district-panel" data-panel={id}>
    <strong>{spec.title[lang]}</strong>{' '}
    <button type="button" onClick={() => setLang(lang === 'zh' ? 'en' : 'zh')}>{lang === 'zh' ? 'EN' : '中文'}</button>
    <p>{spec.metrics.filter(m => !m.owner_only).map((m, i) =>
      <span key={i}>{m.label[lang]} {metricValue(data, m)?.toLocaleString(lang) ?? '—'}　</span>)}</p>
    {showOwner && spec.metrics.some(m => m.owner_only) && <>
      <strong>{country ?? owner}</strong>
      <p>{spec.metrics.filter(m => m.owner_only).map((m, i) =>
        <span key={i}>{m.label[lang]} {metricValue(data, m)?.toLocaleString(lang) ?? '—'}　</span>)}</p>
    </>}
    {action && (action.scope === 'region' || showOwner) && typeof current === 'number' &&
      Number.isSafeInteger(current) && current >= action.min && current <= action.max &&
      <form key={current} onSubmit={e => {
        e.preventDefault()
        const value = Number(new FormData(e.currentTarget).get('value'))
        void run(action.success[lang], async () => {
          const message = districtCommand(id, action, region, owner, value)
          const result = await invoke<PanelResult>('dispatch', {message})
          if (!('Applied' in result)) throw Error('Rejected' in result ? result.Rejected.reason : result.Fault.reason)
        })
      }}>
        <label>{action.field[lang]} <input required type="number" name="value" min={action.min} max={action.max}
          step="1" defaultValue={current} disabled={busy}/></label>
        <button disabled={busy}>{action.label[lang]}</button>
      </form>}
  </section>
}
