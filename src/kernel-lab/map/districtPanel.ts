type Label = { zh: string; en: string }
type Metric = { field: string; index?: number | null; owner_only?: boolean; label: Label }
type Action = {
  command: string; scope: 'region' | 'owner'; target: string; input: string; value: string
  min: number; max: number; field: Label; label: Label; success: Label
}
export type DistrictPanel = {
  title: Label; query: string; metrics: Metric[]; action?: Action | null
}

export function districtReport(data: unknown, region: string, owner: string | null) {
  if (!data || typeof data !== 'object') return null
  const report = data as Record<string, unknown>
  if (report.region !== region || ('owner' in report && report.owner !== owner)) return null
  return report
}

export function metricValue(report: Record<string, unknown>, metric: Metric) {
  const field = report[metric.field]
  const result = metric.index == null ? field : Array.isArray(field) ? field[metric.index] : null
  return typeof result === 'number' && Number.isSafeInteger(result) ? result : null
}

export function districtCommand(id: string, action: Action, region: string, owner: string | null, value: number) {
  const target = action.scope === 'owner' ? owner : region
  if (!target || !Number.isSafeInteger(value) || value < action.min || value > action.max) {
    throw Error('操作目标或输入值无效')
  }
  return {module_id: id, name: action.command, schema: 1, payload: {[action.target]: target, [action.input]: value}}
}
