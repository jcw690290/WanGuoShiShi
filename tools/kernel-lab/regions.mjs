// Fixed kernel test input. See fixtures/README.md for the independent exporter.
import assert from 'node:assert/strict'
import {createHash} from 'node:crypto'
import {readFileSync} from 'node:fs'
import {gunzipSync} from 'node:zlib'

const bytes = gunzipSync(readFileSync(new URL('./fixtures/regions-1913.json.gz', import.meta.url)))
assert.equal(createHash('sha256').update(bytes).digest('hex'), '376fbca3affd3de122da85ff94065469d1b416b795a1fa9e06629d858ec291f9')
const regions = JSON.parse(bytes)
assert.equal(regions.length, 17)
assert.equal(regions.reduce((sum, region) => sum + region.rows.length, 0), 660)
const sizes = regions.map(region => Buffer.byteLength(JSON.stringify(region)))
assert.ok(sizes.every(size => size <= 128 * 1024))
console.error(JSON.stringify({sizes, total: sizes.reduce((a, b) => a + b)}))
if (process.argv.includes('--emit')) process.stdout.write(bytes)
