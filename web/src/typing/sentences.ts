export interface Sentence {
  text: string
  reading: string
}

/** お手本の 10 文。「ん」のすぐあとに、あ行・な行・や行が来る文は避ける(n を 2 回打つかどうかで迷わせないため) */
export const SENTENCES: readonly Sentence[] = [
  { text: '今日は早めに帰ります', reading: 'きょうははやめにかえります' },
  { text: '駅の前で待っていてください', reading: 'えきのまえでまっていてください' },
  { text: 'この資料を明日までに送ります', reading: 'このしりょうをあしたまでにおくります' },
  { text: '雨が降りそうだから、傘を持っていく', reading: 'あめがふりそうだから、かさをもっていく' },
  { text: '会議は午後三時からです', reading: 'かいぎはごごさんじからです' },
  { text: '電車が少し遅れています', reading: 'でんしゃがすこしおくれています' },
  { text: '昼ごはんは何を食べようか', reading: 'ひるごはんはなにをたべようか' },
  { text: '来週の予定を確認しておいて', reading: 'らいしゅうのよていをかくにんしておいて' },
  { text: '新しいパソコンを買いに行った', reading: 'あたらしいぱそこんをかいにいった' },
  { text: '急いで打っても、ちゃんと伝わる', reading: 'いそいでうっても、ちゃんとつたわる' },
]

/** 1 文にかけられる秒数 */
export const SECONDS_PER_SENTENCE = 10
