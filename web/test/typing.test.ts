import { describe, expect, test } from 'bun:test'
import { align, mistakesOf } from '../src/typing/align'
import { countByKey, describeHabit, describeMap, levelOf } from '../src/typing/result'
import { buildKeyGraph, remainingKeys } from '../src/typing/romaji'
import { SENTENCES } from '../src/typing/sentences'

const run = (reading: string, typed: string) => {
  const graph = buildKeyGraph(reading)
  const { steps, node } = align(graph, [...typed])
  return { steps, mistakes: mistakesOf(steps), done: node === graph.end, rest: remainingKeys(graph, node).join('') }
}

describe('ローマ字', () => {
  test('お手本の打ち方はモックと同じ', () => {
    expect(run('あめがふりそうだから', '').rest).toBe('amegahurisoudakara')
  })
  test('ほかの打ち方も合っていることにする', () => {
    for (const typed of ['sityu-', 'shichu-', 'sichu-']) {
      expect(run('しちゅー', typed)).toMatchObject({ mistakes: [], done: true })
    }
    expect(run('まっていて', 'mattteite').mistakes).toHaveLength(1)
    expect(run('まっていて', 'maxtuteite')).toMatchObject({ mistakes: [], done: true })
    expect(run('さんじ', 'sannji')).toMatchObject({ mistakes: [], done: true })
  })
  test('10 文とも、お手本どおりに打てば間違いなしで終わる', () => {
    expect(SENTENCES).toHaveLength(10)
    for (const { reading } of SENTENCES) {
      const keys = run(reading, '').rest
      expect(run(reading, keys)).toMatchObject({ mistakes: [], done: true })
      expect(run(reading, keys.slice(0, -1)).done).toBe(false)
    }
  })
})

describe('打ち間違いの突き合わせ', () => {
  test('1 キー間違えたら、そのまま 1 つ進む', () => {
    expect(run('あめが', 'an')).toMatchObject({
      mistakes: [{ type: 'wrong', typed: 'n', expected: 'm' }],
      rest: 'ega',
    })
  })
  test('抜かしても、余計に打っても、入れ替えても、間違いは 1 つ', () => {
    expect(run('あめが', 'amga')).toMatchObject({ mistakes: [{ type: 'missed', expected: 'e' }], done: true })
    expect(run('あめがふる', 'amegfahuru')).toMatchObject({ mistakes: [{ type: 'extra', typed: 'f' }], done: true })
    expect(run('あめが', 'amgea')).toMatchObject({
      mistakes: [{ type: 'swap', typed: 'g', expected: 'e' }],
      done: true,
    })
  })
  test('途中で間違えても、残りはお手本の打ち方のまま', () => {
    expect(run('しょう', 'sx')).toMatchObject({ mistakes: [{ type: 'wrong', typed: 'x', expected: 'y' }], rest: 'ou' })
  })
  test('でたらめに打っても止まらない', () => {
    expect(run('あめが', 'zzzzz').done).toBe(true)
  })
})

describe('結果', () => {
  const mistakes = [
    ...run('あめが', 'amgea').mistakes,
    ...run('あめが', 'amgea').mistakes,
    ...run('ふる', 'huri').mistakes,
  ]
  test('くせと、キーごとの数', () => {
    expect(describeHabit(mistakes)).toEqual(['「e」と「g」を', 'よく入れ替える'])
    expect(describeHabit([])).toBeNull()
    const habit = (reading: string, typed: string) => describeHabit(run(reading, typed).mistakes)?.join('')
    expect(habit('かさ', 'kssa')).toBe('「a」と「s」をよく押し間違える')
    expect(habit('かさ', 'asa')).toBe('「k」をよく抜かす')
    expect(habit('かさ', 'kasxa')).toBe('「x」をよく余計に打つ')
    const counts = countByKey(mistakes)
    expect([...counts]).toEqual([['e', 2], ['g', 2], ['u', 1]])
    expect(describeMap(counts)).toBe('キーボードの図。e と g がいちばん濃く、u がその次に濃い')
    expect(describeMap(new Map([['a', 1]]))).toBe('キーボードの図。a がいちばん濃い')
  })
  test('濃さ', () => {
    expect([0, 1, 2, 4].map((count) => levelOf(count, 4))).toEqual([0, 1, 2, 4])
    expect([1, 5, 10].map((count) => levelOf(count, 10))).toEqual([1, 2, 4])
  })
})
