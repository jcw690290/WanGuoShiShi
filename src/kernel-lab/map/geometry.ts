// Each region may have several polygons. Ring zero is the shell, the rest are holes.
export type Polygon = number[][]
export type Point = { x: number; y: number }
export type Size = { width: number; height: number }
export type View = Point & { scale: number }
export type Region = {
  id: string; polygons: Polygon[]; minX: number; minY: number; maxX: number; maxY: number
}

export function parseRegions(data: unknown, ids: string[]): Region[] {
  if (!data || typeof data !== 'object' || Object.keys(data).length !== ids.length)
    throw Error('地图地区数量不匹配')
  return ids.map(id => {
    const polygons = (data as Record<string, unknown>)[id]
    if (!Array.isArray(polygons) || !polygons.length) throw Error('缺少轮廓 ' + id)
    let minX = Infinity, minY = Infinity, maxX = -Infinity, maxY = -Infinity
    for (const polygon of polygons) {
      if (!Array.isArray(polygon) || !polygon.length) throw Error('无效多边形 ' + id)
      for (const ring of polygon) {
        if (!Array.isArray(ring) || ring.length < 6 || ring.length % 2 || !ring.every(Number.isFinite))
          throw Error('无效坐标 ' + id)
        for (let i = 0; i < ring.length; i += 2) {
          minX = Math.min(minX, ring[i]); maxX = Math.max(maxX, ring[i])
          minY = Math.min(minY, ring[i+1]); maxY = Math.max(maxY, ring[i+1])
        }
      }
    }
    return {id, polygons, minX, minY, maxX, maxY}
  })
}

function inside(ring: number[], {x, y}: Point) {
  let hit = false
  for (let i = 0, j = ring.length - 2; i < ring.length; j = i, i += 2) {
    if ((ring[i+1] > y) !== (ring[j+1] > y) &&
      x < (ring[j] - ring[i]) * (y - ring[i+1]) / (ring[j+1] - ring[i+1]) + ring[i]) hit = !hit
  }
  return hit
}

export function pick(regions: Region[], p: Point) {
  for (let i = regions.length-1; i >= 0; i--) {
    const r = regions[i]
    if (p.x < r.minX || p.y < r.minY || p.x > r.maxX || p.y > r.maxY) continue
    if (r.polygons.some(([shell, ...holes]) => inside(shell, p) && !holes.some(h => inside(h,p)))) return r.id
  }
  return null
}

export const local = (v: View, p: Point) => ({x:(p.x-v.x)/v.scale, y:(p.y-v.y)/v.scale})
export function camera(map: Size, screen: Size, zoom: number, anchor: Point, target: Point): View {
  const scale = Math.min(screen.width/map.width, screen.height/map.height) * Math.max(1, Math.min(64, zoom))
  const axis = (size:number, extent:number, desired:number) => extent < size
    ? (size-extent)/2 : Math.min(0, Math.max(size-extent, desired))
  return {scale, x:axis(screen.width, map.width*scale, target.x-anchor.x*scale),
    y:axis(screen.height,map.height*scale,target.y-anchor.y*scale)}
}

// A data-only layer can supply labels and colours, never scripts, URLs or simulation commands.
export type Layer = { map:string; name:string; colors:Record<string,string> }
export function layer(data:unknown, map:string, ids:Set<string>):Layer {
  const v = data as Layer
  if (!v || v.map!==map || typeof v.name!=='string' || !v.name.trim() || v.name.length>48 ||
      !v.colors || typeof v.colors!=='object' || Array.isArray(v.colors) ||
      !Object.keys(v.colors).length || Object.entries(v.colors).some(([id,color]) =>
        !ids.has(id) || typeof color!=='string' || !/^#[0-9a-f]{6}$/i.test(color))) throw Error('图层的地图、名称、地区或颜色无效')
  return {map, name:v.name, colors:v.colors}
}

// Snap both sides of a shared border to the same grid. Keep small islands selectable.
export function overviewRing(ring: number[]) {
  const result:number[]=[]
  for (let i=0;i<ring.length;i+=2) {
    const x=Math.round(ring[i]*2)/2, y=Math.round(ring[i+1]*2)/2
    if(x!==result[result.length-2]||y!==result[result.length-1])result.push(x,y)
  }
  if(result[0]===result[result.length-2]&&result[1]===result[result.length-1])result.length-=2
  return result.length>=6?result:ring
}
