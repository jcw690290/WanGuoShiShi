import {invoke} from '@tauri-apps/api/core'
import type {CatalogItem,Selection} from './collections'
import {sessionArgs} from './collections'
import type {Live} from './layout'

export type Summary={
  bundleError?:string|null
  warnings?:string[]
  smoke:boolean
  lab:boolean
  available:CatalogItem[]
  session:Live & {
    mode?:string|null; unavailable:Record<string,Record<string,number>>
    enabled:string[]; completed_step:string; fault:unknown
  } | null
}
export const list=()=>invoke<Summary>('list_modules')
export const create=(versions:Selection,config:Record<string,unknown>,order:string[],providers:Selection={},game=false)=>
  invoke('create_session',sessionArgs(versions,config,order,providers,game))
export function install(bytes:Uint8Array){
  let binary=''
  for(let offset=0;offset<bytes.length;offset+=16384)
    binary+=String.fromCharCode(...bytes.subarray(offset,offset+16384))
  return invoke('install_plugin',{zipBase64:btoa(binary)})
}
export const advance=()=>invoke('step',{count:1})
export const save=()=>invoke('save_session')
export const load=()=>invoke('load_session')
export const close=()=>invoke('close_session')
export function describe(e:unknown){
  if(e instanceof Error)return e.message
  if(typeof e==='string')return e
  if(e&&typeof e==='object'&&'reason' in e&&typeof e.reason==='string')return e.reason
  return JSON.stringify(e,null,2)
}
