import type {Reference} from './layout.ts'

type Paint={color:string;x:number;y:number}
export type Shape=Paint&(
  | {kind:'rect';width:number;height:number;from?:string;max?:number}
  | {kind:'circle';radius:number}
  | {kind:'line';endX:number;endY:number}
)
export type Drawing={
  kind:'canvas';label:string;width:number;height:number;shapes:Shape[]
  background?:Reference;animate?:boolean;onPress?:string;onKey?:string
}

export function fraction(value:unknown,max:number){
  return typeof value==='number'&&Number.isFinite(value)?Math.min(1,Math.max(0,value/max)):0
}

// Check the header before allocating a bitmap. Only the browser decodes pixels.
export function pngSize(bytes:Uint8Array){
  const header=new DataView(bytes.buffer,bytes.byteOffset,bytes.byteLength)
  if(bytes.length<33||bytes.length>1024*1024||header.getUint32(0)!==0x89504e47||
    header.getUint32(4)!==0x0d0a1a0a||header.getUint32(8)!==13||header.getUint32(12)!==0x49484452)
    throw Error('画布背景需要 1 MiB 以内的 PNG')
  const width=header.getUint32(16),height=header.getUint32(20)
  if(!width||!height||width>1024||height>1024)throw Error('画布图片尺寸无效')
  return {width,height}
}
