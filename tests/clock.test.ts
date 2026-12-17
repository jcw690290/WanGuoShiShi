import test from 'node:test'
import assert from 'node:assert/strict'
import {calendarClock} from '../src/kernel-lab/clock.ts'

test('four ticks per day, starting at midnight',()=>{
  const hours=[0,1,2,3].map(tick_in_day=>{
    const clock=calendarClock({date:19130101,ticks_per_day:4,tick_in_day})
    assert.equal(clock.ticksPerDay*7,28)
    return clock.hour
  })
  assert.deepEqual(hours,['00:00','06:00','12:00','18:00'])
})
test('old calendar saves retain one day per step',()=>{
  assert.deepEqual(calendarClock({date:19130101}),{date:19130101,hour:undefined,ticksPerDay:1})
  assert.equal(calendarClock().date,undefined)
})
