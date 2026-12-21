import {useEffect,useRef} from 'react'
import {read,type Sources} from './layout.ts'
import {readDisplay,type DisplayResource} from './resources.ts'
import {fraction,pngSize,type Drawing} from './graphics.ts'

export function CanvasView({node,data,background,emit,fail}:{
  node:Drawing;data:Sources;background?:DisplayResource
  emit:(name:string,input:Sources)=>void;fail:(error:unknown)=>void
}){
  const canvas=useRef<HTMLCanvasElement>(null)
  const image=useRef<ImageBitmap|null>(null)
  const {width,height}=node
  const identity=JSON.stringify([background,node.background])
  function paint(){
    const ctx=canvas.current?.getContext('2d')
    if(!ctx)return
    ctx.clearRect(0,0,width,height)
    if(image.current)ctx.drawImage(image.current,0,0,width,height)
    for(const s of node.shapes){
      ctx.fillStyle=ctx.strokeStyle=s.color
      ctx.beginPath()
      switch(s.kind){
        case 'rect':{
          const scale=s.from?fraction(read(data,s.from),s.max!):1
          ctx.fillRect(s.x,s.y,s.width*scale,s.height)
          break
        }
        case 'circle':ctx.arc(s.x,s.y,s.radius,0,2*Math.PI);ctx.fill();break
        case 'line':ctx.moveTo(s.x,s.y);ctx.lineTo(s.endX,s.endY);ctx.stroke();break
      }
    }
  }
  const latest=useRef(paint)
  useEffect(()=>{
    let closed=false
    async function load(){
      if(!node.background)return
      if(!background)throw Error('画布背景服务不可用')
      const bytes=await readDisplay(background)
      if(closed)return
      pngSize(bytes)
      const bitmap=await createImageBitmap(new Blob([bytes],{type:'image/png'}))
      if(closed){bitmap.close();return}
      image.current=bitmap
      latest.current()
    }
    void load().catch(e=>{if(!closed)fail(e)})
    return ()=>{closed=true;image.current?.close();image.current=null}
  },[identity])
  useEffect(()=>{latest.current=paint;paint()})
  return <canvas ref={canvas} aria-label={node.label} width={width} height={height}
    className="view-canvas" data-animate={node.animate} tabIndex={node.onKey?0:undefined}
    onKeyDown={e=>{
      if(!node.onKey||e.repeat||e.altKey||e.ctrlKey||e.metaKey||
        !['ArrowUp','ArrowDown','ArrowLeft','ArrowRight','Enter',' '].includes(e.key))return
      e.preventDefault()
      emit(node.onKey,{key:e.key})
    }}
    onPointerUp={e=>{
      if(!node.onPress||!e.isPrimary||e.button!==0)return
      const box=e.currentTarget.getBoundingClientRect()
      const x=Math.floor((e.clientX-box.left)*width/box.width)
      const y=Math.floor((e.clientY-box.top)*height/box.height)
      if(x>=0&&x<width&&y>=0&&y<height)emit(node.onPress,{x,y,device:e.pointerType})
    }}/>
}
