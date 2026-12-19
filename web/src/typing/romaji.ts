/** かなの打ち方。先頭が、お手本として見せる打ち方 */
const TABLE: Record<string, string[]> = {
  あ: ['a'], い: ['i'], う: ['u'], え: ['e'], お: ['o'],
  か: ['ka', 'ca'], き: ['ki'], く: ['ku', 'cu', 'qu'], け: ['ke'], こ: ['ko', 'co'],
  さ: ['sa'], し: ['si', 'shi', 'ci'], す: ['su'], せ: ['se', 'ce'], そ: ['so'],
  た: ['ta'], ち: ['ti', 'chi'], つ: ['tu', 'tsu'], て: ['te'], と: ['to'],
  な: ['na'], に: ['ni'], ぬ: ['nu'], ね: ['ne'], の: ['no'],
  は: ['ha'], ひ: ['hi'], ふ: ['hu', 'fu'], へ: ['he'], ほ: ['ho'],
  ま: ['ma'], み: ['mi'], む: ['mu'], め: ['me'], も: ['mo'],
  や: ['ya'], ゆ: ['yu'], よ: ['yo'],
  ら: ['ra'], り: ['ri'], る: ['ru'], れ: ['re'], ろ: ['ro'],
  わ: ['wa'], を: ['wo'],
  が: ['ga'], ぎ: ['gi'], ぐ: ['gu'], げ: ['ge'], ご: ['go'],
  ざ: ['za'], じ: ['zi', 'ji'], ず: ['zu'], ぜ: ['ze'], ぞ: ['zo'],
  だ: ['da'], ぢ: ['di'], づ: ['du'], で: ['de'], ど: ['do'],
  ば: ['ba'], び: ['bi'], ぶ: ['bu'], べ: ['be'], ぼ: ['bo'],
  ぱ: ['pa'], ぴ: ['pi'], ぷ: ['pu'], ぺ: ['pe'], ぽ: ['po'],
  ぁ: ['xa', 'la'], ぃ: ['xi', 'li'], ぅ: ['xu', 'lu'], ぇ: ['xe', 'le'], ぉ: ['xo', 'lo'],
  ゃ: ['xya', 'lya'], ゅ: ['xyu', 'lyu'], ょ: ['xyo', 'lyo'], っ: ['xtu', 'ltu', 'xtsu', 'ltsu'],
  ー: ['-'], '、': [','], '。': ['.'],
  しゃ: ['sya', 'sha'], しゅ: ['syu', 'shu'], しょ: ['syo', 'sho'],
  ちゃ: ['tya', 'cha', 'cya'], ちゅ: ['tyu', 'chu', 'cyu'], ちょ: ['tyo', 'cho', 'cyo'],
  じゃ: ['zya', 'ja', 'jya'], じゅ: ['zyu', 'ju', 'jyu'], じょ: ['zyo', 'jo', 'jyo'],
}
for (const [kana, consonant] of Object.entries({
  き: 'k', ぎ: 'g', に: 'n', ひ: 'h', び: 'b', ぴ: 'p', み: 'm', り: 'r',
})) {
  for (const [small, vowel] of [['ゃ', 'a'], ['ゅ', 'u'], ['ょ', 'o']] as const) {
    TABLE[kana + small] = [`${consonant}y${vowel}`]
  }
}

export interface Edge {
  key: string
  to: number
  /** お手本の打ち方から外れる度合い(0 がお手本)。ほかが同じなら、お手本に近い打ち方を選ぶ */
  detour: number
}

/**
 * お手本の読みを打つ、すべての打ち方を表す図。
 * 点は「ここまで打った」、辺は「次に押すキー」。点の番号は、必ず前から後ろへ進む。
 */
export interface KeyGraph {
  edges: Edge[][]
  /** その点までに打ち終わっているかなの数 */
  kana: number[]
  end: number
}

function variants(reading: string, at: number): { length: number; keys: string[] }[] {
  const head = reading[at]!
  const units: { length: number; keys: string[] }[] = []

  if (head === 'っ' && at + 1 < reading.length) {
    for (const next of variants(reading, at + 1)) {
      // 次の子音を重ねる(って → tte)
      const keys = next.keys.filter((key) => /^[^aiueon,.-]/.test(key)).map((key) => key[0] + key)
      if (keys.length > 0) units.push({ length: next.length + 1, keys })
    }
  }
  if (head === 'ん') {
    const next = reading[at + 1]
    const single = next === undefined || !/[あいうえおなにぬねのやゆよん]/.test(next)
    return [{ length: 1, keys: single ? ['n', 'nn', 'xn'] : ['nn', 'xn'] }]
  }
  const pair = TABLE[reading.slice(at, at + 2)]
  if (pair && at + 1 < reading.length) units.push({ length: 2, keys: pair })
  const single = TABLE[head]
  if (!single) throw new Error(`打ち方が決まっていない文字です: ${head}`)
  units.push({ length: 1, keys: single })
  return units
}

export function buildKeyGraph(reading: string): KeyGraph {
  interface Draft {
    position: number
    kana: number
    edges: { key: string; to: Draft; detour: number }[]
  }
  const boundaries: Draft[] = Array.from({ length: reading.length + 1 }, (_, i) => ({
    position: i,
    kana: i,
    edges: [],
  }))
  const nodes = [...boundaries]
  for (let i = 0; i < reading.length; i++) {
    let detour = 0
    for (const { length, keys } of variants(reading, i)) {
      for (const key of keys) {
        let from = boundaries[i]!
        for (let k = 0; k < key.length; k++) {
          const last = k === key.length - 1
          const to = last
            ? boundaries[i + length]!
            : { position: i + (length * (k + 1)) / key.length, kana: i, edges: [] }
          if (!last) nodes.push(to)
          from.edges.push({ key: key[k]!, to, detour: k === 0 ? detour : 0 })
          from = to
        }
        detour++
      }
    }
  }
  nodes.sort((a, b) => a.position - b.position)
  const index = new Map(nodes.map((node, i) => [node, i]))
  return {
    edges: nodes.map((node) => node.edges.map(({ key, to, detour }) => ({ key, to: index.get(to)!, detour }))),
    kana: nodes.map((node) => node.kana),
    end: index.get(boundaries[reading.length]!)!,
  }
}

/** その点から最後まで、お手本の打ち方で残っているキー */
export function remainingKeys(graph: KeyGraph, from: number): string[] {
  const keys: string[] = []
  for (let node = from; node !== graph.end; ) {
    const edge = graph.edges[node]![0]!
    keys.push(edge.key)
    node = edge.to
  }
  return keys
}
