import test from 'node:test'
import assert from 'node:assert/strict'
import {groupPlugins} from '../src/kernel-lab/pluginTags.ts'

test('group installed categories without affecting plugin selection order',()=>{
  const list=[{tag:'军事'},{tag:'economy'},{tag:'模式'},{tag:'经济'},{tag:'科技'},{}]
  const groups=groupPlugins(list)
  assert.deepEqual(groups.map(([tag])=>tag),['模式','经济','军事','科技','其他'])
  assert.deepEqual(groups[1][1],[list[1],list[3]])
  assert.equal(list[0].tag,'军事')
  assert.deepEqual(groupPlugins([]),[])
})
