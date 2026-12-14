import assert from 'node:assert/strict'
import {readFileSync} from 'node:fs'
import {scenario} from '../../src/scenario/world-1913.ts'
import {createGame, dispatch} from '../../src/game/engine.ts'
import {CLAIM_COST,claimError,settlementAt} from '../../src/game/territory.ts'

const initial=createGame(scenario,1913)
const stateSize=Buffer.byteLength(JSON.stringify(initial))
const targets=Object.keys(scenario.states).filter(id=>scenario.states[id].ownerId===null)
let vector
for(const countryId of Object.keys(scenario.countries)){
  const state=dispatch(scenario,initial,{type:'selectCountry',countryId})
  state.countryEconomies[countryId].treasury=CLAIM_COST
  const stateId=targets.find(id=>!claimError(scenario,state,id))
  if(!stateId) continue
  const cases=[CLAIM_COST-1,CLAIM_COST,CLAIM_COST+1].map(treasury=>{
    state.countryEconomies[countryId].treasury=treasury
    const reason=claimError(scenario,state,stateId)
    const command={type:'claimState',stateId}
    if(reason) assert.throws(()=>dispatch(scenario,state,command),/国库资金不足/)
    const after=reason?state:dispatch(scenario,state,command)
    return {treasury,reason:reason??null,balance:after.countryEconomies[countryId].treasury,
      started:Boolean(settlementAt(after,stateId)),owned:Boolean(after.ownerByStateId[stateId])}
  })
  vector={countryId,stateId,cost:CLAIM_COST,cases}
  break
}
assert.ok(vector)
// Measure actual per-region state before considering an unchanged JSON port.
const ids=Object.keys(scenario.states).sort()
const sizes=Array.from({length:17},(_,i)=>{
  const group=ids.slice(Math.floor(i*ids.length/17),Math.floor((i+1)*ids.length/17))
  return Buffer.byteLength(JSON.stringify(group.map(id=>[id,initial.societies[id],initial.stateEconomies[id]])))
})
console.error(JSON.stringify({stateSize,regionSizes:sizes,over128KiB:sizes.filter(n=>n>128*1024).length}))
if(process.argv.includes('--check')) assert.deepEqual(vector,JSON.parse(readFileSync(new URL('./claim.json',import.meta.url))))
else console.log(JSON.stringify(vector,null,2))
