/**
 * 動きの調整は、すべてここで行う。値を変えて保存すると、`bun run dev` の画面にすぐ出る。
 *
 * ばね(spring)の見方:
 * - stiffness … 強さ。大きいほど速く動く
 * - damping …… 止める力。小さいほど、はねる。目安の 2 * √(stiffness * mass) 以上なら、はねずに止まる
 * - mass ……… 重さ。大きいほど、ゆっくり動き出す
 */

/** 色の切り替えの印。伸びたりはねたりせず、スッと止まる(目安は 45.6) */
export const themeMark = { type: 'spring', stiffness: 520, damping: 46, mass: 1 } as const

/** スクロールで出てくるブロック */
export const reveal = {
  spring: { type: 'spring', stiffness: 130, damping: 22, mass: 1 },
  /** 何 px 下から出すか */
  distance: 28,
  /** 隣のブロックと、何秒ずらすか */
  stagger: 0.08,
  /** 画面の下から、どのくらい入ったら出すか */
  margin: '0px 0px -8% 0px',
} as const

/** 更新情報の「続きを読む」「閉じる」の高さ */
export const disclosure = { type: 'spring', stiffness: 210, damping: 30, mass: 1 } as const

/** ボタンとカード。乗せると浮き(マイナスが上)、押すと沈む。単位は px */
export const press = {
  spring: { type: 'spring', stiffness: 520, damping: 26, mass: 0.7 },
  button: { hover: -2, tap: 2 },
  card: { hover: -3, tap: 1 },
} as const

/** 慣性スクロール(マウスのホイールとトラックパッドだけ。指のスクロールにはかけない) */
export const inertia = {
  /** 1 コマで、残りの何割を進むか。大きいほど余韻が短い(1 で慣性なし) */
  lerp: 0.16,
  /** ホイール 1 回で進む量の倍率 */
  wheelMultiplier: 1,
} as const

/** ヒーローの打つデモの速さ(2 で 2 倍の速さ) */
export const demoSpeed = 1
