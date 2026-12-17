import {useEffect, useRef, useState, type CSSProperties} from 'react'

// The terrain stays cached while CSS moves the sky behind it.
const cycleStart=performance.now()
const cycle=720

export function Landscape(){
  const ref=useRef<HTMLCanvasElement>(null)
  useEffect(()=>{
    const canvas=ref.current!
    const observer=new ResizeObserver(()=>paint(canvas))
    observer.observe(canvas)
    return ()=>observer.disconnect()
  },[])
  const [delay]=useState(()=>-(((performance.now()-cycleStart)/1000+cycle/10)%cycle))
  return <div className="landscape" aria-hidden="true" style={{'--cycle':cycle+'s','--phase':delay+'s'} as CSSProperties}>
    <div className="dusk"/>
    <div className="sun-track"><div className="sun"/></div>
    <canvas ref={ref}/>
    <div className="night"/>
  </div>
}

function paint(canvas:HTMLCanvasElement){
  if(!canvas.clientWidth||!canvas.clientHeight)return
  const d=Math.min(devicePixelRatio,2,2400/canvas.clientWidth,2200/canvas.clientHeight)
  canvas.width=Math.round(canvas.clientWidth*d)
  canvas.height=Math.round(canvas.clientHeight*d)
  const ctx=canvas.getContext('2d')!
  const w=1600,h=1000
  ctx.scale(canvas.width/w,canvas.height/h)
  const aspect=canvas.height/canvas.width*1.6
  let seed=45
  const rand=()=> (seed=seed*16807%2147483647)/2147483647
  function gradient(y:number,to:number,colors:string[]){
    const g=ctx.createLinearGradient(0,y,0,to)
    colors.forEach((c,i)=>g.addColorStop(i/(colors.length-1),c))
    return g
  }
  function poly(color:string|CanvasGradient,...points:number[]){
    ctx.fillStyle=color
    ctx.beginPath()
    for(let i=0;i<points.length;i+=2)ctx.lineTo(points[i],points[i+1])
    ctx.closePath()
    ctx.fill()
  }
  function rect(color:string|CanvasGradient,x:number,y:number,a:number,b:number){
    ctx.fillStyle=color
    ctx.fillRect(x,y,a,b)
  }
  function disc(color:string|CanvasGradient,x:number,y:number,r:number){
    ctx.beginPath()
    ctx.ellipse(x,y,r*aspect,r,0,0,7)
    ctx.fillStyle=color
    ctx.fill()
  }
  for(let i=0;i<190;i++)disc('#ffeabb60',rand()*w,rand()*321,rand()*1.3)
  for(let i=0;i<57;i++){
    const x=rand()*w,y=180+rand()*355,a=50+rand()*300
    for(let k=0;k<9;k++){
      const dx=rand()*a,dy=rand()*12
      poly(y>365?'#ffdf9e2e':'#f2a17b14',x-dx,y+dy,x+dx*.4,y+dy-3,x+a,y+dy,x,y+dy+rand()*4)
    }
  }
  function ridge(color:string|CanvasGradient,base:number,noise:number,peaks:number[]){
    const p=[]
    for(let x=0;x<w;x+=3){
      const t=x/w*(peaks.length-1),k=Math.floor(t)
      const y=peaks[k]+(peaks[k+1]-peaks[k])*(t-k)+noise*(Math.sin(x/17)*.38+Math.sin(x/6)*.18+rand()*.48)
      p.push(x,y)
    }
    poly(color,...p,w,base,0,base)
  }
  ridge('#946e70',710,16,[428,497,558,529,584,513,555,573,535,481,548,490,446,468,390])
  ridge(gradient(440,710,['#474963','#cd8771']),709,18,[475,522,613,577,612,573,546,563,588,516,545,495,406])
  ridge(gradient(485,703,['#293854','#976975']),710,14,[520,570,625,665,615,636,645,590,630,510,470])
  for(let i=0;i<154;i++){
    const x=rand()*w,y=690-rand()*31,a=rand()*19+4
    rect('#65536a',x,y,a,711-y)
    poly('#65536a',x-2,y,x+a*.5,y-rand()*16,x+a+2,y)
  }
  rect(gradient(694,1000,['#bb836e','#856371','#39465e','#0c2235']),0,694,w,306)
  for(let i=0;i<1200;i++){
    const y=rand()*302,x=rand()*w
    rect(rand()<.24?'#ffc99c46':'#151d3b40',x,695+y,rand()*(22+y/4),rand()*2+.4)
  }
  function pine(x:number,y:number,size:number,color:string){
    poly(color,x-size*.014,y,x,y-size,x+size*.014,y)
    for(let k=1;k<10;k++){
      const b=size*k/11,a=b*(.13+rand()*.13)
      poly(color,x,y-size+b*.65,x-a,y-size+b*1.16,x,y-size+b,x+a,y-size+b*1.18)
    }
  }
  for(const side of [0,1]){
    ctx.save()
    if(side){ctx.translate(w,0);ctx.scale(-1,1)}
    const edge=side?570:505
    for(let x=0;x<edge;x+=4){
      const y=Math.min(748,(side?534:594)+x*(side ? .36 : .29)+Math.sin(x/52)*12+Math.max(0,x-edge+42))
      rect(side?'#1c293f':'#35415a',x,y,5,748-y)
      pine(x,y+6,(rand()*43+9)*Math.min(1,(edge-x)/65),side?'#1c293f':'#35415a')
    }
    ctx.restore()
  }
  // Fortress above the eastern shore.
  ctx.save()
  ctx.translate(1374,608)
  ctx.scale(Math.min(1.1,Math.max(.78,aspect)),1)
  function tower(x:number,y:number,a:number,b:number,roof:number,flag=false){
    const top=y-b
    rect('#20273b',x,top,a,b)
    rect('#624452',x,top,a*.26,b)
    rect('#cc8260',x,top,2,b)
    for(let i=0;i<b-18;i+=21){
      for(let j=6;j<a-3;j+=10)rect(rand()<.44?'#ffc278':'#121d30',x+j,top+9+i,3,8)
    }
    rect('#121e32',x-3,top,a+6,5)
    rect('#ab6855',x-3,top,a+5,1)
    if(roof){
      poly('#172138',x-5,top,x+a*.5,top-roof,x+a+5,top)
      poly('#80525a',x-5,top,x+a*.5,top-roof,x+a*.21,top)
      rect('#152137',x+a*.5,top-roof-18,1.8,25)
    }else for(let j=0;j<a;j+=9)rect('#1c2338',x+j,top-7,5,10)
    if(flag){
      const u=x+a*.5,v=top-roof-42
      rect('#172438',u,v,2,44)
      poly('#a33130',u,v,u-33,v+5,u-65,v-2,u-48,v+12,u-67,v+21,u-32,v+25,u,v+20)
      poly('#e99e52',u-21,v+7,u-15,v+12,u-21,v+18,u-27,v+12)
    }
  }
  poly("#1c293f",-201,684-608,-180,23,-115,-5,135,-40,194,42,0,105)
  tower(-52,0,44,195,78)
  tower(70,0,34,196,88)
  tower(-11,0,65,243,93,true)
  tower(-20,-78,20,129,53)
  tower(35,-65,26,130,55)
  tower(-100,0,46,126,72)
  tower(-63,0,131,103,0)
  tower(68,0,56,150,71)
  tower(-147,5,33,83,58)
  tower(-128,15,191,71,0)
  tower(-81,10,33,102,55,true)
  tower(-178,30,36,70,0)
  tower(121,0,60,88,0)
  ctx.restore()
  ctx.save();ctx.beginPath();ctx.rect(1050,0,550,760);ctx.clip()
  ridge('#132238',761,13,[744,761,760,760,760,760,760,760,701,601,563,520])
  ctx.restore()
  for(let i=0;i<17;i++){
    const x=68+rand()*365,y=306+rand()*114,a=4+rand()*10
    poly('#2d3042',x-a,y-4,x-3,y-2,x,y+1,x+4,y-4,x+a,y-7,x+4,y-2,x,y+4)
  }
  for(const side of [0,1]){
    ctx.save()
    if(side){ctx.translate(w,0);ctx.scale(-1,1)}
    for(let x=0;x<720;x+=4){
      const y=735+x*.4+Math.sin(x/75)*24
      rect('#081826',x,y,5,1050-y)
      pine(x,y+16,(rand()*87+28)*(1-x/750),'#081826')
    }
    for(let i=0;i<24;i++){
      const x=rand()*395
      pine(x,875+x*.3,(rand()*315+60)*(1-x/465),'#071522')
    }
    ctx.restore()
  }
  rect(gradient(700,1000,['#03121d00','#061421bb']),0,700,w,300)
}
