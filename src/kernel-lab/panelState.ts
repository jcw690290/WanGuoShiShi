export type PanelResult =
  | { Applied: Record<string, unknown> | null }
  | { Rejected: { reason: string } }
  | { Fault: { reason: string } }

export type PanelValues = Record<string, Exclude<PanelResult, { Fault: unknown }>>

// The host runs calls serially. Stop querying as soon as a guest faults.
export async function readPanels(panels: object, query: (id: string) => Promise<PanelResult>) {
  const values: PanelValues = Object.create(null)
  for (const id of Object.keys(panels)) {
    const result = await query(id)
    if ('Fault' in result) throw Error(result.Fault.reason)
    values[id] = result
  }
  return values
}

export async function refreshPanels<T extends { session: { panels: object; fault: unknown } | null }>(
  list: () => Promise<T>, query: (id: string) => Promise<PanelResult>,
  setInfo: (state: T) => void, setValues: (values: PanelValues) => void,
) {
  const state = await list()
  setInfo(state)
  setValues({})
  if (state.session && !state.session.fault) {
    try {
      setValues(await readPanels(state.session.panels, query))
    } catch (error) {
      // A query can stop the session after list_modules returned.
      const latest = await list()
      setInfo(latest)
      if (!latest.session?.fault) throw error
      return latest
    }
  }
  return state
}
