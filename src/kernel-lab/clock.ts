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
