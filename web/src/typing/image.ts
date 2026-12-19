import { KEYBOARD_ROWS } from './result'

const KEY = 56
const GAP = 6
const ROW_GAP = 8
const INDENT = 26
const PADDING = 32
const SCALE = 2

export interface KeyLook {
  background: string
  color: string
}

/** 地図を PNG の画像にして、ダウンロードさせる。ブラウザの中だけで作る */
export async function saveMapImage(lookOf: (key: string) => KeyLook): Promise<void> {
  // 画面の色(CSS の変数)を、今の明るい・暗いに合わせた実際の色にする
  const style = getComputedStyle(document.documentElement)
  const resolve = (color: string) =>
    color.startsWith('var(') ? style.getPropertyValue(color.slice(4, -1)).trim() : color

  const canvas = document.createElement('canvas')
  const width = PADDING * 2 + KEY * 10 + GAP * 9
  const height = PADDING * 2 + KEY * 3 + ROW_GAP * 2 + 3
  canvas.width = width * SCALE
  canvas.height = height * SCALE
  const context = canvas.getContext('2d')!
  context.scale(SCALE, SCALE)
  context.fillStyle = resolve('var(--card)')
  context.fillRect(0, 0, width, height)
  context.font = `500 18px 'IBM Plex Mono', monospace`
  context.textAlign = 'center'
  context.textBaseline = 'middle'
  context.lineWidth = 1.5

  KEYBOARD_ROWS.forEach((keys, row) => {
    Array.from(keys).forEach((key, column) => {
      const x = PADDING + row * INDENT + column * (KEY + GAP)
      const y = PADDING + row * (KEY + ROW_GAP)
      const { background, color } = lookOf(key)
      const box = (offset: number, fill: string) => {
        context.beginPath()
        context.roundRect(x + 0.75, y + 0.75 + offset, KEY - 1.5, KEY - 1.5, 6)
        context.fillStyle = resolve(fill)
        context.fill()
      }
      box(3, 'var(--shadow-ink)')
      box(0, background)
      context.strokeStyle = resolve('var(--ink)')
      context.stroke()
      context.fillStyle = resolve(color)
      context.fillText(key, x + KEY / 2, y + KEY / 2)
    })
  })

  const blob = await new Promise<Blob | null>((done) => canvas.toBlob(done, 'image/png'))
  if (!blob) throw new Error('画像を作れませんでした')
  const link = document.createElement('a')
  link.href = URL.createObjectURL(blob)
  link.download = 'kinamoci-typing-map.png'
  link.click()
  // すぐに消すと、ダウンロードが始まらないブラウザがある
  setTimeout(() => URL.revokeObjectURL(link.href), 10_000)
}
