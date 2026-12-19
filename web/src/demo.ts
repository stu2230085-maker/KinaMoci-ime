/** ヒーローの打つデモの 1 コマ */
export interface Frame {
  /** 確定した 3 行 */
  lines: [string, string, string]
  /** 打っている行 */
  line: number
  /** まだ確定していない文字 */
  composing: string
  milliseconds: number
  /** 予測の候補 */
  predictions: string[]
  /** 選んでいる予測の番号。選んでいなければ null */
  picked: number | null
  /** 変換の候補で選んでいる番号(1 から)。候補を出していなければ null */
  candidate: number | null
  /** 全部を選んだところ */
  selected: boolean
}

/** 変換の候補(3 行目の「あとでおくり」) */
export const CANDIDATES = ['あとで送り', '後で送り', 'あとで贈り'] as const

interface Script {
  frames: Frame[]
  /** 「動きを減らす」設定のときに、止めて見せるコマ */
  still: number
}

/** 打つ → 予測の候補 → 変換 → 全部選んで消す → 打ち直す、の 1 周分 */
function buildScript(): Script {
  const frames: Frame[] = []
  let lines: Frame['lines'] = ['', '', '']
  let line = 0

  const show = (composing: string, milliseconds: number, extra: Partial<Frame> = {}) =>
    frames.push({
      lines: [...lines],
      line,
      composing,
      milliseconds,
      predictions: [],
      picked: null,
      candidate: null,
      selected: false,
      ...extra,
    })
  const type = (reading: string, predictions: string[] = []) => {
    for (let length = 1; length <= reading.length; length++) {
      show(reading.slice(0, length), 85 + (length % 3) * 35, { predictions: length >= 2 ? predictions : [] })
    }
  }
  const commit = (text: string) => {
    lines[line] += text
    show('', 160)
  }
  const convert = (reading: string, text: string, predictions: string[] = []) => {
    type(reading, predictions)
    show(reading, predictions.length > 0 ? 520 : 260, { predictions })
    if (text !== reading) show(text, 420)
    commit(text)
  }
  const pick = (reading: string, predictions: string[], picked: number) => {
    type(reading, predictions)
    show(reading, 520, { predictions })
    show(reading, 700, { predictions, picked })
    commit(predictions[picked]!)
  }
  const nextLine = () => {
    line++
    show('', 380)
  }

  show('', 700)
  convert('やまださん', '山田さん', ['山田さん', '山田様', '山田'])
  nextLine()
  convert('あしたの', '明日の', ['明日の', '明日の朝', '明日の午後'])
  convert('うちあわせ、', '打ち合わせ、', ['打ち合わせ', '打ち合わせの'])
  convert('10じからで', '10 時からで', ['10 時から', '10 時からで'])
  pick('だいじょ', ['大丈夫です。', '大丈夫', '大丈夫でしょうか'], 0)
  nextLine()
  convert('しりょうは', '資料は', ['資料', '資料は', '資料を'])
  type('あとでおくり', ['あとで送ります', '後ほどお送りします'])
  show('あとでおくり', 260)
  const still = frames.length
  show(CANDIDATES[0], 1100, { candidate: 1 })
  show(CANDIDATES[1], 700, { candidate: 2 })
  commit(CANDIDATES[1])
  convert('ます。', 'ます。')
  show('', 1400)
  show('', 1000, { selected: true })
  lines = ['', '', '']
  line = 0
  show('', 900)
  return { frames, still }
}

export const { frames: FRAMES, still: STILL_FRAME } = buildScript()
