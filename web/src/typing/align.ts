import type { KeyGraph } from './romaji'

/**
 * 打ったキーと、お手本の突き合わせの 1 歩。
 * - hit: 合っている
 * - wrong: expected のかわりに typed を押した
 * - extra: typed を余計に押した
 * - missed: expected を抜かした
 * - swap: expected と typed の順番を入れ替えた(typed を先に押した)
 */
export type Step =
  | { type: 'hit'; typed: string }
  | { type: 'wrong'; typed: string; expected: string }
  | { type: 'extra'; typed: string }
  | { type: 'missed'; expected: string }
  | { type: 'swap'; typed: string; expected: string }

export type Mistake = Exclude<Step, { type: 'hit' }>

export interface Alignment {
  steps: Step[]
  /** 今いる点 */
  node: number
}

interface Cell {
  cost: number
  from: Cell | null
  step: Step | null
}

/**
 * 間違いの重さ。数の少なさがいちばん大事で、同じ数なら、1 キーずつ進む説明(wrong)を選ぶ。
 * お手本の打ち方からの外れ(Edge.detour)は、それも同じときにだけ効く
 */
const MISTAKE = 1_000_000
const COST: Record<Step['type'], number> = {
  hit: 0,
  swap: MISTAKE,
  wrong: MISTAKE + 1_000,
  extra: MISTAKE + 2_000,
  missed: MISTAKE + 3_000,
}

/**
 * 打ったキーの列を、いちばん少ない間違いで説明できる打ち方に合わせる(編集距離)。
 * 1 つ抜かしたり余計に押したりしても、そのあとの正しいキーまで間違いにしないため。
 */
export function align(graph: KeyGraph, typed: readonly string[]): Alignment {
  const size = graph.edges.length
  const rows: (Cell | undefined)[][] = Array.from({ length: typed.length + 1 }, () => Array(size))

  const relax = (row: number, node: number, from: Cell, step: Step, detour = 0) => {
    const cost = from.cost + COST[step.type] + detour
    const current = rows[row]![node]
    if (!current || cost < current.cost) rows[row]![node] = { cost, from, step }
  }

  rows[0]![0] = { cost: 0, from: null, step: null }
  for (let row = 0; row <= typed.length; row++) {
    const key = typed[row]
    const following = typed[row + 1]
    for (let node = 0; node < size; node++) {
      const cell = rows[row]![node]
      if (!cell) continue
      if (key !== undefined) relax(row + 1, node, cell, { type: 'extra', typed: key })
      for (const edge of graph.edges[node]!) {
        relax(row, edge.to, cell, { type: 'missed', expected: edge.key }, edge.detour)
        if (key === undefined) continue
        relax(
          row + 1,
          edge.to,
          cell,
          key === edge.key ? { type: 'hit', typed: key } : { type: 'wrong', typed: key, expected: edge.key },
          edge.detour,
        )
        if (following !== edge.key || key === edge.key) continue
        for (const next of graph.edges[edge.to]!) {
          if (next.key !== key) continue
          relax(row + 2, next.to, cell, { type: 'swap', typed: key, expected: edge.key }, edge.detour + next.detour)
        }
      }
    }
  }

  const last = rows[typed.length]!
  let best = 0
  last.forEach((cell, node) => {
    if (cell && cell.cost < (last[best]?.cost ?? Infinity)) best = node
  })

  const steps: Step[] = []
  for (let cell: Cell | null = last[best] ?? null; cell?.step; cell = cell.from) steps.unshift(cell.step)
  return { steps, node: best }
}

export function mistakesOf(steps: readonly Step[]): Mistake[] {
  return steps.filter((step): step is Mistake => step.type !== 'hit')
}
