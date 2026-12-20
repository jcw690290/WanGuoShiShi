import {useEffect,useState} from 'react'
import {queryRegion,setTax} from './economy.ts'
import type {PanelValues} from '../panelState.ts'

export type EconomyRun=(label:string,action:()=>Promise<unknown>)=>Promise<void>
const goods=['粮食','布匹','铁矿','钢铁','武器']
type Props={region:string;owner:string|null;country?:string;busy:boolean;run:EconomyRun;values:PanelValues}

export function RegionEconomy({region,owner,country,busy,run,values}:Props){
  const [report,show]=useState<Awaited<ReturnType<typeof queryRegion>>|null>()
  // The host publishes a fresh panel snapshot after commands, steps and loads.
  useEffect(()=>{
    let active=true
    queryRegion(region,owner).then(r=>{if(active)show(r)}).catch(()=>{if(active)show(null)})
    return ()=>{active=false}
  },[region,owner,values])
  if(!report)return <p role="status">{report===null?'无法读取行政州经济数据':'正在读取经济数据…'}</p>
  return <div className="region-economy">
    <strong>行政州产出 · 已结算 {report.months} 月</strong>
    <p>{report.production.map((value,i)=>goods[i]+' '+value.toLocaleString()).join('　')}</p>
    {owner&&<>
      <strong>{country} · 国库 {report.treasury.toLocaleString()}</strong>
      <p>粮食库存 {report.grain.toLocaleString()}　缺口 {report.food_gap.toLocaleString()}</p>
      <form key={report.tax} onSubmit={e=>{
        e.preventDefault()
        const rate=Number(new FormData(e.currentTarget).get('tax'))
        void run('全国销售税率已更新',()=>setTax(owner,rate))
      }}>
        <label>全国销售税 <input type="number" name="tax" required min="0" max="50" step="1"
          defaultValue={report.tax} disabled={busy}/> %</label>
        <button disabled={busy}>调整税率</button>
      </form>
    </>}
  </div>
}
