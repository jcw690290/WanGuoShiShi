// Use the CSP-safe Pixi shader synchronizers in WebViews without dynamic code generation.
import 'pixi.js/unsafe-eval'
import { Application, Container, Graphics } from 'pixi.js'
import { camera, local, pick, overviewRing, type Point, type Region, type Size } from './geometry.ts'

export type Paint = { colors: string[]; selected: string[]; markers: Point[] }
const mid = (a:Point,b:Point) => ({x:(a.x+b.x)/2,y:(a.y+b.y)/2})
const dist = (a:Point,b:Point) => Math.hypot(a.x-b.x,a.y-b.y)

export async function mount(host:HTMLElement, size:Size, regions:Region[], select:(id:string|null)=>void,
  hover:(id:string|null)=>void, sea?:string) {
  const app = new Application()
  await app.init({ preference:'webgl', autoStart:false, antialias:true, autoDensity:true,
    resolution:Math.min(devicePixelRatio,2), background:sea??0xdcebed })
  const canvas=app.canvas
  host.append(canvas)
  const root=app.stage.addChild(new Container({eventMode:'none'}))
  const shapes=regions.map(()=>root.addChild(new Graphics()))
  const levels=new Array<boolean | undefined>(regions.length)
  function draw(i:number, overview:boolean) {
    if(levels[i]===overview)return
    const shape=shapes[i].clear()
    for (const [shell,...holes] of regions[i].polygons) {
      const edge=overview?overviewRing(shell):shell
      shape.poly(edge).fill(0xffffff)
      for(const hole of holes) shape.poly(overview?overviewRing(hole):hole).cut()
      shape.poly(edge).stroke({color:0x27423f,alpha:0.55,width:0.27})
    }
    levels[i]=overview
  }
  const outline=root.addChild(new Graphics())
  const dots=app.stage.addChild(new Graphics())
  let screen = {width:host.clientWidth, height:host.clientHeight}
  const center=()=>({x:screen.width/2,y:screen.height/2})
  const middle={x:size.width/2,y:size.height/2}
  let zoom=1, view=camera(size,screen,1,middle,center()), frame=0
  let paint:Paint={colors:[],selected:[],markers:[]}
  function render(){
    frame=0
    root.position.set(view.x,view.y)
    root.scale.set(view.scale)
    const a=local(view,{x:0,y:0}), b=local(view,{x:screen.width,y:screen.height})
    for (const [i,r] of regions.entries()){
      shapes[i].visible=r.minX<=b.x&&r.maxX>=a.x&&r.minY<=b.y&&r.maxY>=a.y
      if(shapes[i].visible)draw(i,view.scale<1)
    }
    outline.clear()
    for(const active of regions) if(paint.selected.includes(active.id)) for(const [ring] of active.polygons)
      outline.poly(ring).fill({color:0xffd358,alpha:0.4}).stroke({width:2/view.scale,color:0x502f08})
    dots.clear()
    for(const marker of paint.markers) {
      const x=marker.x*view.scale+view.x,y=marker.y*view.scale+view.y
      dots.circle(x,y,zoom>=3?4:2.5).fill(0xffdf82).stroke({width:1.2,color:0x513613})
    }
    app.render()
  }
  function request(){if(!frame) frame=requestAnimationFrame(render)}
  function move(factor:number,from:Point,to=from){
    zoom=Math.max(1,Math.min(64,zoom*factor))
    view=camera(size,screen,zoom,local(view,from),to)
    request()
  }
  function reset(){zoom=1;view=camera(size,screen,zoom,middle,center());request()}
  const resize=new ResizeObserver(()=>{
    if(!host.clientWidth||!host.clientHeight)return
    const anchor=local(view,center())
    screen={width:host.clientWidth,height:host.clientHeight}
    app.renderer.resize(screen.width,screen.height)
    view=camera(size,screen,zoom,anchor,center())
    request()
  })
  resize.observe(host)
  const points=new Map<number,Point>()
  let tap:Point|null=null
  function point(e:MouseEvent){
    const box=canvas.getBoundingClientRect()
    return {x:e.clientX-box.left,y:e.clientY-box.top}
  }
  canvas.onpointerdown=e=>{
    if(e.button!==0)return
    canvas.setPointerCapture(e.pointerId)
    points.set(e.pointerId,point(e))
    tap=points.size===1?point(e):null
  }
  canvas.onpointermove=e=>{
    const next=point(e),prev=points.get(e.pointerId)
    if(!prev){if(!points.size)hover(pick(regions,local(view,next)));return}
    if(tap&&dist(tap,next)>5)tap=null
    const before=[...points.values()]
    points.set(e.pointerId,next)
    const [a,b]=points.values()
    if(points.size===1) move(1,prev,next)
    if(points.size===2) move(dist(a,b)/Math.max(1,dist(before[0],before[1])),mid(before[0],before[1]),mid(a,b))
  }
  canvas.onpointerleave=()=>hover(null)
  canvas.onpointerup=e=>{
    if(points.delete(e.pointerId)&&tap)select(pick(regions,local(view,point(e))))
    tap=null
  }
  canvas.onlostpointercapture=canvas.onpointercancel=e=>{points.delete(e.pointerId);tap=null}
  canvas.onwheel=e=>{e.preventDefault();move(Math.exp(-e.deltaY*0.002),point(e))}
  return {
    paint(next:Paint){
      let changed=next.selected!==paint.selected||next.markers.length!==paint.markers.length||
        next.markers.some((point,i)=>point!==paint.markers[i])
      next.colors.forEach((color,i)=>{
        if(paint.colors[i]!==color){shapes[i].tint=color;changed=true}
      })
      if(!changed)return
      paint=next
      request()
    },
    reset, zoom:(factor:number)=>move(factor,center()),
    destroy(){resize.disconnect();cancelAnimationFrame(frame);app.destroy(true,{children:true})}
  }
}
