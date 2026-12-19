import { align, mistakesOf, type Alignment } from './align'
import type { TypingResult } from './result'
import { buildKeyGraph, type KeyGraph } from './romaji'
import { SECONDS_PER_SENTENCE, SENTENCES } from './sentences'

const LIMIT = SECONDS_PER_SENTENCE * 1000

/** 急ぎ打ちの 1 回分の状態。時刻は performance.now() の値 */
export interface Run {
  index: number
  graph: KeyGraph
  typed: string[]
  alignment: Alignment
  /** この文の時計が動き出した時刻。最初の文だけは、最初のキーを押すまで null */
  startedAt: number | null
  now: number
  /** 打ち終わった文の合計 */
  total: TypingResult
  finished: boolean
}

export type RunAction = { type: 'key'; key: string; now: number } | { type: 'tick'; now: number } | { type: 'restart' }

function sentenceAt(index: number): Pick<Run, 'index' | 'graph' | 'typed' | 'alignment'> {
  const graph = buildKeyGraph(SENTENCES[index]!.reading)
  return { index, graph, typed: [], alignment: { steps: [], node: 0 } }
}

export function startRun(): Run {
  return {
    ...sentenceAt(0),
    startedAt: null,
    now: 0,
    total: { mistakes: [], milliseconds: 0, kana: 0 },
    finished: false,
  }
}

/** この文を終えて、次へ進む(打ち切ったときも、時間が切れたときも) */
function nextSentence(run: Run, now: number): Run {
  const total: TypingResult = {
    mistakes: [...run.total.mistakes, ...mistakesOf(run.alignment.steps)],
    milliseconds: run.total.milliseconds + Math.min(LIMIT, now - (run.startedAt ?? now)),
    kana: run.total.kana + run.graph.kana[run.alignment.node]!,
  }
  if (run.index === SENTENCES.length - 1) return { ...run, total, finished: true }
  return { ...run, ...sentenceAt(run.index + 1), startedAt: now, now, total }
}

export function reduceRun(run: Run, action: RunAction): Run {
  if (action.type === 'restart') return startRun()
  if (run.finished) return run
  const { now } = action
  if (run.startedAt !== null && now - run.startedAt >= LIMIT) return nextSentence(run, now)
  if (action.type === 'tick') return { ...run, now }

  const typed = [...run.typed, action.key]
  const next: Run = { ...run, typed, alignment: align(run.graph, typed), startedAt: run.startedAt ?? now, now }
  return next.alignment.node === next.graph.end ? nextSentence(next, now) : next
}

export function millisecondsLeft(run: Run): number {
  return run.startedAt === null ? LIMIT : Math.max(0, LIMIT - (run.now - run.startedAt))
}

export function mistakeCount(run: Run): number {
  return run.total.mistakes.length + (run.finished ? 0 : mistakesOf(run.alignment.steps).length)
}
