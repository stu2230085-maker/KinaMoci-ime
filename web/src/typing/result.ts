import type { Mistake } from './align'

export interface TypingResult {
  mistakes: Mistake[]
  milliseconds: number
  /** 打ったかなの数 */
  kana: number
}

const STORAGE_KEY = 'kinamoci-typing-result'

/** 結果は、このタブの中だけに置く。どこにも送らない */
export function saveResult(result: TypingResult): void {
  sessionStorage.setItem(STORAGE_KEY, JSON.stringify(result))
}

export function loadResult(): TypingResult | null {
  const saved = sessionStorage.getItem(STORAGE_KEY)
  return saved === null ? null : (JSON.parse(saved) as TypingResult)
}

export const KEYBOARD_ROWS = ['qwertyuiop', 'asdfghjkl', 'zxcvbnm'] as const

/** キーごとの、間違えた回数 */
export function countByKey(mistakes: readonly Mistake[]): Map<string, number> {
  const counts = new Map<string, number>()
  const add = (key: string) => counts.set(key, (counts.get(key) ?? 0) + 1)
  for (const mistake of mistakes) {
    if (mistake.type === 'extra') add(mistake.typed)
    else add(mistake.expected)
    if (mistake.type === 'swap') add(mistake.typed)
  }
  return counts
}

/** 地図の色の濃さ(0〜4)。少ないうちは、1 回ごとに 1 段ずつ濃くする */
export function levelOf(count: number, max: number): number {
  return count === 0 ? 0 : Math.ceil((count / Math.max(max, 4)) * 4)
}

/** いちばんのくせ(2 行) */
export function describeHabit(mistakes: readonly Mistake[]): [string, string] | null {
  const groups = new Map<string, { count: number; lines: [string, string] }>()
  for (const mistake of mistakes) {
    const [id, lines] = describe(mistake)
    const group = groups.get(id) ?? { count: 0, lines }
    group.count++
    groups.set(id, group)
  }
  let best: { count: number; lines: [string, string] } | null = null
  for (const group of groups.values()) if (!best || group.count > best.count) best = group
  return best?.lines ?? null
}

function describe(mistake: Mistake): [string, [string, string]] {
  switch (mistake.type) {
    case 'swap': {
      const pair = [mistake.expected, mistake.typed].sort().join('')
      return [`swap:${pair}`, [`「${mistake.expected}」と「${mistake.typed}」を`, 'よく入れ替える']]
    }
    case 'wrong': {
      // 文に向きがないので、a を s と打ったときも、s を a と打ったときも、同じくせとして数える
      const pair = [mistake.expected, mistake.typed].sort().join('')
      return [`wrong:${pair}`, [`「${mistake.expected}」と「${mistake.typed}」を`, 'よく押し間違える']]
    }
    case 'missed':
      return [`missed:${mistake.expected}`, [`「${mistake.expected}」を`, 'よく抜かす']]
    case 'extra':
      return [`extra:${mistake.typed}`, [`「${mistake.typed}」を`, 'よく余計に打つ']]
  }
}

export function formatDuration(milliseconds: number): string {
  const seconds = Math.round(milliseconds / 1000)
  return seconds < 60 ? `${seconds} 秒` : `${Math.floor(seconds / 60)} 分 ${seconds % 60} 秒`
}

/** 読み上げ用の、地図の説明 */
export function describeMap(counts: ReadonlyMap<string, number>): string {
  const ranks = [...new Set(counts.values())].sort((a, b) => b - a)
  const keysWith = (count: number | undefined) =>
    [...counts].filter(([, value]) => value === count).map(([key]) => key).join(' と ')
  if (ranks.length === 0) return 'キーボードの図。色の付いたキーはない'
  const second = ranks.length > 1 ? `、${keysWith(ranks[1])} がその次に濃い` : ''
  return `キーボードの図。${keysWith(ranks[0])} がいちばん濃く${second}`.replace(/濃く$/, '濃い')
}
