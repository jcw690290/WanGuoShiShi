// Older calendars report only the date and advance one day per step.
export function calendarClock(report?:Record<string,unknown>|null){
  const date=typeof report?.date==='number'?report.date:undefined
  const tick=report?.tick_in_day
  const hours=['00:00','06:00','12:00','18:00']
  if(date&&report?.ticks_per_day===4&&typeof tick==='number'&&Number.isInteger(tick)&&tick>=0&&tick<4){
    return {date,hour:hours[tick],ticksPerDay:4}
  }
  return {date,hour:undefined,ticksPerDay:1}
}

import {read,type Playback,type Sources} from './layout.ts'

/** A missing time source degrades to logical steps. The view chooses all intervals and units. */
export function playback(spec:Playback,sources:Sources,step:string){
  const date=read(sources,spec.date), factor=read(sources,spec.factor), ticks=read(sources,spec.ticks)
  const hasDate=typeof date==='number'||typeof date==='string'
  const scale=hasDate&&typeof factor==='number'&&Number.isSafeInteger(factor)&&factor>0?factor:1
  const hour=typeof ticks==='number'&&spec.hours?.length===scale?spec.hours[ticks]:undefined
  const options=spec.spans.filter(n=>n*scale<=1024).map(n=>({
    count:n*scale,label:n+' '+(hasDate?spec.labels.unit:spec.labels.step)
  }))
  if(scale>1||!options.length)options.unshift({count:1,label:spec.labels.single})
  const time=hasDate?String(date).replace(/^(\d{4})(\d\d)(\d\d)$/,'$1 / $2 / $3'):step+' '+spec.labels.step
  return {time,hour,options}
}
