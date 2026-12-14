// Triggered only by the opt-in smoke runner, never by a normal game session.
import { invoke } from '@tauri-apps/api/core'

export async function measureScale() {
  const ids=[...Array.from({length:17},(_,i)=>'load.r'+String(i).padStart(2,'0')),'load.market','load.treasury','load.ai']
  const years=[]
  for(const burst of [false,true]){
    const days=burst?28:365
    for(let run=0;run<3;run++){
      await invoke('create_session',{
        versions:Object.fromEntries(ids.map(id=>[id,'1.0.0'])),
        config:Object.fromEntries(ids.map(id=>[id,burst && id.startsWith('load.r')?{burst:true}:{}])),
        updateOrder:ids
      })
      const times:number[]=[]
      for(let day=1;day<=days;day++){
        const t=performance.now()
        const reply=await invoke<{completed_step:string}>('step',{count:1})
        if(Number(reply.completed_step)!==day) throw Error('day mismatch')
        times.push(performance.now()-t)
      }
      const before=await invoke<{digest:string,usage:unknown,rss:string}>('bench_status')
      const start=performance.now()
      await invoke('save_session')
      const saveMs=performance.now()-start
      await invoke('close_session')
      const load=performance.now()
      await invoke('load_session')
      const loadMs=performance.now()-load
      const after=await invoke<{digest:string}>('bench_status')
      if(before.digest!==after.digest) throw Error('restore mismatch')
      await invoke('close_session')
      times.sort((a,b)=>a-b)
      years.push({...before,days,saveMs,loadMs,p95Ms:times[Math.ceil(days*.95)-1],
        speed:days*1000/times.reduce((a,b)=>a+b,0)})
    }
  }
  return years
}
