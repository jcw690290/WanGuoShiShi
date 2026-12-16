import {invoke} from '@tauri-apps/api/core'

export type DisplayResource = {package:string; path:string}

export async function readDisplay(ref:DisplayResource){
  const encoded=await invoke<string>('read_display_resource',ref)
  return Uint8Array.from(atob(encoded),c=>c.charCodeAt(0))
}

export function decodeJson(bytes:Uint8Array){
  return JSON.parse(new TextDecoder('utf-8',{fatal:true}).decode(bytes))
}
