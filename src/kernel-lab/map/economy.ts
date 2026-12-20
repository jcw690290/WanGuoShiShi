import {invoke} from '@tauri-apps/api/core'

const module_id='official.economy.1913'
type Region={
  region:string; owner:string|null; workers:number; residents:number
  production:number[]; months:number; treasury:number; tax:number; grain:number; food_gap:number
}
export function readRegion(value:unknown,region:string,owner?:string|null):Region {
  const r=value as Region
  if(!r||r.region!==region||(owner!==undefined&&r.owner!==owner)||(r.owner!==null&&typeof r.owner!=='string')||
    !Array.isArray(r.production)||r.production.length!==5||
    ![r.workers,r.residents,r.months,r.treasury,r.tax,r.grain,r.food_gap,...r.production].every(Number.isSafeInteger)||
    r.tax<0||r.tax>50)throw Error('经济数据与当前行政州不匹配')
  return r
}
export async function queryRegion(region:string,owner?:string|null){
  const result=await invoke<Record<string,unknown>>('query',{message:{module_id,name:'region',schema:1,payload:{region}}})
  if(!('Applied' in result))throw result
  return readRegion(result.Applied,region,owner)
}
export async function setTax(country:string,rate:number){
  if(!Number.isInteger(rate)||rate<0||rate>50)throw Error('销售税率应为 0 至 50 的整数')
  const result=await invoke<Record<string,unknown>>('dispatch',{message:{module_id,name:'tax',schema:1,payload:{country,rate}}})
  if(!('Applied' in result))throw result
}
