const controls=['brand','clock','panels','save','home'] as const
const colors=['bar','text','gold','ink','paper','line','sea'] as const
type Control=typeof controls[number]
export type Layout={
  schema:1
  controls:Control[]
  title:string
  seal:string
  labels:Record<'panels'|'save'|'home',string>
  stage:'map'|'panels'
  bar:'top'|'bottom'
  drawer:'left'|'right'
  layers:'top'|'bottom'
  spans:number[]
  colors:Record<typeof colors[number],string>
}

export function parseLayout(input:unknown):Layout {
  const l=input as Partial<Layout>|null
  const text=(v:unknown):v is string=>typeof v==='string'&&v.trim().length>0&&v.length<=12
  if(!l||l.schema!==1||!Array.isArray(l.controls)||!l.controls.includes('home')||
    !l.controls.includes('save')||new Set(l.controls).size!==l.controls.length||
    !l.controls.every(v=>controls.includes(v))||
    !text(l.title)||!text(l.seal)||Array.from(l.seal).length!==1||
    !text(l.labels?.save)||!text(l.labels.panels)||!text(l.labels.home)||
    !(l.stage==='map'||l.stage==='panels')||
    !(l.bar==='top'||l.bar==='bottom')||!(l.layers==='top'||l.layers==='bottom')||
    !(l.drawer==='left'||l.drawer==='right')||
    !Array.isArray(l.spans)||l.spans.length<1||l.spans.length>10||
    new Set(l.spans).size!==l.spans.length||!l.spans.every(n=>Number.isInteger(n)&&n>=1&&n<=1024)||
    !colors.every(k=>typeof l.colors?.[k]==='string'&&/^#[0-9a-f]{6}$/i.test(l.colors[k])))
    throw Error('界面插件布局无效或版本不兼容')
  return l as Layout
}

export type ModuleInfo={id:string;version:string;name?:string;display?:string[];identity?:{kind?:string};requires?:[string,string][]}
export function isLayout(m:ModuleInfo){
  return m.identity?.kind==='data'&&!m.requires?.length&&!!m.display?.includes('data/ui.layout.json')
}
export const uiKey=(m:ModuleInfo)=>m.id+'@'+m.version
