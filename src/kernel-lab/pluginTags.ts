// The display category never grants capabilities or affects session selection.
const categories = new Map([
  ['mode','模式'], ['scenario','剧本'], ['world','世界'], ['map','地图'],
  ['calendar','历法'], ['population','人口'], ['economy','经济'], ['military','军事'],
  ['diplomacy','外交'], ['ai','AI'], ['ui','界面'], ['other','其他'],
])
const order = [...categories.values()].filter(tag=>tag!=='其他')
function rank(tag:string) {
  const index=order.indexOf(tag)
  if(tag==='其他')return order.length+1
  return index<0?order.length:index
}

export function groupPlugins<T extends {tag?:string}>(modules:T[]) {
  const groups=new Map<string,T[]>()
  for(const m of modules){
    const raw=m.tag||'其他'
    const tag=categories.get(raw.toLowerCase())??raw
    const group=groups.get(tag)
    if(group)group.push(m)
    else groups.set(tag,[m])
  }
  return [...groups].sort(([a],[b])=>rank(a)-rank(b)||a.localeCompare(b,'zh-CN'))
}
