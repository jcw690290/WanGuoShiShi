const controls=['brand','clock','panels','save','home'] as const
const colors=['bar','text','gold','ink','paper','line','sea'] as const
type Control=typeof controls[number]
export type LegacyLayout={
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

export function parseLegacyLayout(input:unknown):LegacyLayout {
  const l=input as Partial<LegacyLayout>|null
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
  return l as LegacyLayout
}


import type {Layout,Live,ModuleInfo,View} from './layout.ts'

// Format 2 predates resource exports. Resolve only its exact, active legacy resources.
export function legacyResource(service:string,available:ModuleInfo[],live:Live){
  const files:Record<string,[string,string]>={
    'map.metadata':['official.map.earth','data/earth.json'],
    'map.geometry':['official.map.earth','data/earth.polygons'],
    'scenario.countries':['official.scenario.1913','data/countries.json']
  }
  const file=files[service]
  if(!Array.isArray(file))return
  const [id,path]=file
  const m=available.find(m=>m.id===id&&m.version===live.versions[id]&&m.identity?.package_format===2)
  if(m?.display?.includes(path))return {package:id,path}
}
export function upgradeLegacy(l:LegacyLayout):Layout{
  const controls:Record<Control,View>={
    brand:{kind:'badge',label:l.seal+' '+l.title},
    clock:{kind:'playback',spans:l.spans,rates:[2,1,4,8],date:'clock.date',factor:'clock.ticks_per_day',
      ticks:'clock.tick_in_day',hours:['00:00','06:00','12:00','18:00'],
      labels:{single:'1 tick',unit:'天',step:'步',play:'推进',pause:'暂停',continuous:'持续推进',speed:'tick/秒'}},
    panels:{kind:'button',label:l.labels.panels,action:{kind:'set',key:'panels',value:true},when:{from:'state.panels',not:true}},
    save:{kind:'button',label:l.labels.save,action:{kind:'save'}},
    home:{kind:'button',label:l.labels.home,action:{kind:'home'}}
  }
  const bar:View={kind:'toolbar',children:l.controls.map(k=>controls[k])}
  const stage:View={kind:'stage',children:[
    {kind:'surface',slot:'atlas',select:'inspect',side:l.drawer,when:{from:'state.panels',not:true},
      detail:{kind:'column',children:[
        {kind:'button',label:'关闭',action:{kind:'close'}},
        {kind:'title',label:'',from:'selection.title'},{kind:'text',label:'',from:'selection.group'},
        {kind:'extension',part:'facts'},{kind:'extension',part:'metrics'},
        {kind:'extension',part:'action'},{kind:'extension',part:'panels'}]},fallback:{kind:'panels'}},
    {kind:'scroll',when:{from:'state.panels'},children:[
      {kind:'button',label:'返回',action:{kind:'set',key:'panels',value:false},when:{from:'session.surface'}},{kind:'panels'}]}]}
  return {schema:2,bindings:{clock:{service:'official.calendar',version:2}},state:{panels:l.stage==='panels'},
    colors:l.colors,layers:l.layers,view:{kind:'column',children:l.bar==='top'?[bar,stage]:[stage,bar]}}
}
